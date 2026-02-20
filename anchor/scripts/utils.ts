import {
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  getBase64EncodedWireTransaction,
  getProgramDerivedAddress,
  getSignatureFromTransaction,
  type Address,
  type Rpc,
  type SolanaRpcApi,
} from '@solana/kit'
import * as fs from 'fs'
import * as os from 'os'
import { VOBLE_PROGRAM_ADDRESS } from '../../clients/js/src/generated/programs'

// ─── Wallet ───────────────────────────────────────────────────────────────────

/**
 * Load wallet keypair.
 * Priority: WALLET_PRIVATE_KEY env (JSON array) > ANCHOR_WALLET env (file path) > ~/.config/solana/dev-wallet.json
 */
export async function loadWallet() {
  let walletBytes: Uint8Array

  if (process.env.WALLET_PRIVATE_KEY) {
    walletBytes = Uint8Array.from(JSON.parse(process.env.WALLET_PRIVATE_KEY))
  } else {
    const walletPath = process.env.ANCHOR_WALLET || `${os.homedir()}/.config/solana/dev-wallet.json`
    walletBytes = Uint8Array.from(JSON.parse(fs.readFileSync(walletPath, 'utf-8')))
  }

  return createKeyPairSignerFromBytes(walletBytes)
}

// ─── RPC ──────────────────────────────────────────────────────────────────────

/**
 * Create an RPC client.
 * Uses ANCHOR_PROVIDER_URL env or defaults to devnet.
 */
export function getRpc() {
  const rpcUrl = process.env.ANCHOR_PROVIDER_URL || 'https://api.devnet.solana.com'
  return createSolanaRpc(rpcUrl)
}

// ─── Transaction helpers ──────────────────────────────────────────────────────

export async function sendAndConfirmTx(
  rpc: Rpc<SolanaRpcApi>,
  signedTx: any,
  lastValidBlockHeight: bigint,
): Promise<string> {
  const encodedTx = getBase64EncodedWireTransaction(signedTx)
  const signature = getSignatureFromTransaction(signedTx)

  await rpc.sendTransaction(encodedTx, { encoding: 'base64', skipPreflight: false }).send()

  while (true) {
    const blockHeightResp = await rpc.getBlockHeight().send()
    if (blockHeightResp > lastValidBlockHeight) {
      throw new Error('Transaction expired')
    }

    const { value: status } = await rpc.getSignatureStatuses([signature]).send()
    if (status[0]?.confirmationStatus === 'confirmed' || status[0]?.confirmationStatus === 'finalized') {
      break
    }
    await new Promise((r) => setTimeout(r, 500))
  }

  return signature
}

// ─── PDA ──────────────────────────────────────────────────────────────────────

export async function derivePda(seeds: Uint8Array[]): Promise<Address> {
  const { 0: pda } = await getProgramDerivedAddress({
    programAddress: VOBLE_PROGRAM_ADDRESS,
    seeds,
  })
  return pda
}

// ─── Period helpers (UTC+8, epoch-based weekly matching smart contract) ──────

// From smart contract constants.rs
const PERIOD_EPOCH_START = 1704038400 // January 1, 2024 00:00:00 UTC+8 (seconds)
const PERIOD_WEEKLY_DURATION = 7 * 24 * 60 * 60 // 604800 seconds

function getUtc8Now(): Date {
  const now = new Date()
  const utc8TimeStr = now.toLocaleString('en-US', { timeZone: 'Asia/Singapore' })
  return new Date(utc8TimeStr)
}

export function getDailyPeriodId(date?: Date): string {
  const d = date ?? getUtc8Now()
  const year = d.getFullYear()
  const month = (d.getMonth() + 1).toString().padStart(2, '0')
  const day = d.getDate().toString().padStart(2, '0')
  return `${year}-${month}-${day}`
}

/**
 * Epoch-based weekly period ID matching smart contract and frontend.
 * Format: "W{n}" where n = floor((unix_seconds - EPOCH_START) / WEEKLY_DURATION)
 */
export function getWeeklyPeriodId(date?: Date): string {
  const d = date ?? getUtc8Now()
  const nowUnixSeconds = Math.floor(d.getTime() / 1000)
  const elapsedSeconds = nowUnixSeconds - PERIOD_EPOCH_START
  const weekNumber = Math.floor(elapsedSeconds / PERIOD_WEEKLY_DURATION)
  return `W${weekNumber}`
}

export function getMonthlyPeriodId(date?: Date): string {
  const d = date ?? getUtc8Now()
  const year = d.getFullYear()
  const month = (d.getMonth() + 1).toString().padStart(2, '0')
  return `${year}-${month}`
}

export function getPreviousDailyPeriodId(): string {
  const d = getUtc8Now()
  d.setDate(d.getDate() - 1)
  return getDailyPeriodId(d)
}

export function getPreviousWeeklyPeriodId(): string {
  const d = getUtc8Now()
  d.setDate(d.getDate() - 7)
  return getWeeklyPeriodId(d)
}

export function getPreviousMonthlyPeriodId(): string {
  const d = getUtc8Now()
  d.setDate(0) // Last day of previous month
  return getMonthlyPeriodId(d)
}

export function isMondayInUtc8(): boolean {
  return getUtc8Now().getDay() === 1
}

export function isFirstOfMonthInUtc8(): boolean {
  return getUtc8Now().getDate() === 1
}

/**
 * Get the default period ID for a given type using the current date.
 */
export function getDefaultPeriodId(type: 'daily' | 'weekly' | 'monthly'): string {
  if (type === 'daily') return getDailyPeriodId()
  if (type === 'weekly') return getWeeklyPeriodId()
  return getMonthlyPeriodId()
}
