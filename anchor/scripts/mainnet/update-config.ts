/**
 * Update Voble Config (Mainnet)
 *
 * Only fields you pass via flags are updated. Omitted fields are left unchanged.
 *
 * Usage:
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/update-config.ts --cron-authority <PUBKEY>
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/update-config.ts --ticket-price 1000000
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/update-config.ts --paused true
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/update-config.ts --splits
 */

import {
  createTransactionMessage,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  appendTransactionMessageInstruction,
  signTransactionMessageWithSigners,
  pipe,
  address,
} from '@solana/kit'
import { getSetConfigInstructionAsync } from '../../../clients/js/src/generated/instructions'
import { fetchGlobalConfig } from '../../../clients/js/src/generated/accounts'
import { VOBLE_PROGRAM_ADDRESS } from '../../../clients/js/src/generated/programs'
import { loadWallet, getRpc, sendAndConfirmTx, derivePda } from '../utils'

function getArgValue(flag: string): string | null {
  const idx = process.argv.indexOf(flag)
  if (idx === -1 || idx + 1 >= process.argv.length) return null
  return process.argv[idx + 1]
}

function hasFlag(flag: string): boolean {
  return process.argv.includes(flag)
}

async function main() {
  const rpc = getRpc()
  const authority = await loadWallet()

  // Parse flags — only provided flags will be sent; everything else stays null (unchanged)
  const cronAuthorityArg = getArgValue('--cron-authority')
  const ticketPriceArg = getArgValue('--ticket-price')
  const pausedArg = getArgValue('--paused')
  const updateSplits = hasFlag('--splits')

  console.log('Updating Voble Config (Mainnet)...')
  console.log('Program ID:', VOBLE_PROGRAM_ADDRESS)
  console.log('Authority:', authority.address)
  console.log('')

  const globalConfigPda = await derivePda([new TextEncoder().encode('global_config')])

  try {
    // Show current config
    const currentConfig = await fetchGlobalConfig(rpc, globalConfigPda)
    console.log('Current Config:')
    console.log('   Ticket Price:', currentConfig.data.ticketPrice.toString(), 'atomic units')
    console.log('   Cron Authority:', currentConfig.data.cronAuthority)
    console.log('   Paused:', currentConfig.data.paused)
    console.log('')

    // Build update — only set fields the user explicitly requested
    const updates: string[] = []

    const ticketPrice = ticketPriceArg ? BigInt(ticketPriceArg) : null
    if (ticketPrice !== null) updates.push(`ticket_price -> ${ticketPrice}`)

    const paused = pausedArg !== null ? pausedArg === 'true' : null
    if (paused !== null) updates.push(`paused -> ${paused}`)

    const cronAuthority = cronAuthorityArg ? address(cronAuthorityArg) : null
    if (cronAuthority !== null) updates.push(`cron_authority -> ${cronAuthorityArg}`)

    // Splits — only sent when --splits flag is present
    let prizeSplitDaily = null as number | null
    let prizeSplitWeekly = null as number | null
    let prizeSplitMonthly = null as number | null
    let platformRevenueSplit = null as number | null
    let luckyDrawSplit = null as number | null
    let winnerSplitsDaily = null as number[] | null
    let winnerSplitsWeekly = null as number[] | null
    let winnerSplitsMonthly = null as number[] | null

    if (updateSplits) {
      prizeSplitDaily = 5200
      prizeSplitWeekly = 1600
      prizeSplitMonthly = 1200
      platformRevenueSplit = 1500
      luckyDrawSplit = 500
      winnerSplitsDaily = [3500, 2000, 1200, 800, 600, 500, 400, 400, 300, 300]
      winnerSplitsWeekly = [4000, 2500, 1500, 1200, 800]
      winnerSplitsMonthly = [5000, 3000, 2000]
      updates.push('all splits -> hardcoded defaults')
    }

    if (updates.length === 0) {
      console.log('No flags provided. Nothing to update.')
      console.log('   Use --cron-authority, --ticket-price, --paused, or --splits')
      return
    }

    console.log('Updating:')
    for (const u of updates) console.log(`   ${u}`)
    console.log('')

    const ix = await getSetConfigInstructionAsync({
      authority,
      ticketPrice,
      paused,
      prizeSplitDaily,
      prizeSplitWeekly,
      prizeSplitMonthly,
      platformRevenueSplit,
      luckyDrawSplit,
      winnerSplitsDaily,
      winnerSplitsWeekly,
      winnerSplitsMonthly,
      cronAuthority,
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

    console.log('Config updated!')
    console.log('   Transaction:', signature)
    console.log('')

    // Verify update
    const updatedConfig = await fetchGlobalConfig(rpc, globalConfigPda)
    console.log('Updated Config:')
    console.log('   Ticket Price:', updatedConfig.data.ticketPrice.toString(), 'atomic units')
    console.log('   Cron Authority:', updatedConfig.data.cronAuthority)
    console.log('   Paused:', updatedConfig.data.paused)
    console.log('   Prize Split Daily:', updatedConfig.data.prizeSplitDaily, 'bps')
    console.log('   Prize Split Weekly:', updatedConfig.data.prizeSplitWeekly, 'bps')
    console.log('   Prize Split Monthly:', updatedConfig.data.prizeSplitMonthly, 'bps')
    console.log('   Platform Revenue Split:', updatedConfig.data.platformRevenueSplit, 'bps')
    console.log('   Lucky Draw Split:', updatedConfig.data.luckyDrawSplit, 'bps')
    console.log('   Winner Splits Daily:', updatedConfig.data.winnerSplitsDaily)
    console.log('   Winner Splits Weekly:', updatedConfig.data.winnerSplitsWeekly)
    console.log('   Winner Splits Monthly:', updatedConfig.data.winnerSplitsMonthly)
    console.log('')
    console.log('Config update complete!')
  } catch (error) {
    console.error('Error updating config:', error)
    throw error
  }
}

main()
  .then(() => process.exit(0))
  .catch((error) => {
    console.error(error)
    process.exit(1)
  })
