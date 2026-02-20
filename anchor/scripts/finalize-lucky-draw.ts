/**
 * Finalize Weekly Lucky Draw
 *
 * This script runs the weekly lucky draw using VRF to select a random winner
 * from players who participated but didn't make the top 3.
 *
 * Usage:
 *   bun scripts/finalize-lucky-draw.ts --auto         # Auto mode (runs on Mondays)
 *   bun scripts/finalize-lucky-draw.ts W56             # Manual mode with period ID
 */

// Load environment variables from root .env files
import { config } from 'dotenv'
import { resolve } from 'path'
config({ path: resolve(__dirname, '../../.env.local') })
config({ path: resolve(__dirname, '../../.env') })

import {
  address,
  createTransactionMessage,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  appendTransactionMessageInstruction,
  signTransactionMessageWithSigners,
  pipe,
  type Address,
} from '@solana/kit'
import pg from 'pg'
import {
  getInitializeLuckyDrawStateInstructionAsync,
  getRequestLuckyDrawInstructionAsync,
  getSetWeeklyParticipantsRootInstructionAsync,
} from '../../clients/js/src/generated/instructions'
import {
  fetchGlobalConfig,
  fetchPeriodLeaderboard,
  fetchMaybeLuckyDrawState,
  fetchMaybeWeeklyParticipantsRoot,
} from '../../clients/js/src/generated/accounts'
import { VOBLE_PROGRAM_ADDRESS } from '../../clients/js/src/generated/programs'
import { loadWallet, getRpc, sendAndConfirmTx, derivePda, getPreviousWeeklyPeriodId, isMondayInUtc8 } from './utils'

// ============ MERKLE TREE UTILITIES ============

import { keccak256 } from 'js-sha3'

function keccakHash(data: Buffer): Buffer {
  return Buffer.from(keccak256.arrayBuffer(data))
}

function hashLeaf(pubkey: Address): Buffer {
  return keccakHash(Buffer.from(pubkey))
}

function hashPair(left: Buffer, right: Buffer): Buffer {
  if (left.compare(right) <= 0) {
    return keccakHash(Buffer.concat([left, right]))
  } else {
    return keccakHash(Buffer.concat([right, left]))
  }
}

interface MerkleTree {
  root: Buffer
  leaves: Buffer[]
  layers: Buffer[][]
}

function buildMerkleTree(addresses: Address[]): MerkleTree {
  if (addresses.length === 0) {
    return { root: Buffer.alloc(32), leaves: [], layers: [] }
  }

  const leaves = addresses.map((addr) => hashLeaf(addr))
  const layers: Buffer[][] = [leaves]

  let currentLayer = leaves
  while (currentLayer.length > 1) {
    const nextLayer: Buffer[] = []
    for (let i = 0; i < currentLayer.length; i += 2) {
      if (i + 1 < currentLayer.length) {
        nextLayer.push(hashPair(currentLayer[i], currentLayer[i + 1]))
      } else {
        nextLayer.push(currentLayer[i])
      }
    }
    layers.push(nextLayer)
    currentLayer = nextLayer
  }

  return {
    root: currentLayer[0],
    leaves,
    layers,
  }
}

// Database client (Railway PostgreSQL)
const databaseUrl = process.env.DATABASE_URL

interface Args {
  auto: boolean
  periodId?: string
}

function parseArgs(): Args {
  const args = process.argv.slice(2)
  let auto = false
  let periodId: string | undefined

  for (let i = 0; i < args.length; i++) {
    const arg = args[i]
    if (arg === '--auto') {
      auto = true
    } else if (!arg.startsWith('-')) {
      periodId = arg
    }
  }

  if (!auto && !periodId) {
    throw new Error('Missing arguments. Use --auto OR <periodId>')
  }

  return { auto, periodId }
}

// Helper: Get date range for an epoch-based week period
function getWeekDates(weekPeriodId: string): { start: string; end: string } {
  // Parse epoch-based format "W{n}"
  const weekNum = parseInt(weekPeriodId.replace('W', ''))

  // Calculate start date from epoch
  const PERIOD_EPOCH_START = 1704038400 // January 1, 2024 00:00:00 UTC+8
  const PERIOD_WEEKLY_DURATION = 7 * 24 * 60 * 60

  const startUnix = PERIOD_EPOCH_START + weekNum * PERIOD_WEEKLY_DURATION
  const startDate = new Date(startUnix * 1000)
  const endDate = new Date((startUnix + PERIOD_WEEKLY_DURATION - 1) * 1000)

  const format = (d: Date) => d.toISOString().split('T')[0]
  return { start: format(startDate), end: format(endDate) }
}

// Fetch eligible candidates from Railway PostgreSQL (all players who played during the period)
async function fetchEligibleCandidates(
  periodId: string,
  _top3Players: Address[],
): Promise<Address[]> {
  if (!databaseUrl) {
    console.error('❌ DATABASE_URL not configured')
    return []
  }

  const pool = new pg.Pool({ connectionString: databaseUrl, max: 2 })

  try {
    const { start, end } = getWeekDates(periodId)
    console.log(`📅 Fetching players who played between ${start} and ${end}`)

    const { rows } = await pool.query(
      `SELECT DISTINCT player FROM game_history
       WHERE period_id >= $1 AND period_id <= $2
       ORDER BY player ASC`,
      [start, end],
    )

    const players = rows.map((r: { player: string }) => address(r.player))
    console.log(`📊 Found ${players.length} eligible candidates for lucky draw (all players included)`)

    return players
  } catch (error: any) {
    console.error('❌ Error fetching candidates:', error.message)
    return []
  } finally {
    await pool.end()
  }
}

async function main() {
  const { auto, periodId: manualPeriodId } = parseArgs()
  let periodId = manualPeriodId

  if (auto) {
    console.log('🤖 Running in AUTO mode (UTC+8)')
    if (!isMondayInUtc8()) {
      console.log('📅 Today is not Monday. Skipping weekly lucky draw.')
      return
    }
    periodId = getPreviousWeeklyPeriodId()
    console.log(`📅 Today is Monday! Processing previous week: ${periodId}`)
  }

  if (!periodId) {
    console.error('❌ No period ID determined.')
    process.exit(1)
  }

  const rpc = getRpc()
  const authority = await loadWallet()

  console.log('🚀 Finalizing Weekly Lucky Draw...')
  console.log('Wallet:', authority.address)
  console.log(`📅 Period ID: ${periodId}`)

  // Constants
  const WEEKLY_PERIOD_TYPE = 1

  try {
    // 1. Get PDAs
    const globalConfigPda = await derivePda([new TextEncoder().encode('global_config')])
    const leaderboardPda = await derivePda([
      new TextEncoder().encode('leaderboard'),
      new TextEncoder().encode(periodId),
      Uint8Array.from([WEEKLY_PERIOD_TYPE]),
    ])
    const luckyDrawStatePda = await derivePda([
      new TextEncoder().encode('lucky_draw'),
      new TextEncoder().encode(periodId),
    ])
    const participantsRootPda = await derivePda([
      new TextEncoder().encode('participants_root'),
      new TextEncoder().encode(periodId),
    ])

    // 2. Fetch Global Config to get USDC mint
    const globalConfig = await fetchGlobalConfig(rpc, globalConfigPda)
    const usdcMint = globalConfig.data.usdcMint

    // 3. Fetch leaderboard to get top 3 players
    console.log('🔍 Fetching leaderboard for top 3 players...')
    const leaderboard = await fetchPeriodLeaderboard(rpc, leaderboardPda)
    const top3Players = leaderboard.data.entries.map((e) => e.player)
    console.log(`🏆 Top 3 players:`, top3Players)

    // 4. Fetch eligible candidates from database (all players)
    console.log('📊 Fetching eligible candidates from database...')
    const candidates = await fetchEligibleCandidates(periodId, top3Players)

    if (candidates.length === 0) {
      console.log('⚠️  No eligible candidates for lucky draw. Need at least 1 player.')
      return
    }

    // 5. Build Merkle tree from candidates
    console.log(`🌳 Building Merkle tree with ${candidates.length} candidates...`)
    const merkleTree = buildMerkleTree(candidates)
    const merkleRootArray = new Uint8Array(merkleTree.root)
    console.log(`📋 Merkle root: ${merkleTree.root.toString('hex')}`)

    // 6. Check if participants root already exists
    const existingRoot = await fetchMaybeWeeklyParticipantsRoot(rpc, participantsRootPda)

    if (!existingRoot.exists) {
      console.log('📝 Setting participants Merkle root on-chain...')
      try {
        const setRootIx = await getSetWeeklyParticipantsRootInstructionAsync({
          authority,
          periodId,
          merkleRoot: merkleRootArray,
          participantsCount: candidates.length,
        })

        const { value: latestBlockhash } = await rpc.getLatestBlockhash().send()
        const setRootMessage = pipe(
          createTransactionMessage({ version: 0 }),
          (msg) => setTransactionMessageFeePayerSigner(authority, msg),
          (msg) => setTransactionMessageLifetimeUsingBlockhash(latestBlockhash, msg),
          (msg) => appendTransactionMessageInstruction(setRootIx, msg),
        )

        const signedSetRootTx = await signTransactionMessageWithSigners(setRootMessage)
        const setRootSignature = await sendAndConfirmTx(rpc, signedSetRootTx, latestBlockhash.lastValidBlockHeight)

        console.log('✅ Merkle root set! Tx:', setRootSignature)
      } catch (e: any) {
        if (e.message?.includes('already in use')) {
          console.log('⚠️  Participants root already set for this period')
        } else {
          throw e
        }
      }
    } else {
      console.log('✅ Participants root already exists on-chain')
    }

    // 7. Initialize Lucky Draw State (required before VRF request)
    const existingLuckyDrawState = await fetchMaybeLuckyDrawState(rpc, luckyDrawStatePda)

    if (!existingLuckyDrawState.exists) {
      console.log('🎰 Initializing Lucky Draw State...')
      try {
        const initIx = await getInitializeLuckyDrawStateInstructionAsync({
          authority,
          periodId,
        })

        const { value: latestBlockhash } = await rpc.getLatestBlockhash().send()
        const initMessage = pipe(
          createTransactionMessage({ version: 0 }),
          (msg) => setTransactionMessageFeePayerSigner(authority, msg),
          (msg) => setTransactionMessageLifetimeUsingBlockhash(latestBlockhash, msg),
          (msg) => appendTransactionMessageInstruction(initIx, msg),
        )

        const signedInitTx = await signTransactionMessageWithSigners(initMessage)
        const initSignature = await sendAndConfirmTx(rpc, signedInitTx, latestBlockhash.lastValidBlockHeight)

        console.log('✅ Lucky draw state initialized! Tx:', initSignature)
      } catch (e: any) {
        const errorStr = JSON.stringify(e)
        if (errorStr.includes('already in use') || e.message?.includes('already in use')) {
          console.log('⚠️  Lucky draw state already exists for this period')
        } else {
          throw e
        }
      }
    } else {
      console.log('✅ Lucky draw state already exists on-chain')
    }

    // 8. Request Lucky Draw with VRF
    console.log(`🎲 Requesting Lucky Draw with ${candidates.length} candidates...`)

    try {
      const ix = await getRequestLuckyDrawInstructionAsync({
        authority,
        periodId,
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

      console.log('✅ Lucky Draw VRF Requested! Tx:', signature)
      console.log('⏳ Waiting for VRF callback to select winner...')
    } catch (e: any) {
      const errorMessage = e.message || e.toString() || ''
      const errorLogs = e.context?.logs?.join(' ') || ''
      if (errorMessage.includes('already in use') || errorLogs.includes('already in use')) {
        console.log('⚠️  Lucky draw already requested for this period')
      } else {
        throw e
      }
    }

    // 9. Wait and check Lucky Draw State (VRF callback happens async)
    console.log('🔍 Checking Lucky Draw State...')

    await new Promise((resolve) => setTimeout(resolve, 5000))

    try {
      const luckyDrawState = await fetchMaybeLuckyDrawState(rpc, luckyDrawStatePda)

      if (!luckyDrawState.exists) {
        console.log('⚠️  Lucky draw state not found yet.')
        return
      }

      if (luckyDrawState.data.isPending) {
        console.log('⏳ VRF callback pending. Winner will be selected after VRF response.')
        console.log('   Re-run this script later to check the winner.')
      } else {
        const winningIndex = luckyDrawState.data.winningIndex
        console.log(`🎯 Winning Index: ${winningIndex}`)
        console.log(`📊 Total Candidates: ${luckyDrawState.data.candidatesCount}`)

        if (winningIndex < candidates.length) {
          const winnerPubkey = candidates[winningIndex]
          console.log(`🎉 Lucky Draw Winner: ${winnerPubkey}`)

          console.log('\n📝 Winner Info (save for claim):')
          console.log(`   Period ID: ${periodId}`)
          console.log(`   Winner: ${winnerPubkey}`)
          console.log(`   Index: ${winningIndex}`)
        } else {
          console.log('⚠️  Winning index out of bounds for candidates list.')
        }

        console.log(`💰 Prize Amount: ${luckyDrawState.data.amount.toString()}`)

        if (luckyDrawState.data.isClaimed) {
          console.log('✅ Prize already claimed.')
        } else {
          console.log('⏳ Prize waiting to be claimed by winner.')
        }
      }
    } catch (e: any) {
      console.log('⚠️  Lucky draw state not found or VRF pending:', e.message)
    }
  } catch (error) {
    console.error('❌ Error:', error)
    process.exit(1)
  }
}

main()
