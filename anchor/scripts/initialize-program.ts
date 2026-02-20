/**
 * Initialize Voble Program
 *
 * This script initializes the global config and vaults for the Voble program.
 * Run this ONCE after deploying the program to devnet/mainnet.
 *
 * Usage:
 *   bun scripts/initialize-program.ts
 */

import {
  address,
  createTransactionMessage,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  appendTransactionMessageInstruction,
  signTransactionMessageWithSigners,
  pipe,
} from '@solana/kit'
import {
  getInitializeGlobalConfigInstructionAsync,
  getInitializeVaultsInstructionAsync,
  getInitializeVobleVaultInstructionAsync,
  getInitializePeriodLeaderboardInstructionAsync,
} from '../../clients/js/src/generated/instructions'
import { fetchMaybeGlobalConfig } from '../../clients/js/src/generated/accounts'
import { VOBLE_PROGRAM_ADDRESS } from '../../clients/js/src/generated/programs'
import { loadWallet, getRpc, sendAndConfirmTx, derivePda, getDefaultPeriodId } from './utils'

// Constants
const USDC_MINT = address('4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU')
const VOBLE_MINT = address('vobNFs6WV5gFZZ1E529D87sJ9LprZ2TxoRm3TREGzK6')
const CRON_AUTHORITY = address('9WwuHs6LpQc3RpbVW4Ab2Jxk8KJ9cpiTuBhawXFEm3zc')

async function main() {
  const rpc = getRpc()
  const authority = await loadWallet()

  console.log('🚀 Initializing Voble Program...')
  console.log('📍 Program ID:', VOBLE_PROGRAM_ADDRESS)
  console.log('👤 Authority:', authority.address)
  console.log('')

  // Derive global config PDA
  const globalConfigPda = await derivePda([new TextEncoder().encode('global_config')])

  // Step 1: Initialize Global Config
  console.log('Step 1: Initializing Global Config...')

  try {
    // Check if already initialized
    const existingConfig = await fetchMaybeGlobalConfig(rpc, globalConfigPda)

    if (existingConfig.exists) {
      console.log('✅ Global Config already initialized!')
      console.log('   Ticket Price:', existingConfig.data.ticketPrice.toString(), 'lamports')
      console.log('   Authority:', existingConfig.data.authority)
    } else {
      // Initialize with default values
      const ticketPrice = BigInt(1_000_000) // 1 USDC (6 decimals)
      const prizeSplitDaily = 5200 // 52%
      const prizeSplitWeekly = 1600 // 16%
      const prizeSplitMonthly = 1200 // 12%
      const platformRevenueSplit = 1500 // 15%
      const luckyDrawSplit = 500 // 5%

      // Tiered winner splits (basis points, must sum to 10000)
      const winnerSplitsDaily = [3500, 2000, 1200, 800, 600, 500, 400, 400, 300, 300]
      const winnerSplitsWeekly = [4000, 2500, 1500, 1200, 800]
      const winnerSplitsMonthly = [5000, 3000, 2000]

      const ix = await getInitializeGlobalConfigInstructionAsync({
        authority,
        ticketPrice,
        prizeSplitDaily,
        prizeSplitWeekly,
        prizeSplitMonthly,
        platformRevenueSplit,
        luckyDrawSplit,
        winnerSplitsDaily,
        winnerSplitsWeekly,
        winnerSplitsMonthly,
        usdcMint: USDC_MINT,
        vobleMint: VOBLE_MINT,
        cronAuthority: CRON_AUTHORITY,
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

      console.log('✅ Global Config initialized!')
      console.log('   Transaction:', signature)
      console.log('   Config PDA:', globalConfigPda)
      console.log('   Ticket Price:', ticketPrice.toString(), 'USDC (6 decimals)')
    }
  } catch (error) {
    console.error('❌ Error initializing global config:', error)
    throw error
  }

  console.log('')

  // Step 2: Initialize Vaults
  console.log('Step 2: Initializing Prize Vaults...')

  const dailyVaultPda = await derivePda([new TextEncoder().encode('daily_prize_vault')])
  const weeklyVaultPda = await derivePda([new TextEncoder().encode('weekly_prize_vault')])
  const monthlyVaultPda = await derivePda([new TextEncoder().encode('monthly_prize_vault')])
  const platformVaultPda = await derivePda([new TextEncoder().encode('platform_vault')])
  const luckyDrawVaultPda = await derivePda([new TextEncoder().encode('lucky_draw_vault')])
  const payoutVaultPda = await derivePda([new TextEncoder().encode('payout_vault')])

  try {
    const dailyVaultInfo = await rpc.getAccountInfo(dailyVaultPda, { encoding: 'base64' }).send()

    if (dailyVaultInfo.value) {
      console.log('✅ Vaults already initialized!')
      console.log('   Daily Vault:', dailyVaultPda)
      console.log('   Weekly Vault:', weeklyVaultPda)
      console.log('   Monthly Vault:', monthlyVaultPda)
      console.log('   Platform Vault:', platformVaultPda)
      console.log('   Lucky Draw Vault:', luckyDrawVaultPda)
      console.log('   Payout Vault:', payoutVaultPda)
    } else {
      const ix = await getInitializeVaultsInstructionAsync({
        authority,
        usdcMint: USDC_MINT,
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

      console.log('✅ Vaults initialized!')
      console.log('   Transaction:', signature)
      console.log('   Daily Vault:', dailyVaultPda)
      console.log('   Weekly Vault:', weeklyVaultPda)
      console.log('   Monthly Vault:', monthlyVaultPda)
      console.log('   Platform Vault:', platformVaultPda)
      console.log('   Lucky Draw Vault:', luckyDrawVaultPda)
      console.log('   Payout Vault:', payoutVaultPda)
    }
  } catch (error) {
    console.error('❌ Error initializing vaults:', error)
    throw error
  }

  console.log('')

  // Step 2.5: Initialize Voble Vault
  console.log('Step 2.5: Initializing Voble Vault...')

  const vobleVaultPda = await derivePda([new TextEncoder().encode('voble_vault')])

  try {
    const vobleVaultInfo = await rpc.getAccountInfo(vobleVaultPda, { encoding: 'base64' }).send()

    if (vobleVaultInfo.value) {
      console.log('✅ Voble Vault already initialized!')
      console.log('   Voble Vault:', vobleVaultPda)
    } else {
      const ix = await getInitializeVobleVaultInstructionAsync({
        authority,
        vobleMint: VOBLE_MINT,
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

      console.log('✅ Voble Vault initialized!')
      console.log('   Transaction:', signature)
      console.log('   Voble Vault:', vobleVaultPda)
    }
  } catch (error) {
    console.error('❌ Error initializing Voble vault:', error)
    throw error
  }

  console.log('')

  // Step 3: Initialize Leaderboards
  console.log('Step 3: Initializing current leaderboards (Daily, Weekly, Monthly)...')

  const periodTypes = [
    { type: 'daily' as const, byte: 0 },
    { type: 'weekly' as const, byte: 1 },
    { type: 'monthly' as const, byte: 2 },
  ]

  for (const { type, byte } of periodTypes) {
    const periodId = getDefaultPeriodId(type)
    console.log(`\n   Processing ${type} leaderboard for period: ${periodId}...`)

    const leaderboardPda = await derivePda([
      new TextEncoder().encode('leaderboard'),
      new TextEncoder().encode(periodId),
      Uint8Array.from([byte]),
    ])

    try {
      const leaderboardInfo = await rpc.getAccountInfo(leaderboardPda, { encoding: 'base64' }).send()

      if (leaderboardInfo.value) {
        console.log(`   ✅ ${type} leaderboard already initialized!`)
        console.log('      PDA:', leaderboardPda)
      } else {
        const ix = await getInitializePeriodLeaderboardInstructionAsync({
          leaderboard: leaderboardPda,
          authority,
          periodId,
          periodType: byte,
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

        console.log(`   ✅ ${type} leaderboard initialized!`)
        console.log('      Transaction:', signature)
        console.log('      PDA:', leaderboardPda)
      }
    } catch (error) {
      console.error(`   ❌ Error initializing ${type} leaderboard:`, error)
    }
  }

  console.log('')
  console.log('🎉 Voble Program Initialization Complete!')
  console.log('')
  console.log('📝 Summary:')
  console.log('   Program ID:', VOBLE_PROGRAM_ADDRESS)
  console.log('   Global Config:', globalConfigPda)
  console.log('   Daily Vault:', dailyVaultPda)
  console.log('   Weekly Vault:', weeklyVaultPda)
  console.log('   Monthly Vault:', monthlyVaultPda)
  console.log('   Platform Vault:', platformVaultPda)
  console.log('   Lucky Draw Vault:', luckyDrawVaultPda)
  console.log('   Payout Vault:', payoutVaultPda)
  console.log('   Voble Vault:', vobleVaultPda)
  console.log('')
  console.log('✅ Users can now create profiles and play games!')
}

main()
  .then(() => process.exit(0))
  .catch((error) => {
    console.error(error)
    process.exit(1)
  })
