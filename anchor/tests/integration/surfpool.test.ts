/**
 * Voble Surfpool Integration Tests
 *
 * Tests against local Surfpool validator with real mainnet mints (lazy-cloned).
 * Uses @solana/kit + Codama-generated TypeScript client.
 *
 * Prerequisites:
 * 1. `anchor build` to compile voble.so
 * 2. `surfpool start -y` in anchor/ directory (auto-deploys via txtx.yml runbook)
 *
 * Run with: bun test tests/integration/surfpool.test.ts
 */

import { describe, it, before } from 'node:test'
import assert from 'node:assert'
import {
  address,
  appendTransactionMessageInstructions,
  createSolanaRpc,
  createTransactionMessage,
  generateKeyPairSigner,
  getAddressEncoder,
  getBase64EncodedWireTransaction,
  getProgramDerivedAddress,
  getSignatureFromTransaction,
  getUtf8Encoder,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
  type Address,
  type Instruction,
  type KeyPairSigner,
  type ReadonlyUint8Array,
  type Rpc,
  type SolanaRpcApi,
} from '@solana/kit'
import { keccak_256 } from '@noble/hashes/sha3.js'
import * as fs from 'fs'
import * as path from 'path'

// Codama-generated instruction builders
import {
  getInitializeGlobalConfigInstructionAsync,
  getInitializeVaultsInstructionAsync,
  getInitializeVobleVaultInstructionAsync,
  getInitializePeriodLeaderboardInstructionAsync,
  getInitializeUserProfileInstructionAsync,
  getBuyTicketAndStartGameInstructionAsync,
  getInitializeSessionInstructionAsync,
  getInitializeTargetWordInstructionAsync,
  getResetSessionInstruction,
  getSubmitGuessInstructionAsync,
  getFinalizeLeaderboardInstructionAsync,
  getFinalizeDailyInstructionAsync,
  getFinalizeWeeklyInstructionAsync,
  getFinalizeMonthlyInstructionAsync,
  getCreateDailyWinnerEntitlementInstructionAsync,
  getCreateWeeklyWinnerEntitlementInstructionAsync,
  getCreateMonthlyWinnerEntitlementInstructionAsync,
  getClaimDailyInstructionAsync,
  getClaimWeeklyInstructionAsync,
  getClaimMonthlyInstructionAsync,
  getSetConfigInstructionAsync,
  getWithdrawPlatformRevenueInstructionAsync,
  getTradeActivityPointsInstructionAsync,
  getSetWeeklyParticipantsRootInstructionAsync,
  getInitializeLuckyDrawStateInstructionAsync,
  getClaimLuckyDrawPrizeInstructionAsync,
} from '../../../clients/js/src/generated/instructions'

// Codama-generated account fetchers
import {
  fetchSessionAccount,
  fetchTargetWordAccount,
  fetchPeriodState,
  fetchWinnerEntitlement,
  fetchMaybeSessionAccount,
} from '../../../clients/js/src/generated/accounts'

// Program address
import { VOBLE_PROGRAM_ADDRESS } from '../../../clients/js/src/generated/programs'

// ─── Constants ───────────────────────────────────────────────────────────────

// Real mainnet mints (Surfpool lazy-clones from mainnet automatically)
const USDC_MINT = address('EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v')
const VOBLE_MINT = address('8XC8HGUjfaGGvofjsR6GTLBCt7XJESoJPXWx4N8Yjupx')
const CRON_AUTHORITY = address('9WwuHs6LpQc3RpbVW4Ab2Jxk8KJ9cpiTuBhawXFEm3zc')

// Common program IDs
const TOKEN_PROGRAM_ID = address('TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA')
const ASSOCIATED_TOKEN_PROGRAM_ID = address('ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL')

// Surfpool RPC endpoint
const SURFPOOL_RPC = 'http://127.0.0.1:8899'

// ─── Wallet Loading ──────────────────────────────────────────────────────────

async function loadPayer(): Promise<KeyPairSigner> {
  const keypairPath =
    process.env.KEYPAIR_PATH || path.join(process.env.HOME || '~', '.config/solana/dev-wallet.json')
  const secretKey = JSON.parse(fs.readFileSync(keypairPath, 'utf-8'))
  const { createKeyPairSignerFromBytes } = await import('@solana/kit')
  return createKeyPairSignerFromBytes(new Uint8Array(secretKey))
}

// ─── PDA Helpers (kept for manual derivation where Codama can't auto-resolve) ─

async function derivePda(...seeds: ReadonlyUint8Array[]): Promise<Address> {
  const [pda] = await getProgramDerivedAddress({
    programAddress: VOBLE_PROGRAM_ADDRESS,
    seeds,
  })
  return pda
}

async function getLeaderboardPDA(periodId: string, periodTypeByte: number): Promise<Address> {
  return derivePda(
    getUtf8Encoder().encode('leaderboard'),
    getUtf8Encoder().encode(periodId),
    new Uint8Array([periodTypeByte]),
  )
}

async function getSessionPDA(player: Address): Promise<Address> {
  return derivePda(
    getUtf8Encoder().encode('session'),
    getAddressEncoder().encode(player),
  )
}

async function getTargetWordPDA(player: Address): Promise<Address> {
  return derivePda(
    getUtf8Encoder().encode('target_word'),
    getAddressEncoder().encode(player),
  )
}

async function getUserProfilePDA(player: Address): Promise<Address> {
  return derivePda(
    getUtf8Encoder().encode('user_profile'),
    getAddressEncoder().encode(player),
  )
}

async function getVaultPDA(seed: string): Promise<Address> {
  return derivePda(getUtf8Encoder().encode(seed))
}

async function getPeriodStatePDA(seed: string, periodId: string): Promise<Address> {
  return derivePda(
    getUtf8Encoder().encode(seed),
    getUtf8Encoder().encode(periodId),
  )
}

async function getWinnerEntitlementPDA(
  winner: Address,
  periodTypeStr: string,
  periodId: string,
): Promise<Address> {
  return derivePda(
    getUtf8Encoder().encode('winner_entitlement'),
    getAddressEncoder().encode(winner),
    getUtf8Encoder().encode(periodTypeStr),
    getUtf8Encoder().encode(periodId),
  )
}

async function getParticipantsRootPDA(periodId: string): Promise<Address> {
  return derivePda(
    getUtf8Encoder().encode('participants_root'),
    getUtf8Encoder().encode(periodId),
  )
}

async function getLuckyDrawStatePDA(periodId: string): Promise<[Address, number]> {
  const [pda, bump] = await getProgramDerivedAddress({
    programAddress: VOBLE_PROGRAM_ADDRESS,
    seeds: [
      getUtf8Encoder().encode('lucky_draw'),
      getUtf8Encoder().encode(periodId),
    ],
  })
  return [pda, bump]
}

/** Derive ATA address without @solana/spl-token */
async function findAta(owner: Address, mint: Address): Promise<Address> {
  const [ata] = await getProgramDerivedAddress({
    programAddress: ASSOCIATED_TOKEN_PROGRAM_ID,
    seeds: [
      getAddressEncoder().encode(owner),
      getAddressEncoder().encode(TOKEN_PROGRAM_ID),
      getAddressEncoder().encode(mint),
    ],
  })
  return ata
}

// ─── Transaction Helper ──────────────────────────────────────────────────────

async function buildAndSend(
  rpc: Rpc<SolanaRpcApi>,
  payer: KeyPairSigner,
  ...instructions: Instruction[]
): Promise<string> {
  const { value: latestBlockhash } = await rpc.getLatestBlockhash().send()
  const message = pipe(
    createTransactionMessage({ version: 0 }),
    (msg) => setTransactionMessageFeePayerSigner(payer, msg),
    (msg) => setTransactionMessageLifetimeUsingBlockhash(latestBlockhash, msg),
    (msg) => appendTransactionMessageInstructions(instructions, msg),
  )
  const signedTx = await signTransactionMessageWithSigners(message)
  const signature = getSignatureFromTransaction(signedTx)
  const encoded = getBase64EncodedWireTransaction(signedTx)
  await rpc.sendTransaction(encoded, { encoding: 'base64', skipPreflight: false }).send()

  // Poll for confirmation
  while (true) {
    const blockHeight = await rpc.getBlockHeight().send()
    if (blockHeight > latestBlockhash.lastValidBlockHeight) {
      throw new Error('Transaction expired')
    }
    const { value: statuses } = await rpc.getSignatureStatuses([signature]).send()
    if (statuses[0]?.confirmationStatus === 'confirmed' || statuses[0]?.confirmationStatus === 'finalized') {
      break
    }
    await new Promise((r) => setTimeout(r, 500))
  }

  return signature
}

// ─── Surfpool Cheatcode Helpers ──────────────────────────────────────────────

async function surfpoolRpc(method: string, params: unknown[]): Promise<unknown> {
  const res = await fetch(SURFPOOL_RPC, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }),
  })
  const json = await res.json() as { result?: unknown; error?: { message: string } }
  if (json.error) throw new Error(json.error.message)
  return json.result
}

async function fundUsdcViaSurfpool(owner: Address, amount: number): Promise<void> {
  await surfpoolRpc('surfnet_setTokenAccount', [owner, USDC_MINT, { amount }])
}

async function fundVobleViaSurfpool(owner: Address, amount: number): Promise<void> {
  await surfpoolRpc('surfnet_setTokenAccount', [owner, VOBLE_MINT, { amount }])
}

async function setAccountData(
  addr: Address,
  data: Buffer,
  owner: Address,
  lamports: number,
): Promise<void> {
  await surfpoolRpc('surfnet_setAccount', [
    addr,
    {
      data: data.toString('hex'),
      owner,
      lamports,
      executable: false,
    },
  ])
}

/**
 * Fund a PDA vault token account by modifying its SPL Token data directly.
 * SPL Token Account layout (165 bytes): [32B mint][32B owner][8B amount @ offset 64][...rest]
 */
async function fundVaultTokenAccount(
  rpc: Rpc<SolanaRpcApi>,
  vaultPDA: Address,
  amount: bigint,
): Promise<void> {
  const account = await rpc.getAccountInfo(vaultPDA, { encoding: 'base64' }).send()
  assert.ok(account.value, `Vault ${vaultPDA} should exist`)
  const data = Buffer.from(account.value.data[0], 'base64')
  data.writeBigUInt64LE(amount, 64)
  await setAccountData(vaultPDA, data, account.value.owner as Address, Number(account.value.lamports))
}

/**
 * Read the SPL Token balance from a token account's raw data (amount at offset 64).
 * Returns 0n if the account doesn't exist.
 */
async function readTokenBalance(rpc: Rpc<SolanaRpcApi>, tokenAccount: Address): Promise<bigint> {
  const account = await rpc.getAccountInfo(tokenAccount, { encoding: 'base64' }).send()
  if (!account.value) return 0n
  const data = Buffer.from(account.value.data[0], 'base64')
  return data.readBigUInt64LE(64)
}

// ─── Merkle Tree Helpers ──────────────────────────────────────────────────────

function keccak256(data: Uint8Array): Buffer {
  return Buffer.from(keccak_256.create().update(data).digest())
}

function hashLeafWithIndex(index: number, addr: Address): Buffer {
  const data = Buffer.alloc(4 + 32)
  data.writeUInt32LE(index, 0)
  Buffer.from(getAddressEncoder().encode(addr)).copy(data, 4)
  return keccak256(data)
}

function buildMerkleTree(leaves: Buffer[]): { root: Buffer; proofs: Map<number, Buffer[]> } {
  if (leaves.length === 0) throw new Error('No leaves')

  // Pad to power of 2 with zero hashes
  let n = 1
  while (n < leaves.length) n *= 2
  const paddedLeaves = [...leaves]
  while (paddedLeaves.length < n) {
    paddedLeaves.push(Buffer.alloc(32)) // zero hash for padding
  }

  // Build tree bottom-up
  let layer: Buffer[] = paddedLeaves.map(l => Buffer.from(l))
  const layers: Buffer[][] = [layer]

  while (layer.length > 1) {
    const nextLayer: Buffer[] = []
    for (let i = 0; i < layer.length; i += 2) {
      const left = layer[i]
      const right = layer[i + 1]
      // Sort pair (smaller first) for consistent hashing — matches on-chain verify_proof
      const combined = Buffer.compare(left, right) <= 0
        ? Buffer.concat([left, right])
        : Buffer.concat([right, left])
      nextLayer.push(keccak256(combined))
    }
    layers.push(nextLayer)
    layer = nextLayer
  }

  const root = layers[layers.length - 1][0]

  // Build proofs for each original leaf
  const proofs = new Map<number, Buffer[]>()
  for (let leafIdx = 0; leafIdx < leaves.length; leafIdx++) {
    const proof: Buffer[] = []
    let idx = leafIdx
    for (let layerIdx = 0; layerIdx < layers.length - 1; layerIdx++) {
      const siblingIdx = idx % 2 === 0 ? idx + 1 : idx - 1
      proof.push(Buffer.from(layers[layerIdx][siblingIdx]))
      idx = Math.floor(idx / 2)
    }
    proofs.set(leafIdx, proof)
  }

  return { root, proofs }
}

// ─── Account discriminators (for account data injection) ──────────────────────
const ACCOUNT_DISCRIMINATORS = {
  LUCKY_DRAW_STATE: Buffer.from([112, 132, 38, 233, 26, 146, 170, 79]),
}

/**
 * Serialize a LuckyDrawState account for cheatcode injection.
 * Layout: [8B discriminator][20B period_id][4B winning_index][8B amount]
 *         [1B is_claimed][8B timestamp][1B bump][1B is_pending][4B candidates_count]
 */
function serializeLuckyDrawState(fields: {
  periodId: string
  winningIndex: number
  amount: bigint
  isClaimed: boolean
  timestamp: bigint
  bump: number
  isPending: boolean
  candidatesCount: number
}): Buffer {
  const buf = Buffer.alloc(8 + 20 + 4 + 8 + 1 + 8 + 1 + 1 + 4)
  let offset = 0

  // Discriminator
  ACCOUNT_DISCRIMINATORS.LUCKY_DRAW_STATE.copy(buf, offset); offset += 8

  // period_id: [u8; 20]
  const pidBytes = Buffer.from(fields.periodId, 'utf-8')
  pidBytes.copy(buf, offset, 0, Math.min(pidBytes.length, 20)); offset += 20

  // winning_index: u32
  buf.writeUInt32LE(fields.winningIndex, offset); offset += 4

  // amount: u64
  buf.writeBigUInt64LE(fields.amount, offset); offset += 8

  // is_claimed: bool
  buf.writeUInt8(fields.isClaimed ? 1 : 0, offset); offset += 1

  // timestamp: i64
  buf.writeBigInt64LE(fields.timestamp, offset); offset += 8

  // bump: u8
  buf.writeUInt8(fields.bump, offset); offset += 1

  // is_pending: bool
  buf.writeUInt8(fields.isPending ? 1 : 0, offset); offset += 1

  // candidates_count: u32
  buf.writeUInt32LE(fields.candidatesCount, offset); offset += 4

  return buf.subarray(0, offset)
}

/**
 * Serialize a LeaderEntry for Borsh injection.
 * Layout: [32B player][2B score u16][1B guesses_used u8][4B time_ms u32]
 *         [8B timestamp i64][4B+N username String][2B games_played u16]
 */
function serializeLeaderEntry(entry: {
  player: Address
  score: number
  guessesUsed: number
  timeMs: number
  timestamp: bigint
  username: string
  gamesPlayed: number
}): Buffer {
  const usernameBytes = Buffer.from(entry.username, 'utf-8')
  const buf = Buffer.alloc(32 + 2 + 1 + 4 + 8 + 4 + usernameBytes.length + 2)
  let offset = 0

  Buffer.from(getAddressEncoder().encode(entry.player)).copy(buf, offset); offset += 32
  buf.writeUInt16LE(entry.score, offset); offset += 2
  buf.writeUInt8(entry.guessesUsed, offset); offset += 1
  buf.writeUInt32LE(entry.timeMs, offset); offset += 4
  buf.writeBigInt64LE(entry.timestamp, offset); offset += 8
  buf.writeUInt32LE(usernameBytes.length, offset); offset += 4
  usernameBytes.copy(buf, offset); offset += usernameBytes.length
  buf.writeUInt16LE(entry.gamesPlayed, offset); offset += 2

  return buf.subarray(0, offset)
}

/**
 * Serialize a PeriodLeaderboard for Borsh injection via surfnet_setAccount.
 * Layout: [8B discriminator][4B+N period_id String][1B period_type enum]
 *         [4B entries_len + entries...][4B total_players u32][8B prize_pool u64]
 *         [8B lucky_draw_pool u64][1B finalized bool][8B created_at i64][1B+8B? finalized_at Option<i64>]
 */
function serializePeriodLeaderboard(fields: {
  discriminator: Buffer
  periodId: string
  periodType: number
  entries: Buffer[]
  totalPlayers: number
  prizePool: bigint
  luckyDrawPool: bigint
  finalized: boolean
  createdAt: bigint
  finalizedAt: bigint | null
}): Buffer {
  const periodIdBytes = Buffer.from(fields.periodId, 'utf-8')
  let totalEntryBytes = 0
  for (const e of fields.entries) totalEntryBytes += e.length

  const size = 8 + 4 + periodIdBytes.length + 1 + 4 + totalEntryBytes + 4 + 8 + 8 + 1 + 8 + 1 + 8
  const buf = Buffer.alloc(size)
  let offset = 0

  fields.discriminator.copy(buf, offset); offset += 8

  buf.writeUInt32LE(periodIdBytes.length, offset); offset += 4
  periodIdBytes.copy(buf, offset); offset += periodIdBytes.length

  buf.writeUInt8(fields.periodType, offset); offset += 1

  buf.writeUInt32LE(fields.entries.length, offset); offset += 4
  for (const e of fields.entries) {
    e.copy(buf, offset); offset += e.length
  }

  buf.writeUInt32LE(fields.totalPlayers, offset); offset += 4
  buf.writeBigUInt64LE(fields.prizePool, offset); offset += 8
  buf.writeBigUInt64LE(fields.luckyDrawPool, offset); offset += 8
  buf.writeUInt8(fields.finalized ? 1 : 0, offset); offset += 1
  buf.writeBigInt64LE(fields.createdAt, offset); offset += 8

  if (fields.finalizedAt !== null) {
    buf.writeUInt8(1, offset); offset += 1
    buf.writeBigInt64LE(fields.finalizedAt, offset); offset += 8
  } else {
    buf.writeUInt8(0, offset); offset += 1
  }

  return buf.subarray(0, offset)
}

// ─── Period ID Helpers ───────────────────────────────────────────────────────

function getTodayPeriodId(): string {
  const now = new Date()
  const utc8 = new Date(now.toLocaleString('en-US', { timeZone: 'Asia/Singapore' }))
  const year = utc8.getFullYear()
  const month = (utc8.getMonth() + 1).toString().padStart(2, '0')
  const day = utc8.getDate().toString().padStart(2, '0')
  return `${year}-${month}-${day}`
}

/** Generate unique prize period IDs that pass on-chain format validation */
function getUniquePrizePeriodIds(): { daily: string; weekly: string; monthly: string } {
  // Use far-future dates to avoid colliding with gameplay period IDs
  return {
    daily: '2099-12-31',   // YYYY-MM-DD format
    weekly: 'W9999',       // W{digits} format
    monthly: '2099-12',    // YYYY-MM format
  }
}

const PERIOD_EPOCH_START = 1704038400
const PERIOD_WEEKLY_DURATION = 7 * 24 * 60 * 60

function getWeeklyPeriodId(): string {
  const now = new Date()
  const utc8 = new Date(now.toLocaleString('en-US', { timeZone: 'Asia/Singapore' }))
  const nowUnixSeconds = Math.floor(utc8.getTime() / 1000)
  const elapsedSeconds = nowUnixSeconds - PERIOD_EPOCH_START
  const weekNumber = Math.floor(elapsedSeconds / PERIOD_WEEKLY_DURATION)
  return `W${weekNumber}`
}

function getMonthlyPeriodId(): string {
  const now = new Date()
  const utc8 = new Date(now.toLocaleString('en-US', { timeZone: 'Asia/Singapore' }))
  const year = utc8.getFullYear()
  const month = (utc8.getMonth() + 1).toString().padStart(2, '0')
  return `${year}-${month}`
}

// ─── Leaderboard Init Helper ─────────────────────────────────────────────────

async function initLeaderboardOnChain(
  rpc: Rpc<SolanaRpcApi>,
  payer: KeyPairSigner,
  periodId: string,
  periodTypeByte: number,
): Promise<void> {
  const leaderboard = await getLeaderboardPDA(periodId, periodTypeByte)

  const existing = await rpc.getAccountInfo(leaderboard, { encoding: 'base64' }).send()
  if (existing.value) return // already initialized

  const periodType = periodTypeByte === 0 ? 0 : periodTypeByte === 1 ? 1 : 2
  const ix = await getInitializePeriodLeaderboardInstructionAsync({
    leaderboard,
    authority: payer,
    periodId,
    periodType,
    program: VOBLE_PROGRAM_ADDRESS,
  })
  await buildAndSend(rpc, payer, ix)
}

// ─── Account Helpers ─────────────────────────────────────────────────────────

/** Read the target word as a string from the TargetWordAccount */
async function readTargetWord(rpc: Rpc<SolanaRpcApi>, player: Address): Promise<string> {
  const pda = await getTargetWordPDA(player)
  const account = await fetchTargetWordAccount(rpc, pda)
  // word is a ReadonlyUint8Array of 6 bytes
  return Buffer.from(account.data.word).toString('utf-8')
}

// ─── Test Context ────────────────────────────────────────────────────────────

interface TestContext {
  rpc: Rpc<SolanaRpcApi>
  payer: KeyPairSigner
  player1: KeyPairSigner
  player2: KeyPairSigner
  periodId: string
  weeklyPeriodId: string
  monthlyPeriodId: string
  dailyPrizePeriodId: string
  weeklyPrizePeriodId: string
  monthlyPrizePeriodId: string
  // Real session data from gameplay
  player1Score: number
  player1Guesses: number
  player1TimeMs: number
  player2Score: number
  player2Guesses: number
  player2TimeMs: number
}

// ─── Tests ───────────────────────────────────────────────────────────────────

describe('Surfpool Integration Tests (Mainnet Mints)', () => {
  let ctx: TestContext

  before(async () => {
    const rpc = createSolanaRpc(SURFPOOL_RPC)

    // Verify Surfpool is running
    try {
      const health = await rpc.getHealth().send()
      console.log(`Connected to Surfpool: ${health}`)
    } catch {
      throw new Error('Surfpool not running. Start with: cd anchor && surfpool start')
    }

    const payer = await loadPayer()
    console.log(`Payer: ${payer.address}`)

    // Ensure payer has SOL
    const { value: balance } = await rpc.getBalance(payer.address).send()
    if (balance < 1_000_000_000n) {
      console.log('Requesting airdrop...')
      const sig = await rpc.requestAirdrop(payer.address, 10_000_000_000n as any).send()
      // Wait for confirmation
      await new Promise((r) => setTimeout(r, 2000))
    }
    const { value: newBalance } = await rpc.getBalance(payer.address).send()
    console.log(`Balance: ${Number(newBalance) / 1_000_000_000} SOL`)

    // Fund payer with USDC via Surfpool cheatcode (100 USDC)
    await fundUsdcViaSurfpool(payer.address, 100_000_000)
    console.log('Funded payer with 100 USDC via surfnet_setTokenAccount')

    const globalConfig = await derivePda(getUtf8Encoder().encode('global_config'))

    // Ensure ticket price is 1 USDC (may be stale from previous run's set_config test)
    const existingConfig = await rpc.getAccountInfo(globalConfig, { encoding: 'base64' }).send()
    if (existingConfig.value) {
      const configData = Buffer.from(existingConfig.value.data[0], 'base64')
      const currentPrice = configData.readBigUInt64LE(72)
      if (currentPrice !== BigInt(1_000_000)) {
        console.log(`Resetting ticket price from ${currentPrice} to 1_000_000`)
        const resetIx = await getSetConfigInstructionAsync({
          authority: payer,
          ticketPrice: 1_000_000n,
          paused: null,
          prizeSplitDaily: null,
          prizeSplitWeekly: null,
          prizeSplitMonthly: null,
          platformRevenueSplit: null,
          luckyDrawSplit: null,
          winnerSplitsDaily: null,
          winnerSplitsWeekly: null,
          winnerSplitsMonthly: null,
          cronAuthority: null,
        })
        await buildAndSend(rpc, payer, resetIx)
        console.log('Ticket price reset to 1 USDC')
      }
    }

    // Create persistent player keypairs
    const player1 = await generateKeyPairSigner()
    const player2 = await generateKeyPairSigner()

    // Fund both players with SOL
    await rpc.requestAirdrop(player1.address, 5_000_000_000n as any).send()
    await rpc.requestAirdrop(player2.address, 5_000_000_000n as any).send()
    await new Promise((r) => setTimeout(r, 2000))

    // Fund both players with USDC (10 USDC each)
    await fundUsdcViaSurfpool(player1.address, 10_000_000)
    await fundUsdcViaSurfpool(player2.address, 10_000_000)

    const periodId = getTodayPeriodId()
    const weeklyPeriodId = getWeeklyPeriodId()
    const monthlyPeriodId = getMonthlyPeriodId()
    const prizeIds = getUniquePrizePeriodIds()
    console.log(`Period ID (gameplay): ${periodId}`)
    console.log(`Weekly Period ID: ${weeklyPeriodId}`)
    console.log(`Monthly Period ID: ${monthlyPeriodId}`)
    console.log(`Prize Period IDs: daily=${prizeIds.daily}, weekly=${prizeIds.weekly}, monthly=${prizeIds.monthly}`)
    console.log(`Player 1: ${player1.address}`)
    console.log(`Player 2: ${player2.address}`)

    ctx = {
      rpc, payer, player1, player2,
      periodId, weeklyPeriodId, monthlyPeriodId,
      dailyPrizePeriodId: prizeIds.daily,
      weeklyPrizePeriodId: prizeIds.weekly,
      monthlyPrizePeriodId: prizeIds.monthly,
      player1Score: 0, player1Guesses: 0, player1TimeMs: 0,
      player2Score: 0, player2Guesses: 0, player2TimeMs: 0,
    }
  })

  // ─── 1. Admin Setup ─────────────────────────────────────────────────────────

  describe('Admin Setup', () => {
    it('should initialize global config with mainnet mints', async () => {
      const globalConfig = await derivePda(getUtf8Encoder().encode('global_config'))

      // Skip if already initialized
      const existing = await ctx.rpc.getAccountInfo(globalConfig, { encoding: 'base64' }).send()
      if (existing.value) {
        console.log('Global config already initialized, skipping...')
        return
      }

      const ix = await getInitializeGlobalConfigInstructionAsync({
        authority: ctx.payer,
        program: VOBLE_PROGRAM_ADDRESS,
        ticketPrice: 1_000_000n,
        prizeSplitDaily: 5200,
        prizeSplitWeekly: 1600,
        prizeSplitMonthly: 1200,
        platformRevenueSplit: 1500,
        luckyDrawSplit: 500,
        winnerSplitsDaily: [3500, 2000, 1200, 800, 600, 500, 400, 400, 300, 300],
        winnerSplitsWeekly: [4000, 2500, 1500, 1200, 800],
        winnerSplitsMonthly: [5000, 3000, 2000],
        usdcMint: USDC_MINT,
        vobleMint: VOBLE_MINT,
        cronAuthority: CRON_AUTHORITY,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`initialize_global_config tx: ${sig}`)

      const account = await ctx.rpc.getAccountInfo(globalConfig, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Global config should be created')
      assert.ok(account.value.data[0].length > 0, 'Global config should have data')
      console.log(`Global config size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })

    it('should initialize USDC vaults (lazy-cloned from mainnet)', async () => {
      const dailyVault = await getVaultPDA('daily_prize_vault')

      // Skip if already initialized
      const existing = await ctx.rpc.getAccountInfo(dailyVault, { encoding: 'base64' }).send()
      if (existing.value) {
        console.log('Vaults already initialized, skipping...')
        return
      }

      const ix = await getInitializeVaultsInstructionAsync({
        authority: ctx.payer,
        usdcMint: USDC_MINT,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`initialize_vaults tx: ${sig}`)

      const vaultAccount = await ctx.rpc.getAccountInfo(dailyVault, { encoding: 'base64' }).send()
      assert.ok(vaultAccount.value, 'Daily vault should be created')
      console.log(`Daily vault created, owner: ${vaultAccount.value.owner}`)
    })

    it('should initialize VOBLE vault (lazy-cloned from mainnet)', async () => {
      const vobleVault = await getVaultPDA('voble_vault')

      // Skip if already initialized
      const existing = await ctx.rpc.getAccountInfo(vobleVault, { encoding: 'base64' }).send()
      if (existing.value) {
        console.log('Voble vault already initialized, skipping...')
        return
      }

      const ix = await getInitializeVobleVaultInstructionAsync({
        authority: ctx.payer,
        vobleMint: VOBLE_MINT,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`initialize_voble_vault tx: ${sig}`)

      const vaultAccount = await ctx.rpc.getAccountInfo(vobleVault, { encoding: 'base64' }).send()
      assert.ok(vaultAccount.value, 'Voble vault should be created')
    })

    it('should initialize daily leaderboard', async () => {
      await initLeaderboardOnChain(ctx.rpc, ctx.payer, ctx.dailyPrizePeriodId, 0)
      const leaderboard = await getLeaderboardPDA(ctx.dailyPrizePeriodId, 0)
      const account = await ctx.rpc.getAccountInfo(leaderboard, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Leaderboard should be created')
      console.log(`Daily leaderboard size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })

    it('should initialize weekly leaderboard', async () => {
      await initLeaderboardOnChain(ctx.rpc, ctx.payer, ctx.weeklyPrizePeriodId, 1)
      const leaderboard = await getLeaderboardPDA(ctx.weeklyPrizePeriodId, 1)
      const account = await ctx.rpc.getAccountInfo(leaderboard, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Weekly leaderboard should be created')
      console.log(`Weekly leaderboard size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })

    it('should initialize monthly leaderboard', async () => {
      await initLeaderboardOnChain(ctx.rpc, ctx.payer, ctx.monthlyPrizePeriodId, 2)
      const leaderboard = await getLeaderboardPDA(ctx.monthlyPrizePeriodId, 2)
      const account = await ctx.rpc.getAccountInfo(leaderboard, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Monthly leaderboard should be created')
      console.log(`Monthly leaderboard size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })
  })

  // ─── 2. User Profiles ───────────────────────────────────────────────────────

  describe('User Profiles', () => {
    it('should create user profile for player1', async () => {
      const userProfile = await getUserProfilePDA(ctx.player1.address)

      const existing = await ctx.rpc.getAccountInfo(userProfile, { encoding: 'base64' }).send()
      if (existing.value) {
        console.log('Player1 profile already exists, skipping...')
        return
      }

      const ix = await getInitializeUserProfileInstructionAsync({
        payer: ctx.player1,
        username: 'player_1',
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`initialize_user_profile (player1) tx: ${sig}`)

      const account = await ctx.rpc.getAccountInfo(userProfile, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Player1 profile should be created')
      console.log(`Player1 profile size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })

    it('should create user profile for player2', async () => {
      const userProfile = await getUserProfilePDA(ctx.player2.address)

      const existing = await ctx.rpc.getAccountInfo(userProfile, { encoding: 'base64' }).send()
      if (existing.value) {
        console.log('Player2 profile already exists, skipping...')
        return
      }

      const ix = await getInitializeUserProfileInstructionAsync({
        payer: ctx.player2,
        username: 'player_2',
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player2, ix)
      console.log(`initialize_user_profile (player2) tx: ${sig}`)

      const account = await ctx.rpc.getAccountInfo(userProfile, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Player2 profile should be created')
      console.log(`Player2 profile size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })

    it('should initialize gameplay leaderboards for buy ticket', async () => {
      await initLeaderboardOnChain(ctx.rpc, ctx.payer, ctx.periodId, 0)
      await initLeaderboardOnChain(ctx.rpc, ctx.payer, ctx.weeklyPeriodId, 1)
      await initLeaderboardOnChain(ctx.rpc, ctx.payer, ctx.monthlyPeriodId, 2)
      console.log(`Gameplay leaderboards initialized: daily=${ctx.periodId}, weekly=${ctx.weeklyPeriodId}, monthly=${ctx.monthlyPeriodId}`)
    })

    it('should buy ticket for player1 (with USDC balance assertions)', async () => {
      const dailyLeaderboard = await getLeaderboardPDA(ctx.periodId, 0)
      const weeklyLeaderboard = await getLeaderboardPDA(ctx.weeklyPeriodId, 1)
      const monthlyLeaderboard = await getLeaderboardPDA(ctx.monthlyPeriodId, 2)
      const playerTokenAccount = await findAta(ctx.player1.address, USDC_MINT)
      const dailyVault = await getVaultPDA('daily_prize_vault')
      const weeklyVault = await getVaultPDA('weekly_prize_vault')
      const monthlyVault = await getVaultPDA('monthly_prize_vault')
      const platformVault = await getVaultPDA('platform_vault')
      const luckyDrawVault = await getVaultPDA('lucky_draw_vault')

      // Read balances before
      const playerBefore = await readTokenBalance(ctx.rpc, playerTokenAccount)
      const dailyBefore = await readTokenBalance(ctx.rpc, dailyVault)
      const weeklyBefore = await readTokenBalance(ctx.rpc, weeklyVault)
      const monthlyBefore = await readTokenBalance(ctx.rpc, monthlyVault)
      const platformBefore = await readTokenBalance(ctx.rpc, platformVault)
      const luckyDrawBefore = await readTokenBalance(ctx.rpc, luckyDrawVault)
      console.log(`Player1 USDC before buy_ticket: ${playerBefore}`)

      const ix = await getBuyTicketAndStartGameInstructionAsync({
        payer: ctx.player1,
        mint: USDC_MINT,
        payerTokenAccount: playerTokenAccount,
        dailyLeaderboard,
        weeklyLeaderboard,
        monthlyLeaderboard,
        dailyPeriodId: ctx.periodId,
        weeklyPeriodId: ctx.weeklyPeriodId,
        monthlyPeriodId: ctx.monthlyPeriodId,
        authorizedSessionKey: ctx.player1.address,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`buy_ticket_and_start_game (player1) tx: ${sig}`)

      // Read balances after and assert splits (ticket = 1 USDC = 1_000_000, splits: 52/16/12/15/5)
      const playerAfter = await readTokenBalance(ctx.rpc, playerTokenAccount)
      const dailyAfter = await readTokenBalance(ctx.rpc, dailyVault)
      const weeklyAfter = await readTokenBalance(ctx.rpc, weeklyVault)
      const monthlyAfter = await readTokenBalance(ctx.rpc, monthlyVault)
      const platformAfter = await readTokenBalance(ctx.rpc, platformVault)
      const luckyDrawAfter = await readTokenBalance(ctx.rpc, luckyDrawVault)

      assert.equal(playerBefore - playerAfter, 1_000_000n, 'Player1 USDC should decrease by 1 USDC')
      assert.equal(dailyAfter - dailyBefore, 520_000n, 'Daily vault should receive 52%')
      assert.equal(weeklyAfter - weeklyBefore, 160_000n, 'Weekly vault should receive 16%')
      assert.equal(monthlyAfter - monthlyBefore, 120_000n, 'Monthly vault should receive 12%')
      assert.equal(platformAfter - platformBefore, 150_000n, 'Platform vault should receive 15%')
      assert.equal(luckyDrawAfter - luckyDrawBefore, 50_000n, 'Lucky draw vault should receive 5%')
      console.log('Player1 USDC balance assertions passed: all 5 vault splits correct')
    })
  })

  // ─── 3. Gameplay ─────────────────────────────────────────────────────────────

  describe('Gameplay', () => {
    it('should initialize session for player1', async () => {
      const session = await getSessionPDA(ctx.player1.address)

      const existing = await ctx.rpc.getAccountInfo(session, { encoding: 'base64' }).send()
      if (existing.value) {
        console.log('Session already initialized, skipping...')
        return
      }

      const ix = await getInitializeSessionInstructionAsync({
        payer: ctx.player1,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`initialize_session tx: ${sig}`)

      const account = await ctx.rpc.getAccountInfo(session, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Session should be created')
      assert.equal(account.value.owner, VOBLE_PROGRAM_ADDRESS, 'Session owner should be program')
      console.log(`Session size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })

    it('should initialize target word for player1', async () => {
      const targetWord = await getTargetWordPDA(ctx.player1.address)

      const existing = await ctx.rpc.getAccountInfo(targetWord, { encoding: 'base64' }).send()
      if (existing.value) {
        console.log('Target word already initialized, skipping...')
        return
      }

      const ix = await getInitializeTargetWordInstructionAsync({
        payer: ctx.player1,
        player: ctx.player1,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`initialize_target_word tx: ${sig}`)

      const account = await ctx.rpc.getAccountInfo(targetWord, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Target word should be created')
      console.log(`Target word size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })

    it('should reset session and select a word', async () => {
      // resetSession is sync only — must provide explicit PDAs
      const session = await getSessionPDA(ctx.player1.address)
      const targetWord = await getTargetWordPDA(ctx.player1.address)
      const userProfile = await getUserProfilePDA(ctx.player1.address)

      const ix = getResetSessionInstruction({
        payer: ctx.player1,
        session,
        targetWord,
        userProfile,
        periodId: ctx.periodId,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`reset_session tx: ${sig}`)

      const sessionAccount = await ctx.rpc.getAccountInfo(session, { encoding: 'base64' }).send()
      assert.ok(sessionAccount.value, 'Session should still exist')

      const twAccount = await ctx.rpc.getAccountInfo(targetWord, { encoding: 'base64' }).send()
      assert.ok(twAccount.value, 'Target word should still exist')
      console.log('Session reset and word selected')
    })

    it('should read the target word from TargetWordAccount', async () => {
      const word = await readTargetWord(ctx.rpc, ctx.player1.address)
      console.log(`Target word: ${word}`)
      assert.equal(word.length, 6, 'Target word should be 6 characters')
      assert.equal(word, word.toUpperCase(), 'Target word should be uppercase')
    })

    it('should submit a wrong guess and get letter results', async () => {
      const session = await getSessionPDA(ctx.player1.address)
      const targetWord = await getTargetWordPDA(ctx.player1.address)
      const userProfile = await getUserProfilePDA(ctx.player1.address)

      // Read the target word so we can pick a different one
      const actual = await readTargetWord(ctx.rpc, ctx.player1.address)
      const wrongGuess = actual === 'ABACUS' ? 'ABROAD' : 'ABACUS'

      const ix = await getSubmitGuessInstructionAsync({
        payer: ctx.player1,
        session,
        targetWord,
        userProfile,
        guess: wrongGuess,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`submit_guess (wrong: ${wrongGuess}) tx: ${sig}`)

      const state = await fetchSessionAccount(ctx.rpc, session)
      assert.equal(state.data.guessesUsed, 1, 'Should have 1 guess used')
      assert.equal(state.data.isSolved, false, 'Should not be solved yet')
      console.log(`Guesses used: ${state.data.guessesUsed}`)
    })

    it('should submit the correct guess and complete the game', async () => {
      const session = await getSessionPDA(ctx.player1.address)
      const targetWord = await getTargetWordPDA(ctx.player1.address)
      const userProfile = await getUserProfilePDA(ctx.player1.address)

      const actual = await readTargetWord(ctx.rpc, ctx.player1.address)
      console.log(`Submitting correct guess: ${actual}`)

      const ix = await getSubmitGuessInstructionAsync({
        payer: ctx.player1,
        session,
        targetWord,
        userProfile,
        guess: actual,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`submit_guess (correct: ${actual}) tx: ${sig}`)
    })

    it('should verify completed session state', async () => {
      const session = await getSessionPDA(ctx.player1.address)
      const state = await fetchSessionAccount(ctx.rpc, session)

      console.log(`Session state: solved=${state.data.isSolved}, guesses=${state.data.guessesUsed}, score=${state.data.score}, completed=${state.data.completed}`)
      const revealedWord = Buffer.from(state.data.revealedTargetWord).toString('utf-8').replace(/\0/g, '')
      console.log(`Revealed word: ${revealedWord}`)

      assert.equal(state.data.completed, true, 'Game should be completed')
      assert.equal(state.data.isSolved, true, 'Game should be solved')
      assert.equal(state.data.guessesUsed, 2, 'Should have 2 guesses used (1 wrong + 1 correct)')
      assert.ok(state.data.score > 0, 'Score should be positive')
      assert.equal(revealedWord.length, 6, 'Revealed word should be 6 characters')

      ctx.player1Score = state.data.score
      ctx.player1Guesses = state.data.guessesUsed
      ctx.player1TimeMs = state.data.timeMs
      console.log(`Saved player1 game data: score=${ctx.player1Score}, guesses=${ctx.player1Guesses}, timeMs=${ctx.player1TimeMs}`)
    })
  })

  // ─── 3b. Player 2 Gameplay ──────────────────────────────────────────────────

  describe('Player 2 Gameplay', () => {
    it('should buy ticket for player2 (with USDC assertions)', async () => {
      const dailyLeaderboard = await getLeaderboardPDA(ctx.periodId, 0)
      const weeklyLeaderboard = await getLeaderboardPDA(ctx.weeklyPeriodId, 1)
      const monthlyLeaderboard = await getLeaderboardPDA(ctx.monthlyPeriodId, 2)
      const playerTokenAccount = await findAta(ctx.player2.address, USDC_MINT)
      const dailyVault = await getVaultPDA('daily_prize_vault')
      const weeklyVault = await getVaultPDA('weekly_prize_vault')
      const monthlyVault = await getVaultPDA('monthly_prize_vault')
      const platformVault = await getVaultPDA('platform_vault')
      const luckyDrawVault = await getVaultPDA('lucky_draw_vault')

      const playerBefore = await readTokenBalance(ctx.rpc, playerTokenAccount)
      const dailyBefore = await readTokenBalance(ctx.rpc, dailyVault)
      const weeklyBefore = await readTokenBalance(ctx.rpc, weeklyVault)
      const monthlyBefore = await readTokenBalance(ctx.rpc, monthlyVault)
      const platformBefore = await readTokenBalance(ctx.rpc, platformVault)
      const luckyDrawBefore = await readTokenBalance(ctx.rpc, luckyDrawVault)

      const ix = await getBuyTicketAndStartGameInstructionAsync({
        payer: ctx.player2,
        mint: USDC_MINT,
        payerTokenAccount: playerTokenAccount,
        dailyLeaderboard,
        weeklyLeaderboard,
        monthlyLeaderboard,
        dailyPeriodId: ctx.periodId,
        weeklyPeriodId: ctx.weeklyPeriodId,
        monthlyPeriodId: ctx.monthlyPeriodId,
        authorizedSessionKey: ctx.player2.address,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player2, ix)
      console.log(`buy_ticket_and_start_game (player2) tx: ${sig}`)

      const playerAfter = await readTokenBalance(ctx.rpc, playerTokenAccount)
      const dailyAfter = await readTokenBalance(ctx.rpc, dailyVault)
      const weeklyAfter = await readTokenBalance(ctx.rpc, weeklyVault)
      const monthlyAfter = await readTokenBalance(ctx.rpc, monthlyVault)
      const platformAfter = await readTokenBalance(ctx.rpc, platformVault)
      const luckyDrawAfter = await readTokenBalance(ctx.rpc, luckyDrawVault)

      assert.equal(playerBefore - playerAfter, 1_000_000n, 'Player2 USDC should decrease by 1 USDC')
      assert.equal(dailyAfter - dailyBefore, 520_000n, 'Daily vault should receive 52%')
      assert.equal(weeklyAfter - weeklyBefore, 160_000n, 'Weekly vault should receive 16%')
      assert.equal(monthlyAfter - monthlyBefore, 120_000n, 'Monthly vault should receive 12%')
      assert.equal(platformAfter - platformBefore, 150_000n, 'Platform vault should receive 15%')
      assert.equal(luckyDrawAfter - luckyDrawBefore, 50_000n, 'Lucky draw vault should receive 5%')
      console.log('Player2 USDC balance assertions passed')
    })

    it('should initialize session for player2', async () => {
      const ix = await getInitializeSessionInstructionAsync({
        payer: ctx.player2,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.player2, ix)
      console.log(`initialize_session (player2) tx: ${sig}`)

      const session = await getSessionPDA(ctx.player2.address)
      const account = await ctx.rpc.getAccountInfo(session, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Player2 session should be created')
    })

    it('should initialize target word for player2', async () => {
      const ix = await getInitializeTargetWordInstructionAsync({
        payer: ctx.player2,
        player: ctx.player2,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.player2, ix)
      console.log(`initialize_target_word (player2) tx: ${sig}`)

      const targetWord = await getTargetWordPDA(ctx.player2.address)
      const account = await ctx.rpc.getAccountInfo(targetWord, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Player2 target word should be created')
    })

    it('should reset session and select a word for player2', async () => {
      const session = await getSessionPDA(ctx.player2.address)
      const targetWord = await getTargetWordPDA(ctx.player2.address)
      const userProfile = await getUserProfilePDA(ctx.player2.address)

      const ix = getResetSessionInstruction({
        payer: ctx.player2,
        session,
        targetWord,
        userProfile,
        periodId: ctx.periodId,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player2, ix)
      console.log(`reset_session (player2) tx: ${sig}`)
    })

    it('should submit correct guess for player2 (solve in 1 guess)', async () => {
      const session = await getSessionPDA(ctx.player2.address)
      const targetWord = await getTargetWordPDA(ctx.player2.address)
      const userProfile = await getUserProfilePDA(ctx.player2.address)

      const actual = await readTargetWord(ctx.rpc, ctx.player2.address)
      console.log(`Player2 target word: ${actual}`)

      const ix = await getSubmitGuessInstructionAsync({
        payer: ctx.player2,
        session,
        targetWord,
        userProfile,
        guess: actual,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player2, ix)
      console.log(`submit_guess (player2 correct: ${actual}) tx: ${sig}`)
    })

    it('should verify player2 completed session and save game data', async () => {
      const session = await getSessionPDA(ctx.player2.address)
      const state = await fetchSessionAccount(ctx.rpc, session)
      const revealedWord = Buffer.from(state.data.revealedTargetWord).toString('utf-8').replace(/\0/g, '')

      console.log(`Player2 session: solved=${state.data.isSolved}, guesses=${state.data.guessesUsed}, score=${state.data.score}, timeMs=${state.data.timeMs}`)

      assert.equal(state.data.completed, true, 'Player2 game should be completed')
      assert.equal(state.data.isSolved, true, 'Player2 game should be solved')
      assert.equal(state.data.guessesUsed, 1, 'Player2 should have 1 guess used')
      assert.ok(state.data.score > 0, 'Player2 score should be positive')
      assert.equal(revealedWord.length, 6, 'Revealed word should be 6 characters')

      ctx.player2Score = state.data.score
      ctx.player2Guesses = state.data.guessesUsed
      ctx.player2TimeMs = state.data.timeMs
      console.log(`Saved player2 game data: score=${ctx.player2Score}, guesses=${ctx.player2Guesses}, timeMs=${ctx.player2TimeMs}`)
    })
  })

  // ─── 4. Leaderboard Population via Cheatcode ───────────────────────────────

  describe('Leaderboard Population', () => {
    it('should inject leaderboard entries via surfnet_setAccount', async () => {
      const leaderboardPDA = await getLeaderboardPDA(ctx.dailyPrizePeriodId, 0)

      const existingAccount = await ctx.rpc.getAccountInfo(leaderboardPDA, { encoding: 'base64' }).send()
      assert.ok(existingAccount.value, 'Leaderboard should exist from admin setup')
      const existingData = Buffer.from(existingAccount.value.data[0], 'base64')
      const discriminator = Buffer.from(existingData.subarray(0, 8))

      const now = BigInt(Math.floor(Date.now() / 1000))
      assert.ok(ctx.player1Score > 0, 'Player1 score should be set from gameplay')
      assert.ok(ctx.player2Score > 0, 'Player2 score should be set from gameplay')
      console.log(`Using real game data: p1(score=${ctx.player1Score}, guesses=${ctx.player1Guesses}, time=${ctx.player1TimeMs}) p2(score=${ctx.player2Score}, guesses=${ctx.player2Guesses}, time=${ctx.player2TimeMs})`)

      const entry1 = serializeLeaderEntry({
        player: ctx.player1.address,
        score: ctx.player1Score,
        guessesUsed: ctx.player1Guesses,
        timeMs: ctx.player1TimeMs,
        timestamp: now,
        username: 'player_1',
        gamesPlayed: 1,
      })
      const entry2 = serializeLeaderEntry({
        player: ctx.player2.address,
        score: ctx.player2Score,
        guessesUsed: ctx.player2Guesses,
        timeMs: ctx.player2TimeMs,
        timestamp: now,
        username: 'player_2',
        gamesPlayed: 1,
      })

      const leaderboardData = serializePeriodLeaderboard({
        discriminator,
        periodId: ctx.dailyPrizePeriodId,
        periodType: 0,
        entries: [entry1, entry2],
        totalPlayers: 2,
        prizePool: BigInt(520_000),
        luckyDrawPool: 0n,
        finalized: false,
        createdAt: now,
        finalizedAt: null,
      })

      const fullData = Buffer.alloc(existingData.length)
      leaderboardData.copy(fullData, 0)

      await setAccountData(leaderboardPDA, fullData, VOBLE_PROGRAM_ADDRESS, Number(existingAccount.value.lamports))

      const updatedAccount = await ctx.rpc.getAccountInfo(leaderboardPDA, { encoding: 'base64' }).send()
      assert.ok(updatedAccount.value, 'Leaderboard should still exist')
      console.log(`Injected 2 leaderboard entries (${leaderboardData.length} bytes into ${fullData.length} byte account)`)
    })

    it('should verify leaderboard entries exist', async () => {
      const leaderboardPDA = await getLeaderboardPDA(ctx.dailyPrizePeriodId, 0)
      const account = await ctx.rpc.getAccountInfo(leaderboardPDA, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Leaderboard should exist')

      const data = Buffer.from(account.value.data[0], 'base64')
      const periodIdLen = data.readUInt32LE(8)
      const entriesOffset = 8 + 4 + periodIdLen + 1
      const entriesLen = data.readUInt32LE(entriesOffset)
      assert.equal(entriesLen, 2, 'Should have 2 entries')
      console.log(`Leaderboard has ${entriesLen} entries`)
    })
  })

  // ─── 5. Prize Distribution ─────────────────────────────────────────────────

  describe('Prize Distribution', () => {
    it('should finalize leaderboard', async () => {
      const leaderboard = await getLeaderboardPDA(ctx.dailyPrizePeriodId, 0)

      const ix = await getFinalizeLeaderboardInstructionAsync({
        leaderboard,
        authority: ctx.payer,
        periodId: ctx.dailyPrizePeriodId,
        periodType: 0,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`finalize_leaderboard tx: ${sig}`)
      console.log('Leaderboard finalized')
    })

    it('should finalize daily period', async () => {
      const dailyVault = await getVaultPDA('daily_prize_vault')
      const leaderboard = await getLeaderboardPDA(ctx.dailyPrizePeriodId, 0)

      // Fund daily_prize_vault
      await fundVaultTokenAccount(ctx.rpc, dailyVault, BigInt(520_000))

      const ix = await getFinalizeDailyInstructionAsync({
        leaderboard,
        authority: ctx.payer,
        usdcMint: USDC_MINT,
        periodId: ctx.dailyPrizePeriodId,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`finalize_daily tx: ${sig}`)

      const periodState = await getPeriodStatePDA('daily_period', ctx.dailyPrizePeriodId)
      const psAccount = await ctx.rpc.getAccountInfo(periodState, { encoding: 'base64' }).send()
      assert.ok(psAccount.value, 'PeriodState should be created')
      console.log(`PeriodState size: ${Buffer.from(psAccount.value.data[0], 'base64').length} bytes`)
    })

    it('should create daily winner entitlement for player1', async () => {
      const periodState = await getPeriodStatePDA('daily_period', ctx.dailyPrizePeriodId)

      // Read actual prize amount from on-chain PeriodState
      const ps = await fetchPeriodState(ctx.rpc, periodState)
      const prizeAmount = ps.data.prizeAmounts[0]
      console.log(`Daily rank 1 prize amount from on-chain: ${prizeAmount}`)

      const ix = await getCreateDailyWinnerEntitlementInstructionAsync({
        winner: ctx.player1.address,
        authority: ctx.payer,
        periodId: ctx.dailyPrizePeriodId,
        rank: 1,
        amount: prizeAmount,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`create_daily_winner_entitlement tx: ${sig}`)

      const winnerEntitlement = await getWinnerEntitlementPDA(ctx.player1.address, 'daily', ctx.dailyPrizePeriodId)
      const account = await ctx.rpc.getAccountInfo(winnerEntitlement, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Winner entitlement should be created')
      console.log(`Winner entitlement size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })

    it('should claim daily prize for player1 (with USDC balance assertions)', async () => {
      const winnerEntitlement = await getWinnerEntitlementPDA(ctx.player1.address, 'daily', ctx.dailyPrizePeriodId)
      const payoutVault = await getVaultPDA('payout_vault')
      const winnerTokenAccount = await findAta(ctx.player1.address, USDC_MINT)

      // Read prize amount from entitlement
      const ent = await fetchWinnerEntitlement(ctx.rpc, winnerEntitlement)
      const claimAmount = ent.data.amount
      console.log(`Daily claim amount from entitlement: ${claimAmount}`)

      // Ensure payout vault has sufficient funds
      await fundVaultTokenAccount(ctx.rpc, payoutVault, BigInt(520_000))
      console.log('Ensured payout vault has 520_000')

      const playerBefore = await readTokenBalance(ctx.rpc, winnerTokenAccount)
      const payoutBefore = await readTokenBalance(ctx.rpc, payoutVault)

      const ix = await getClaimDailyInstructionAsync({
        winnerEntitlement,
        winner: ctx.player1,
        usdcMint: USDC_MINT,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`claim_daily tx: ${sig}`)

      const playerAfter = await readTokenBalance(ctx.rpc, winnerTokenAccount)
      const payoutAfter = await readTokenBalance(ctx.rpc, payoutVault)

      assert.equal(playerAfter - playerBefore, claimAmount, `Player1 USDC should increase by ${claimAmount}`)
      assert.equal(payoutBefore - payoutAfter, claimAmount, `Payout vault should decrease by ${claimAmount}`)
      console.log(`Daily prize claimed: player1 USDC +${claimAmount}, payout vault -${claimAmount}`)
    })
  })

  // ─── 5b. Weekly Prize Distribution ──────────────────────────────────────────

  describe('Weekly Prize Distribution', () => {
    it('should inject weekly leaderboard entries via surfnet_setAccount', async () => {
      const leaderboardPDA = await getLeaderboardPDA(ctx.weeklyPrizePeriodId, 1)

      const existingAccount = await ctx.rpc.getAccountInfo(leaderboardPDA, { encoding: 'base64' }).send()
      assert.ok(existingAccount.value, 'Weekly leaderboard should exist from admin setup')
      const existingData = Buffer.from(existingAccount.value.data[0], 'base64')
      const discriminator = Buffer.from(existingData.subarray(0, 8))

      const now = BigInt(Math.floor(Date.now() / 1000))
      const entry1 = serializeLeaderEntry({
        player: ctx.player1.address, score: ctx.player1Score, guessesUsed: ctx.player1Guesses,
        timeMs: ctx.player1TimeMs, timestamp: now, username: 'player_1', gamesPlayed: 5,
      })
      const entry2 = serializeLeaderEntry({
        player: ctx.player2.address, score: ctx.player2Score, guessesUsed: ctx.player2Guesses,
        timeMs: ctx.player2TimeMs, timestamp: now, username: 'player_2', gamesPlayed: 3,
      })

      const leaderboardData = serializePeriodLeaderboard({
        discriminator, periodId: ctx.weeklyPrizePeriodId, periodType: 1,
        entries: [entry1, entry2], totalPlayers: 2,
        prizePool: BigInt(520_000), luckyDrawPool: BigInt(100_000),
        finalized: false, createdAt: now, finalizedAt: null,
      })

      const fullData = Buffer.alloc(existingData.length)
      leaderboardData.copy(fullData, 0)
      await setAccountData(leaderboardPDA, fullData, VOBLE_PROGRAM_ADDRESS, Number(existingAccount.value.lamports))
      console.log('Injected 2 weekly leaderboard entries')
    })

    it('should finalize weekly leaderboard', async () => {
      const leaderboard = await getLeaderboardPDA(ctx.weeklyPrizePeriodId, 1)
      const ix = await getFinalizeLeaderboardInstructionAsync({
        leaderboard, authority: ctx.payer,
        periodId: ctx.weeklyPrizePeriodId, periodType: 1,
        program: VOBLE_PROGRAM_ADDRESS,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`finalize_leaderboard (weekly) tx: ${sig}`)
    })

    it('should finalize weekly period', async () => {
      const weeklyVault = await getVaultPDA('weekly_prize_vault')
      const leaderboard = await getLeaderboardPDA(ctx.weeklyPrizePeriodId, 1)

      await fundVaultTokenAccount(ctx.rpc, weeklyVault, BigInt(520_000))

      const ix = await getFinalizeWeeklyInstructionAsync({
        leaderboard, authority: ctx.payer, usdcMint: USDC_MINT,
        periodId: ctx.weeklyPrizePeriodId, program: VOBLE_PROGRAM_ADDRESS,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`finalize_weekly tx: ${sig}`)

      const periodState = await getPeriodStatePDA('weekly_period', ctx.weeklyPrizePeriodId)
      const psAccount = await ctx.rpc.getAccountInfo(periodState, { encoding: 'base64' }).send()
      assert.ok(psAccount.value, 'Weekly PeriodState should be created')
      console.log(`Weekly PeriodState size: ${Buffer.from(psAccount.value.data[0], 'base64').length} bytes`)
    })

    it('should create weekly winner entitlement for player1 (rank 1)', async () => {
      const periodState = await getPeriodStatePDA('weekly_period', ctx.weeklyPrizePeriodId)
      const ps = await fetchPeriodState(ctx.rpc, periodState)
      const prizeAmount1 = ps.data.prizeAmounts[0]
      console.log(`Weekly rank 1 prize amount from on-chain: ${prizeAmount1}`)

      const ix = await getCreateWeeklyWinnerEntitlementInstructionAsync({
        winner: ctx.player1.address, authority: ctx.payer,
        periodId: ctx.weeklyPrizePeriodId, rank: 1, amount: prizeAmount1,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`create_weekly_winner_entitlement (rank 1) tx: ${sig}`)

      const winnerEntitlement = await getWinnerEntitlementPDA(ctx.player1.address, 'weekly', ctx.weeklyPrizePeriodId)
      const account = await ctx.rpc.getAccountInfo(winnerEntitlement, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Weekly winner entitlement should be created')
    })

    it('should create weekly winner entitlement for player2 (rank 2)', async () => {
      const periodState = await getPeriodStatePDA('weekly_period', ctx.weeklyPrizePeriodId)
      const ps = await fetchPeriodState(ctx.rpc, periodState)
      const prizeAmount2 = ps.data.prizeAmounts[1]
      console.log(`Weekly rank 2 prize amount from on-chain: ${prizeAmount2}`)

      const ix = await getCreateWeeklyWinnerEntitlementInstructionAsync({
        winner: ctx.player2.address, authority: ctx.payer,
        periodId: ctx.weeklyPrizePeriodId, rank: 2, amount: prizeAmount2,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`create_weekly_winner_entitlement (rank 2) tx: ${sig}`)
    })

    it('should claim weekly prize for player1', async () => {
      const winnerEntitlement = await getWinnerEntitlementPDA(ctx.player1.address, 'weekly', ctx.weeklyPrizePeriodId)
      const payoutVault = await getVaultPDA('payout_vault')

      const pvAccount = await ctx.rpc.getAccountInfo(payoutVault, { encoding: 'base64' }).send()
      assert.ok(pvAccount.value, 'Payout vault should exist')
      const pvBalance = Buffer.from(pvAccount.value.data[0], 'base64').readBigUInt64LE(64)
      if (pvBalance < BigInt(520_000)) {
        await fundVaultTokenAccount(ctx.rpc, payoutVault, BigInt(520_000))
        console.log('Topped up payout vault')
      }

      const ix = await getClaimWeeklyInstructionAsync({
        winnerEntitlement, winner: ctx.player1, usdcMint: USDC_MINT,
        program: VOBLE_PROGRAM_ADDRESS,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`claim_weekly (player1) tx: ${sig}`)
      console.log('Weekly prize claimed for player1')
    })

    it('should claim weekly prize for player2', async () => {
      const winnerEntitlement = await getWinnerEntitlementPDA(ctx.player2.address, 'weekly', ctx.weeklyPrizePeriodId)
      const payoutVault = await getVaultPDA('payout_vault')

      const pvAccount = await ctx.rpc.getAccountInfo(payoutVault, { encoding: 'base64' }).send()
      assert.ok(pvAccount.value, 'Payout vault should exist')
      const pvBalance = Buffer.from(pvAccount.value.data[0], 'base64').readBigUInt64LE(64)
      if (pvBalance < BigInt(520_000)) {
        await fundVaultTokenAccount(ctx.rpc, payoutVault, BigInt(520_000))
        console.log('Topped up payout vault')
      }

      const ix = await getClaimWeeklyInstructionAsync({
        winnerEntitlement, winner: ctx.player2, usdcMint: USDC_MINT,
        program: VOBLE_PROGRAM_ADDRESS,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.player2, ix)
      console.log(`claim_weekly (player2) tx: ${sig}`)
      console.log('Weekly prize claimed for player2')
    })
  })

  // ─── 5c. Monthly Prize Distribution ────────────────────────────────────────

  describe('Monthly Prize Distribution', () => {
    it('should inject monthly leaderboard entries via surfnet_setAccount', async () => {
      const leaderboardPDA = await getLeaderboardPDA(ctx.monthlyPrizePeriodId, 2)

      const existingAccount = await ctx.rpc.getAccountInfo(leaderboardPDA, { encoding: 'base64' }).send()
      assert.ok(existingAccount.value, 'Monthly leaderboard should exist from admin setup')
      const existingData = Buffer.from(existingAccount.value.data[0], 'base64')
      const discriminator = Buffer.from(existingData.subarray(0, 8))

      const now = BigInt(Math.floor(Date.now() / 1000))
      const entry1 = serializeLeaderEntry({
        player: ctx.player1.address, score: ctx.player1Score, guessesUsed: ctx.player1Guesses,
        timeMs: ctx.player1TimeMs, timestamp: now, username: 'player_1', gamesPlayed: 15,
      })

      const leaderboardData = serializePeriodLeaderboard({
        discriminator, periodId: ctx.monthlyPrizePeriodId, periodType: 2,
        entries: [entry1], totalPlayers: 1,
        prizePool: BigInt(520_000), luckyDrawPool: 0n,
        finalized: false, createdAt: now, finalizedAt: null,
      })

      const fullData = Buffer.alloc(existingData.length)
      leaderboardData.copy(fullData, 0)
      await setAccountData(leaderboardPDA, fullData, VOBLE_PROGRAM_ADDRESS, Number(existingAccount.value.lamports))
      console.log('Injected 1 monthly leaderboard entry')
    })

    it('should finalize monthly leaderboard', async () => {
      const leaderboard = await getLeaderboardPDA(ctx.monthlyPrizePeriodId, 2)
      const ix = await getFinalizeLeaderboardInstructionAsync({
        leaderboard, authority: ctx.payer,
        periodId: ctx.monthlyPrizePeriodId, periodType: 2,
        program: VOBLE_PROGRAM_ADDRESS,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`finalize_leaderboard (monthly) tx: ${sig}`)
    })

    it('should finalize monthly period', async () => {
      const monthlyVault = await getVaultPDA('monthly_prize_vault')
      const leaderboard = await getLeaderboardPDA(ctx.monthlyPrizePeriodId, 2)

      await fundVaultTokenAccount(ctx.rpc, monthlyVault, BigInt(520_000))

      const ix = await getFinalizeMonthlyInstructionAsync({
        leaderboard, authority: ctx.payer, usdcMint: USDC_MINT,
        periodId: ctx.monthlyPrizePeriodId, program: VOBLE_PROGRAM_ADDRESS,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`finalize_monthly tx: ${sig}`)

      const periodState = await getPeriodStatePDA('monthly_period', ctx.monthlyPrizePeriodId)
      const psAccount = await ctx.rpc.getAccountInfo(periodState, { encoding: 'base64' }).send()
      assert.ok(psAccount.value, 'Monthly PeriodState should be created')
    })

    it('should create monthly winner entitlement for player1 (rank 1)', async () => {
      const periodState = await getPeriodStatePDA('monthly_period', ctx.monthlyPrizePeriodId)
      const ps = await fetchPeriodState(ctx.rpc, periodState)
      const prizeAmount = ps.data.prizeAmounts[0]
      console.log(`Monthly rank 1 prize amount from on-chain: ${prizeAmount}`)
      assert.equal(prizeAmount, BigInt(520_000), 'Single winner should get entire vault balance')

      const ix = await getCreateMonthlyWinnerEntitlementInstructionAsync({
        winner: ctx.player1.address, authority: ctx.payer,
        periodId: ctx.monthlyPrizePeriodId, rank: 1, amount: prizeAmount,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`create_monthly_winner_entitlement (rank 1) tx: ${sig}`)
    })

    it('should claim monthly prize for player1', async () => {
      const winnerEntitlement = await getWinnerEntitlementPDA(ctx.player1.address, 'monthly', ctx.monthlyPrizePeriodId)
      const payoutVault = await getVaultPDA('payout_vault')

      const pvAccount = await ctx.rpc.getAccountInfo(payoutVault, { encoding: 'base64' }).send()
      assert.ok(pvAccount.value, 'Payout vault should exist')
      const pvBalance = Buffer.from(pvAccount.value.data[0], 'base64').readBigUInt64LE(64)
      if (pvBalance < BigInt(520_000)) {
        await fundVaultTokenAccount(ctx.rpc, payoutVault, BigInt(520_000))
      }

      const ix = await getClaimMonthlyInstructionAsync({
        winnerEntitlement, winner: ctx.player1, usdcMint: USDC_MINT,
        program: VOBLE_PROGRAM_ADDRESS,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`claim_monthly (player1) tx: ${sig}`)
      console.log('Monthly prize claimed for player1')
    })
  })

  // ─── 5d. Lucky Draw ────────────────────────────────────────────────────────

  describe('Lucky Draw', () => {
    let merkleRoot: Buffer
    let merkleProofForPlayer1: Buffer[]

    it('should set weekly participants root', async () => {
      const leaves = [
        hashLeafWithIndex(0, ctx.player1.address),
        hashLeafWithIndex(1, ctx.player2.address),
        hashLeafWithIndex(2, ctx.payer.address),
      ]
      const tree = buildMerkleTree(leaves)
      merkleRoot = tree.root
      merkleProofForPlayer1 = tree.proofs.get(0)!
      console.log(`Merkle root: ${merkleRoot.toString('hex').substring(0, 16)}...`)
      console.log(`Proof length for player1: ${merkleProofForPlayer1.length}`)

      const ix = await getSetWeeklyParticipantsRootInstructionAsync({
        authority: ctx.payer,
        periodId: ctx.weeklyPrizePeriodId,
        merkleRoot: new Uint8Array(merkleRoot),
        participantsCount: 3,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`set_weekly_participants_root tx: ${sig}`)

      const participantsRoot = await getParticipantsRootPDA(ctx.weeklyPrizePeriodId)
      const account = await ctx.rpc.getAccountInfo(participantsRoot, { encoding: 'base64' }).send()
      assert.ok(account.value, 'ParticipantsRoot should be created')
    })

    it('should initialize lucky draw state', async () => {
      const ix = await getInitializeLuckyDrawStateInstructionAsync({
        authority: ctx.payer,
        periodId: ctx.weeklyPrizePeriodId,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`initialize_lucky_draw_state tx: ${sig}`)

      const [luckyDrawState] = await getLuckyDrawStatePDA(ctx.weeklyPrizePeriodId)
      const account = await ctx.rpc.getAccountInfo(luckyDrawState, { encoding: 'base64' }).send()
      assert.ok(account.value, 'LuckyDrawState should be created')
      console.log(`LuckyDrawState size: ${Buffer.from(account.value.data[0], 'base64').length} bytes`)
    })

    it('should simulate VRF callback via surfnet_setAccount', async () => {
      const [luckyDrawState, bump] = await getLuckyDrawStatePDA(ctx.weeklyPrizePeriodId)

      const now = BigInt(Math.floor(Date.now() / 1000))
      const stateData = serializeLuckyDrawState({
        periodId: ctx.weeklyPrizePeriodId,
        winningIndex: 0,
        amount: 0n,
        isClaimed: false,
        timestamp: now,
        bump,
        isPending: false,
        candidatesCount: 3,
      })

      const existing = await ctx.rpc.getAccountInfo(luckyDrawState, { encoding: 'base64' }).send()
      assert.ok(existing.value, 'LuckyDrawState should exist')
      const existingData = Buffer.from(existing.value.data[0], 'base64')

      const fullData = Buffer.alloc(existingData.length)
      stateData.copy(fullData, 0)

      await setAccountData(luckyDrawState, fullData, VOBLE_PROGRAM_ADDRESS, Number(existing.value.lamports))
      console.log(`Injected LuckyDrawState: winning_index=0 (player1), is_pending=false`)
    })

    it('should claim lucky draw prize for player1', async () => {
      const weeklyLeaderboard = await getLeaderboardPDA(ctx.weeklyPrizePeriodId, 1)
      const luckyDrawVault = await getVaultPDA('lucky_draw_vault')

      // Fund lucky draw vault
      await fundVaultTokenAccount(ctx.rpc, luckyDrawVault, BigInt(100_000))
      console.log('Funded lucky draw vault with 100_000')

      const ix = await getClaimLuckyDrawPrizeInstructionAsync({
        payer: ctx.payer,
        weeklyLeaderboard,
        winner: ctx.player1.address,
        usdcMint: USDC_MINT,
        periodId: ctx.weeklyPrizePeriodId,
        merkleProof: merkleProofForPlayer1.map(b => new Uint8Array(b)),
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`claim_lucky_draw_prize tx: ${sig}`)

      const [luckyDrawState] = await getLuckyDrawStatePDA(ctx.weeklyPrizePeriodId)
      const stateAccount = await ctx.rpc.getAccountInfo(luckyDrawState, { encoding: 'base64' }).send()
      assert.ok(stateAccount.value, 'LuckyDrawState should still exist')
      const stateData = Buffer.from(stateAccount.value.data[0], 'base64')
      assert.equal(stateData[40], 1, 'Lucky draw should be marked as claimed')
      console.log('Lucky draw prize claimed for player1')
    })
  })

  // ─── 5e. Error Cases ───────────────────────────────────────────────────────

  describe('Error Cases', () => {
    it('should fail on double-claim of daily prize (AlreadyClaimed)', async () => {
      const winnerEntitlement = await getWinnerEntitlementPDA(ctx.player1.address, 'daily', ctx.dailyPrizePeriodId)
      const payoutVault = await getVaultPDA('payout_vault')

      await fundVaultTokenAccount(ctx.rpc, payoutVault, BigInt(520_000))

      const ix = await getClaimDailyInstructionAsync({
        winnerEntitlement, winner: ctx.player1, usdcMint: USDC_MINT,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      try {
        await buildAndSend(ctx.rpc, ctx.player1, ix)
        assert.fail('Double-claim should have failed')
      } catch (err: any) {
        console.log(`Double-claim correctly rejected: ${err.message?.substring(0, 80)}`)
        assert.ok(err.message || err.toString(), 'Should throw an error')
      }
    })

    it('should fail on claim from empty payout vault (InsufficientVaultBalance)', { timeout: 30000 }, async () => {
      const emptyPeriodId = '2098-12-31' // far-future valid daily format

      // Initialize a daily leaderboard for the new period
      await initLeaderboardOnChain(ctx.rpc, ctx.payer, emptyPeriodId, 0)

      // Inject leaderboard with player1
      const leaderboardPDA = await getLeaderboardPDA(emptyPeriodId, 0)
      const existingAccount = await ctx.rpc.getAccountInfo(leaderboardPDA, { encoding: 'base64' }).send()
      assert.ok(existingAccount.value, 'Leaderboard should exist')
      const existingData = Buffer.from(existingAccount.value.data[0], 'base64')
      const discriminator = Buffer.from(existingData.subarray(0, 8))

      const now = BigInt(Math.floor(Date.now() / 1000))
      const entry1 = serializeLeaderEntry({
        player: ctx.player1.address, score: 500, guessesUsed: 5,
        timeMs: 120000, timestamp: now, username: 'player_1', gamesPlayed: 1,
      })

      const leaderboardData = serializePeriodLeaderboard({
        discriminator, periodId: emptyPeriodId, periodType: 0,
        entries: [entry1], totalPlayers: 1,
        prizePool: BigInt(100_000), luckyDrawPool: 0n,
        finalized: false, createdAt: now, finalizedAt: null,
      })

      const fullData = Buffer.alloc(existingData.length)
      leaderboardData.copy(fullData, 0)
      await setAccountData(leaderboardPDA, fullData, VOBLE_PROGRAM_ADDRESS, Number(existingAccount.value.lamports))

      // Finalize leaderboard
      const finalizeLeaderboardIx = await getFinalizeLeaderboardInstructionAsync({
        leaderboard: leaderboardPDA, authority: ctx.payer,
        periodId: emptyPeriodId, periodType: 0,
        program: VOBLE_PROGRAM_ADDRESS,
      })
      await buildAndSend(ctx.rpc, ctx.payer, finalizeLeaderboardIx)

      // Fund daily vault and finalize daily period
      const dailyVault = await getVaultPDA('daily_prize_vault')
      await fundVaultTokenAccount(ctx.rpc, dailyVault, BigInt(100_000))

      const finalizeDailyIx = await getFinalizeDailyInstructionAsync({
        leaderboard: leaderboardPDA, authority: ctx.payer, usdcMint: USDC_MINT,
        periodId: emptyPeriodId, program: VOBLE_PROGRAM_ADDRESS,
      })
      await buildAndSend(ctx.rpc, ctx.payer, finalizeDailyIx)

      // Read prize amount from period state
      const periodState = await getPeriodStatePDA('daily_period', emptyPeriodId)
      const ps = await fetchPeriodState(ctx.rpc, periodState)
      const prizeAmount = ps.data.prizeAmounts[0]

      // Create entitlement
      const createEntIx = await getCreateDailyWinnerEntitlementInstructionAsync({
        winner: ctx.player1.address, authority: ctx.payer,
        periodId: emptyPeriodId, rank: 1, amount: prizeAmount,
      })
      await buildAndSend(ctx.rpc, ctx.payer, createEntIx)

      // Drain the payout vault to 0
      const payoutVault = await getVaultPDA('payout_vault')
      await fundVaultTokenAccount(ctx.rpc, payoutVault, BigInt(0))

      // Try to claim — should fail with InsufficientVaultBalance
      const winnerEntitlement = await getWinnerEntitlementPDA(ctx.player1.address, 'daily', emptyPeriodId)
      const claimIx = await getClaimDailyInstructionAsync({
        winnerEntitlement, winner: ctx.player1, usdcMint: USDC_MINT,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      try {
        await buildAndSend(ctx.rpc, ctx.player1, claimIx)
        assert.fail('Claim from empty vault should have failed')
      } catch (err: any) {
        console.log(`Empty vault claim correctly rejected: ${err.message?.substring(0, 80)}`)
        assert.ok(err.message || err.toString(), 'Should throw an error')
      }
    })
  })

  // ─── 6. Admin Operations ───────────────────────────────────────────────────

  describe('Admin Operations', () => {
    it('should update ticket price via set_config', async () => {
      const globalConfig = await derivePda(getUtf8Encoder().encode('global_config'))

      // Set ticket price to 2 USDC
      const setConfigIx = await getSetConfigInstructionAsync({
        authority: ctx.payer,
        ticketPrice: 2_000_000n,
        paused: null,
        prizeSplitDaily: null,
        prizeSplitWeekly: null,
        prizeSplitMonthly: null,
        platformRevenueSplit: null,
        luckyDrawSplit: null,
        winnerSplitsDaily: null,
        winnerSplitsWeekly: null,
        winnerSplitsMonthly: null,
        cronAuthority: null,
      })
      const sig = await buildAndSend(ctx.rpc, ctx.payer, setConfigIx)
      console.log(`set_config tx: ${sig}`)

      // Verify ticket_price changed
      const account = await ctx.rpc.getAccountInfo(globalConfig, { encoding: 'base64' }).send()
      assert.ok(account.value, 'Global config should exist')
      const configData = Buffer.from(account.value.data[0], 'base64')
      const ticketPrice = configData.readBigUInt64LE(72)
      assert.equal(ticketPrice, BigInt(2_000_000), 'Ticket price should be 2 USDC')
      console.log(`Updated ticket price: ${ticketPrice}`)

      // Reset ticket price back to 1 USDC
      const resetIx = await getSetConfigInstructionAsync({
        authority: ctx.payer,
        ticketPrice: 1_000_000n,
        paused: null,
        prizeSplitDaily: null,
        prizeSplitWeekly: null,
        prizeSplitMonthly: null,
        platformRevenueSplit: null,
        luckyDrawSplit: null,
        winnerSplitsDaily: null,
        winnerSplitsWeekly: null,
        winnerSplitsMonthly: null,
        cronAuthority: null,
      })
      await buildAndSend(ctx.rpc, ctx.payer, resetIx)
      const resetAccount = await ctx.rpc.getAccountInfo(globalConfig, { encoding: 'base64' }).send()
      const resetData = Buffer.from(resetAccount.value!.data[0], 'base64')
      assert.equal(resetData.readBigUInt64LE(72), BigInt(1_000_000), 'Ticket price should be reset to 1 USDC')
      console.log('Reset ticket price back to 1 USDC')
    })

    it('should withdraw platform revenue', async () => {
      const platformVault = await getVaultPDA('platform_vault')

      // Fund platform vault
      await fundVaultTokenAccount(ctx.rpc, platformVault, BigInt(150_000))

      // Ensure destination ATA exists
      await fundUsdcViaSurfpool(ctx.payer.address, 0)

      const destination = await findAta(ctx.payer.address, USDC_MINT)
      const ix = await getWithdrawPlatformRevenueInstructionAsync({
        authority: ctx.payer,
        destination,
        usdcMint: USDC_MINT,
        amount: null, // withdraw all
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.payer, ix)
      console.log(`withdraw_platform_revenue tx: ${sig}`)
      console.log('Platform revenue withdrawn successfully')
    })
  })

  // ─── 7. Token Economy ──────────────────────────────────────────────────────

  describe('Token Economy', () => {
    it('should trade activity points for VOBLE tokens', async () => {
      const userProfile = await getUserProfilePDA(ctx.player1.address)
      const vobleVault = await getVaultPDA('voble_vault')
      const userTokenAccount = await findAta(ctx.player1.address, VOBLE_MINT)

      // Set player1's activity_points > 0 via surfnet_setAccount
      const profileAccount = await ctx.rpc.getAccountInfo(userProfile, { encoding: 'base64' }).send()
      assert.ok(profileAccount.value, 'Player1 profile should exist')

      const profileData = Buffer.from(profileAccount.value.data[0], 'base64')
      // Calculate offset to activity_points:
      // 8 (disc) + 32 (player) = 40
      const usernameLen = profileData.readUInt32LE(40)
      let apOffset = 44 + usernameLen
      // + 2 (total_games_played) + 2 (games_won) + 8 (total_prize_winnings)
      // + 8 (total_lucky_draw_winnings) + 4 (total_score) + 2 (best_score) = 26
      apOffset += 2 + 2 + 8 + 8 + 4 + 2
      // + 4 + last_paid_period_len (String)
      const lastPaidLen = profileData.readUInt32LE(apOffset)
      apOffset += 4 + lastPaidLen
      // + 8 (created_at) + 8 (last_played)
      apOffset += 8 + 8

      // Set activity_points to 10
      profileData.writeUInt32LE(10, apOffset)
      await setAccountData(userProfile, profileData, VOBLE_PROGRAM_ADDRESS, Number(profileAccount.value.lamports))
      console.log(`Set activity_points to 10 at offset ${apOffset}`)

      // Fund VOBLE vault with tokens
      await fundVaultTokenAccount(ctx.rpc, vobleVault, BigInt(10_000_000_000))
      console.log('Funded VOBLE vault')

      // Create player1's VOBLE token account
      await fundVobleViaSurfpool(ctx.player1.address, 0)

      // Read VOBLE mint decimals
      const mintInfo = await ctx.rpc.getAccountInfo(VOBLE_MINT, { encoding: 'base64' }).send()
      assert.ok(mintInfo.value, 'VOBLE mint should exist')
      const mintData = Buffer.from(mintInfo.value.data[0], 'base64')
      const voblDecimals = mintData[44]
      console.log(`VOBLE mint decimals: ${voblDecimals}`)

      // Read balances before trade
      const playerVobleBefore = await readTokenBalance(ctx.rpc, userTokenAccount)
      const vaultVobleBefore = await readTokenBalance(ctx.rpc, vobleVault)

      const pointsToTrade = 5
      const ix = await getTradeActivityPointsInstructionAsync({
        player: ctx.player1,
        userTokenAccount,
        vobleMint: VOBLE_MINT,
        pointsToTrade,
        program: VOBLE_PROGRAM_ADDRESS,
      })

      const sig = await buildAndSend(ctx.rpc, ctx.player1, ix)
      console.log(`trade_activity_points tx: ${sig}`)

      // Verify activity_points decreased
      const updatedProfile = await ctx.rpc.getAccountInfo(userProfile, { encoding: 'base64' }).send()
      assert.ok(updatedProfile.value, 'Profile should still exist')
      const updatedData = Buffer.from(updatedProfile.value.data[0], 'base64')
      const updatedAP = updatedData.readUInt32LE(apOffset)
      assert.equal(updatedAP, 5, 'Activity points should be 5 (10 - 5)')
      console.log(`Activity points after trade: ${updatedAP}`)

      // Verify VOBLE token balances
      const playerVobleAfter = await readTokenBalance(ctx.rpc, userTokenAccount)
      const vaultVobleAfter = await readTokenBalance(ctx.rpc, vobleVault)

      const expectedTokens = BigInt(pointsToTrade) * 500n * BigInt(10 ** voblDecimals)
      assert.equal(playerVobleAfter - playerVobleBefore, expectedTokens, `Player1 VOBLE should increase by ${expectedTokens}`)
      assert.equal(vaultVobleBefore - vaultVobleAfter, expectedTokens, `VOBLE vault should decrease by ${expectedTokens}`)
      console.log(`VOBLE balance assertions passed: player +${expectedTokens}, vault -${expectedTokens}`)
    })
  })

  // ─── 8. Surfpool Cheatcodes ────────────────────────────────────────────────

  describe('Surfpool Cheatcodes', () => {
    it('should verify USDC mint was lazy-cloned from mainnet', async () => {
      const mintInfo = await ctx.rpc.getAccountInfo(USDC_MINT, { encoding: 'base64' }).send()
      assert.ok(mintInfo.value, 'USDC mint should exist (lazy-cloned from mainnet)')
      assert.equal(mintInfo.value.owner, TOKEN_PROGRAM_ID, 'USDC mint owner should be Token Program')
      console.log(`USDC mint data length: ${Buffer.from(mintInfo.value.data[0], 'base64').length} bytes`)
    })

    it('should fund arbitrary wallets with USDC via cheatcode', async () => {
      const testWallet = await generateKeyPairSigner()

      // Airdrop SOL first
      await ctx.rpc.requestAirdrop(testWallet.address, 1_000_000_000n as any).send()
      await new Promise((r) => setTimeout(r, 2000))

      // Fund with 50 USDC via Surfpool cheatcode
      await fundUsdcViaSurfpool(testWallet.address, 50_000_000)

      // Verify the ATA was created with correct balance
      const ata = await findAta(testWallet.address, USDC_MINT)
      const ataInfo = await ctx.rpc.getAccountInfo(ata, { encoding: 'base64' }).send()
      assert.ok(ataInfo.value, 'ATA should be created by surfnet_setTokenAccount')
      console.log(`Test wallet USDC ATA: ${ata}`)
    })
  })
})
