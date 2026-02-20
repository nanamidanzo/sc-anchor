/**
 * Finalize Period and Create Winner Entitlements (Mainnet)
 *
 * This script finalizes a period (daily, weekly, or monthly), calculates prize distributions,
 * and creates winner entitlements for the tiered winners (10 daily, 5 weekly, 3 monthly).
 *
 * Usage examples:
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/finalize-period-and-entitlements.ts --type daily --period 2025-01-20
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/finalize-period-and-entitlements.ts --auto
 */

import {
  createTransactionMessage,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  appendTransactionMessageInstruction,
  signTransactionMessageWithSigners,
  getAddressEncoder,
  pipe,
  type Address,
  type Rpc,
  type SolanaRpcApi,
} from '@solana/kit'
import {
  getFinalizeLeaderboardInstructionAsync,
  getFinalizeDailyInstructionAsync,
  getFinalizeWeeklyInstructionAsync,
  getFinalizeMonthlyInstructionAsync,
  getCreateDailyWinnerEntitlementInstructionAsync,
  getCreateWeeklyWinnerEntitlementInstructionAsync,
  getCreateMonthlyWinnerEntitlementInstructionAsync,
} from '../../../clients/js/src/generated/instructions'
import { fetchGlobalConfig, fetchPeriodState } from '../../../clients/js/src/generated/accounts'
import { VOBLE_PROGRAM_ADDRESS } from '../../../clients/js/src/generated/programs'
import {
  loadWallet,
  getRpc,
  sendAndConfirmTx,
  derivePda,
  getPreviousDailyPeriodId,
  getPreviousWeeklyPeriodId,
  getPreviousMonthlyPeriodId,
  isMondayInUtc8,
  isFirstOfMonthInUtc8,
} from '../utils'
import type { createKeyPairSignerFromBytes } from '@solana/kit'

type PeriodType = 'daily' | 'weekly' | 'monthly'

interface Args {
  auto: boolean
  periodType?: PeriodType
  periodId?: string
}

function parseArgs(): Args {
  const args = process.argv.slice(2)
  let auto = false
  let periodType: PeriodType | undefined
  let periodId: string | undefined

  for (let i = 0; i < args.length; i++) {
    const arg = args[i]
    if (arg === '--auto') {
      auto = true
    } else if (arg === '--type' && args[i + 1]) {
      periodType = args[i + 1] as PeriodType
      i++
    } else if (arg === '--period' && args[i + 1]) {
      periodId = args[i + 1]
      i++
    }
  }

  if (!auto && (!periodType || !periodId)) {
    throw new Error('Missing arguments. Use --auto OR --type <type> --period <id>')
  }

  return { auto, periodType, periodId }
}

// PDA Seeds
const SEEDS = {
  GLOBAL_CONFIG: 'global_config',
  LEADERBOARD: 'leaderboard',
  DAILY_PERIOD: 'daily_period',
  WEEKLY_PERIOD: 'weekly_period',
  MONTHLY_PERIOD: 'monthly_period',
  WINNER_ENTITLEMENT: 'winner_entitlement',
} as const

async function getLeaderboardPda(periodId: string, periodType: PeriodType): Promise<Address> {
  const periodTypeByte = periodType === 'daily' ? 0 : periodType === 'weekly' ? 1 : 2
  return derivePda([
    new TextEncoder().encode(SEEDS.LEADERBOARD),
    new TextEncoder().encode(periodId),
    Uint8Array.from([periodTypeByte]),
  ])
}

async function getPeriodStatePda(periodId: string, periodType: PeriodType): Promise<Address> {
  const seed =
    periodType === 'daily' ? SEEDS.DAILY_PERIOD : periodType === 'weekly' ? SEEDS.WEEKLY_PERIOD : SEEDS.MONTHLY_PERIOD
  return derivePda([new TextEncoder().encode(seed), new TextEncoder().encode(periodId)])
}

async function getWinnerEntitlementPda(winner: Address, periodType: PeriodType, periodId: string): Promise<Address> {
  const encoder = new TextEncoder()
  const addressEncoder = getAddressEncoder()

  return derivePda([
    encoder.encode(SEEDS.WINNER_ENTITLEMENT),
    Uint8Array.from(addressEncoder.encode(winner)),
    encoder.encode(periodType),
    encoder.encode(periodId),
  ])
}

// Helper function for ordinal suffix
function getOrdinalSuffix(n: number): string {
  const s = ['th', 'st', 'nd', 'rd']
  const v = n % 100
  return s[(v - 20) % 10] || s[v] || s[0]
}

async function finalizePeriod(
  rpc: Rpc<SolanaRpcApi>,
  authority: Awaited<ReturnType<typeof createKeyPairSignerFromBytes>>,
  periodType: PeriodType,
  periodId: string,
) {
  console.log(`\nProcessing: ${periodType} ${periodId}`)

  const globalConfigPda = await derivePda([new TextEncoder().encode(SEEDS.GLOBAL_CONFIG)])
  const leaderboardPda = await getLeaderboardPda(periodId, periodType)
  const periodStatePda = await getPeriodStatePda(periodId, periodType)

  console.log('   Global config:', globalConfigPda)
  console.log('   Leaderboard:', leaderboardPda)
  console.log('   Period state:', periodStatePda)

  const globalConfig = await fetchGlobalConfig(rpc, globalConfigPda)
  const usdcMint = globalConfig.data.usdcMint

  // 1) Finalize leaderboard
  const periodTypeByte = periodType === 'daily' ? 0 : periodType === 'weekly' ? 1 : 2

  console.log('   Step 1: Finalize leaderboard...')
  try {
    const ix = await getFinalizeLeaderboardInstructionAsync({
      leaderboard: leaderboardPda,
      authority,
      periodId,
      periodType: periodTypeByte,
      program: VOBLE_PROGRAM_ADDRESS,
    })

    const { value: latestBlockhash } = await rpc.getLatestBlockhash().send()
    const message = pipe(
      createTransactionMessage({ version: 0 }),
      (msg) => setTransactionMessageFeePayerSigner(authority, msg),
      (msg) => setTransactionMessageLifetimeUsingBlockhash(latestBlockhash, msg),
      (msg) => appendTransactionMessageInstruction(ix, msg),
    )

    const signedTx = await signTransactionMessageWithSigners(message)
    const signature = await sendAndConfirmTx(rpc, signedTx, latestBlockhash.lastValidBlockHeight)

    console.log('      Leaderboard finalized. Tx:', signature)
  } catch (err: any) {
    console.error('      Error finalizing leaderboard (may already be finalized):', err.message)
  }

  // 2) Finalize period (daily/weekly/monthly)
  console.log('   Step 2: Finalize period and calculate prizes...')

  try {
    let ix
    if (periodType === 'daily') {
      ix = await getFinalizeDailyInstructionAsync({
        leaderboard: leaderboardPda,
        authority,
        usdcMint,
        periodId,
        program: VOBLE_PROGRAM_ADDRESS,
      })
    } else if (periodType === 'weekly') {
      ix = await getFinalizeWeeklyInstructionAsync({
        leaderboard: leaderboardPda,
        authority,
        usdcMint,
        periodId,
        program: VOBLE_PROGRAM_ADDRESS,
      })
    } else {
      ix = await getFinalizeMonthlyInstructionAsync({
        leaderboard: leaderboardPda,
        authority,
        usdcMint,
        periodId,
        program: VOBLE_PROGRAM_ADDRESS,
      })
    }

    const { value: latestBlockhash } = await rpc.getLatestBlockhash().send()
    const message = pipe(
      createTransactionMessage({ version: 0 }),
      (msg) => setTransactionMessageFeePayerSigner(authority, msg),
      (msg) => setTransactionMessageLifetimeUsingBlockhash(latestBlockhash, msg),
      (msg) => appendTransactionMessageInstruction(ix, msg),
    )

    const signedTx = await signTransactionMessageWithSigners(message)
    const signature = await sendAndConfirmTx(rpc, signedTx, latestBlockhash.lastValidBlockHeight)

    console.log('      Period finalized. Tx:', signature)
  } catch (err: any) {
    console.error('      Error finalizing period:', err.message)
  }

  // 3) Fetch PeriodState to get winners and vault snapshot
  console.log('   Step 3: Fetch PeriodState and create entitlements...')
  try {
    const periodState = await fetchPeriodState(rpc, periodStatePda)

    const winners = periodState.data.winners
    const amounts: bigint[] = periodState.data.prizeAmounts

    console.log('      Winners:', winners.length, 'winners found')
    console.log('      Prize amounts (from on-chain PeriodState):')
    for (let i = 0; i < amounts.length; i++) {
      console.log(`        ${i + 1}${getOrdinalSuffix(i + 1)}:`, amounts[i].toString())
    }

    // Create entitlements for each winner (up to the actual number of winners)
    for (let i = 0; i < winners.length && i < amounts.length; i++) {
      const winnerPubkey = winners[i]
      const rank = i + 1
      const amount = amounts[i]

      if (amount <= BigInt(0)) {
        console.log(`      Skipping rank #${rank} (amount is zero or non-positive: ${amount.toString()})`)
        continue
      }

      const entitlementPda = await getWinnerEntitlementPda(winnerPubkey, periodType, periodId)

      console.log(`      Creating entitlement for rank #${rank} (${winnerPubkey})...`)

      try {
        let ix
        if (periodType === 'daily') {
          ix = await getCreateDailyWinnerEntitlementInstructionAsync({
            periodState: periodStatePda,
            winnerEntitlement: entitlementPda,
            winner: winnerPubkey,
            authority,
            periodId,
            rank,
            amount,
          })
        } else if (periodType === 'weekly') {
          ix = await getCreateWeeklyWinnerEntitlementInstructionAsync({
            periodState: periodStatePda,
            winnerEntitlement: entitlementPda,
            winner: winnerPubkey,
            authority,
            periodId,
            rank,
            amount,
          })
        } else {
          ix = await getCreateMonthlyWinnerEntitlementInstructionAsync({
            periodState: periodStatePda,
            winnerEntitlement: entitlementPda,
            winner: winnerPubkey,
            authority,
            periodId,
            rank,
            amount,
          })
        }

        const { value: latestBlockhash } = await rpc.getLatestBlockhash().send()
        const message = pipe(
          createTransactionMessage({ version: 0 }),
          (msg) => setTransactionMessageFeePayerSigner(authority, msg),
          (msg) => setTransactionMessageLifetimeUsingBlockhash(latestBlockhash, msg),
          (msg) => appendTransactionMessageInstruction(ix, msg),
        )

        const signedTx = await signTransactionMessageWithSigners(message)
        const signature = await sendAndConfirmTx(rpc, signedTx, latestBlockhash.lastValidBlockHeight)

        console.log('         Entitlement created. Tx:', signature)
      } catch (err: any) {
        console.error('         Error creating entitlement:', err.message)
      }
    }
  } catch (err: any) {
    console.error('      Error fetching period state or creating entitlements:', err.message)
  }
}

async function main() {
  const { auto, periodType, periodId } = parseArgs()

  const rpc = getRpc()
  const authority = await loadWallet()

  if (auto) {
    console.log('Running in AUTO mode (UTC+8)')

    // 1. Always finalize previous day
    const dailyId = getPreviousDailyPeriodId()
    await finalizePeriod(rpc, authority, 'daily', dailyId)

    // 2. Check if today is Monday (finalize previous week)
    if (isMondayInUtc8()) {
      const weeklyId = getPreviousWeeklyPeriodId()
      console.log('Today is Monday! Finalizing previous week:', weeklyId)
      await finalizePeriod(rpc, authority, 'weekly', weeklyId)
    } else {
      console.log('Today is not Monday. Skipping weekly finalization.')
    }

    // 3. Check if today is 1st of month (finalize previous month)
    if (isFirstOfMonthInUtc8()) {
      const monthlyId = getPreviousMonthlyPeriodId()
      console.log('Today is 1st of month! Finalizing previous month:', monthlyId)
      await finalizePeriod(rpc, authority, 'monthly', monthlyId)
    } else {
      console.log('Today is not 1st of month. Skipping monthly finalization.')
    }
  } else {
    // Manual mode
    if (periodType && periodId) {
      await finalizePeriod(rpc, authority, periodType, periodId)
    }
  }

  console.log('\nDone.')
}

main()
  .then(() => process.exit(0))
  .catch((err) => {
    console.error(err)
    process.exit(1)
  })
