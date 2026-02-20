/**
 * Withdraw Platform Revenue (Mainnet)
 *
 * This script withdraws accumulated platform revenue from the platform vault.
 * The revenue comes from the platform_revenue_split percentage of each ticket sale.
 *
 * Usage:
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/withdraw-platform-revenue.ts [--amount <USDC_AMOUNT>]
 *
 * Options:
 *   --amount <USDC_AMOUNT>   Optional. Amount in USDC to withdraw (e.g., 10.5)
 *                            If not specified, withdraws all available funds.
 *
 * Examples:
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/withdraw-platform-revenue.ts              # Withdraw all
 *   ANCHOR_PROVIDER_URL=http://127.0.0.1:8899 bun scripts/mainnet/withdraw-platform-revenue.ts --amount 50  # Withdraw 50 USDC
 */

import {
  address,
  createTransactionMessage,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  appendTransactionMessageInstruction,
  signTransactionMessageWithSigners,
  getProgramDerivedAddress,
  getAddressEncoder,
  pipe,
  type Address,
} from '@solana/kit'
import { getWithdrawPlatformRevenueInstructionAsync } from '../../../clients/js/src/generated/instructions'
import { fetchGlobalConfig } from '../../../clients/js/src/generated/accounts'
import { VOBLE_PROGRAM_ADDRESS } from '../../../clients/js/src/generated/programs'
import { loadWallet, getRpc, sendAndConfirmTx, derivePda } from '../utils'

// Token Program and ATA Program addresses
const TOKEN_PROGRAM_ID = address('TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA')
const ASSOCIATED_TOKEN_PROGRAM_ID = address('ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL')

// Parse command line arguments
function parseArgs(): { amount: number | null } {
  const args = process.argv.slice(2)
  let amount: number | null = null

  for (let i = 0; i < args.length; i++) {
    if (args[i] === '--amount' && args[i + 1]) {
      amount = parseFloat(args[i + 1])
      if (isNaN(amount) || amount <= 0) {
        console.error('Invalid amount. Please provide a positive number.')
        process.exit(1)
      }
    }
  }

  return { amount }
}

// Derive Associated Token Account address
async function getAssociatedTokenAddress(mint: Address, owner: Address): Promise<Address> {
  const encoder = getAddressEncoder()
  const { 0: ata } = await getProgramDerivedAddress({
    programAddress: ASSOCIATED_TOKEN_PROGRAM_ID,
    seeds: [encoder.encode(owner), encoder.encode(TOKEN_PROGRAM_ID), encoder.encode(mint)],
  })
  return ata
}

async function main() {
  const { amount } = parseArgs()

  const rpc = getRpc()
  const authority = await loadWallet()

  console.log('Withdraw Platform Revenue (Mainnet)')
  console.log('='.repeat(50))
  console.log('Program ID:', VOBLE_PROGRAM_ADDRESS)
  console.log('Authority:', authority.address)
  console.log('')

  const globalConfigPda = await derivePda([new TextEncoder().encode('global_config')])
  const platformVaultPda = await derivePda([new TextEncoder().encode('platform_vault')])

  try {
    // Fetch global config to get USDC mint
    const globalConfig = await fetchGlobalConfig(rpc, globalConfigPda)
    const usdcMint = globalConfig.data.usdcMint

    console.log('Global Config:')
    console.log('   USDC Mint:', usdcMint)
    console.log('   Platform Revenue Split:', globalConfig.data.platformRevenueSplit, 'bps')
    console.log('')

    // Get platform vault balance
    const platformVaultInfo = await rpc.getTokenAccountBalance(platformVaultPda).send()

    const vaultBalanceAtomic = BigInt(platformVaultInfo.value.amount)
    const vaultBalanceUsdc = Number(vaultBalanceAtomic) / 1_000_000

    console.log('Platform Vault:')
    console.log('   Address:', platformVaultPda)
    console.log('   Balance:', vaultBalanceUsdc.toFixed(6), 'USDC')
    console.log('')

    if (vaultBalanceAtomic === 0n) {
      console.log('No funds available to withdraw.')
      return
    }

    // Get or create destination ATA for the authority
    const destinationAta = await getAssociatedTokenAddress(usdcMint, authority.address)

    console.log('Destination ATA:', destinationAta)

    // Calculate withdrawal amount
    let withdrawAmountAtomic: bigint | null = null
    if (amount !== null) {
      withdrawAmountAtomic = BigInt(Math.floor(amount * 1_000_000))

      if (withdrawAmountAtomic > vaultBalanceAtomic) {
        console.error('Requested amount exceeds vault balance!')
        console.error(`   Requested: ${amount} USDC`)
        console.error(`   Available: ${vaultBalanceUsdc.toFixed(6)} USDC`)
        process.exit(1)
      }

      console.log('Withdrawing:', amount, 'USDC')
    } else {
      console.log('Withdrawing all available funds:', vaultBalanceUsdc.toFixed(6), 'USDC')
    }

    console.log('')
    console.log('Processing withdrawal...')

    // Execute withdrawal
    const ix = await getWithdrawPlatformRevenueInstructionAsync({
      authority,
      destination: destinationAta,
      usdcMint,
      amount: withdrawAmountAtomic,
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

    console.log('Withdrawal successful!')
    console.log('   Transaction:', signature)
    console.log('')

    // Verify new balances
    const updatedVaultInfo = await rpc.getTokenAccountBalance(platformVaultPda).send()
    const updatedVaultBalance = Number(updatedVaultInfo.value.amount) / 1_000_000

    const destinationInfo = await rpc.getTokenAccountBalance(destinationAta).send()
    const destinationBalance = Number(destinationInfo.value.amount) / 1_000_000

    console.log('Updated Balances:')
    console.log('   Platform Vault:', updatedVaultBalance.toFixed(6), 'USDC')
    console.log('   Destination:', destinationBalance.toFixed(6), 'USDC')
    console.log('')
    console.log('Platform revenue withdrawal complete!')
  } catch (error) {
    console.error('Error withdrawing platform revenue:', error)
    throw error
  }
}

main()
  .then(() => process.exit(0))
  .catch((error) => {
    console.error(error)
    process.exit(1)
  })
