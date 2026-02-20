/**
 * Initialize a leaderboard account for the specified period type (Mainnet).
 *
 * Usage examples:
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/init-period-leaderboard.ts --type daily
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/init-period-leaderboard.ts --type weekly --period W56
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/init-period-leaderboard.ts --type monthly --period 2025-01
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/init-period-leaderboard.ts --type all
 */

import {
  createTransactionMessage,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  appendTransactionMessageInstruction,
  signTransactionMessageWithSigners,
  pipe,
} from '@solana/kit'
import { getInitializePeriodLeaderboardInstructionAsync } from '../../../clients/js/src/generated/instructions'
import { VOBLE_PROGRAM_ADDRESS } from '../../../clients/js/src/generated/programs'
import { loadWallet, getRpc, sendAndConfirmTx, derivePda, getDefaultPeriodId } from '../utils'

const PERIOD_TYPE_BYTES = {
  daily: 0,
  weekly: 1,
  monthly: 2,
} as const

type PeriodType = keyof typeof PERIOD_TYPE_BYTES

type ParsedArgs = {
  periodTypes: PeriodType[]
  periodIdOverride?: string
}

function parseArgs(): ParsedArgs {
  const args = process.argv.slice(2)
  let periodType: PeriodType | 'all' | undefined
  let periodId: string | undefined

  for (let i = 0; i < args.length; i++) {
    const arg = args[i]
    if (arg === '--type' && args[i + 1]) {
      const maybeType = args[i + 1] as PeriodType | 'all'
      periodType = maybeType
      i++
    } else if (arg === '--period' && args[i + 1]) {
      periodId = args[i + 1]
      i++
    } else if (!arg.startsWith('--') && !periodId) {
      periodId = arg
    }
  }

  if (!periodType) {
    throw new Error('Missing --type argument (daily | weekly | monthly | all). Example: --type daily')
  }

  if (periodType === 'all' && periodId) {
    throw new Error('--period cannot be used with --type all. Initialize each type separately or omit --period.')
  }

  if (periodType === 'all') {
    return { periodTypes: ['daily', 'weekly', 'monthly'], periodIdOverride: undefined }
  }

  const id = periodId ?? getDefaultPeriodId(periodType)
  return { periodTypes: [periodType], periodIdOverride: periodId ? id : undefined }
}

async function main() {
  const { periodTypes, periodIdOverride } = parseArgs()

  const rpc = getRpc()
  const authority = await loadWallet()

  console.log('Initializing leaderboard(s) (Mainnet)')
  console.log('   Program:', VOBLE_PROGRAM_ADDRESS)
  console.log('   Authority:', authority.address)

  const globalConfigPda = await derivePda([new TextEncoder().encode('global_config')])

  for (const periodType of periodTypes) {
    const periodId = periodIdOverride ?? getDefaultPeriodId(periodType)
    const periodTypeByte = PERIOD_TYPE_BYTES[periodType]

    console.log('\nPeriod:', periodType, periodId)

    const leaderboardPda = await derivePda([
      new TextEncoder().encode('leaderboard'),
      new TextEncoder().encode(periodId),
      Uint8Array.from([periodTypeByte]),
    ])

    console.log('   Leaderboard PDA:', leaderboardPda)

    const existing = await rpc.getAccountInfo(leaderboardPda, { encoding: 'base64' }).send()

    if (existing.value) {
      console.log('   Already initialized')
      continue
    }

    try {
      const ix = await getInitializePeriodLeaderboardInstructionAsync({
        leaderboard: leaderboardPda,
        globalConfig: globalConfigPda,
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

      console.log('   Initialized (tx:', signature, ')')
    } catch (error) {
      console.error('   Error initializing leaderboard:', error)
      throw error
    }
  }
}

main()
  .then(() => process.exit(0))
  .catch((error) => {
    console.error(error)
    process.exit(1)
  })
