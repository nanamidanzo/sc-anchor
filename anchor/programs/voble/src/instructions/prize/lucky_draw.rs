use crate::constants::*;
use crate::errors::VobleError;
use crate::events::{LuckyDrawWinner, PrizeClaimed};
use crate::contexts::prize::*;
use crate::utils::merkle;
use crate::utils::validation::validate_weekly_period_id;
use anchor_lang::prelude::*;
use anchor_spl::token_interface::{TransferChecked, transfer_checked};
use ephemeral_vrf_sdk::instructions::{create_request_randomness_ix, RequestRandomnessParams};
use ephemeral_vrf_sdk::types::SerializableAccountMeta;

/// Initialize lucky draw state (must be called before request_lucky_draw)
pub fn initialize_lucky_draw_state(
    ctx: Context<InitializeLuckyDrawState>,
    period_id: String,
) -> Result<()> {
    validate_weekly_period_id(&period_id)?;
    let lucky_draw_state = &mut ctx.accounts.lucky_draw_state;
    
    let mut period_id_bytes = [0u8; 20];
    let bytes = period_id.as_bytes();
    let len = bytes.len().min(20);
    period_id_bytes[..len].copy_from_slice(&bytes[..len]);
    
    lucky_draw_state.period_id = period_id_bytes;
    lucky_draw_state.winning_index = 0;
    lucky_draw_state.amount = 0;
    lucky_draw_state.is_claimed = false;
    lucky_draw_state.is_pending = false;
    lucky_draw_state.candidates_count = 0;
    lucky_draw_state.timestamp = Clock::get()?.unix_timestamp;
    lucky_draw_state.bump = ctx.bumps.lucky_draw_state;
    
    msg!("Lucky draw state initialized for period: {}", period_id);
    Ok(())
}


/// Request VRF randomness for lucky draw winner selection
/// SECURITY: participants_root MUST be set BEFORE calling this function
/// The merkle_root is included in the VRF seed - changing participant order
/// after seeing VRF result will produce a different winning_index, making manipulation pointless
pub fn request_lucky_draw(
    ctx: Context<RequestLuckyDraw>,
    period_id: String,
) -> Result<()> {
    validate_weekly_period_id(&period_id)?;
    // Get participants count from the already-committed merkle root
    let participants_root = &ctx.accounts.participants_root;
    let candidates_count = participants_root.participants_count;
    
    require!(candidates_count > 0, VobleError::NoParticipants);

    // Store candidates info in state for callback
    let lucky_draw_state = &mut ctx.accounts.lucky_draw_state;
    
    let mut period_id_bytes = [0u8; 20];
    let bytes = period_id.as_bytes();
    let len = bytes.len().min(20);
    period_id_bytes[..len].copy_from_slice(&bytes[..len]);

    lucky_draw_state.period_id = period_id_bytes;
    lucky_draw_state.candidates_count = candidates_count;
    lucky_draw_state.is_pending = true;
    lucky_draw_state.bump = ctx.bumps.lucky_draw_state;
    lucky_draw_state.timestamp = Clock::get()?.unix_timestamp;

    // SECURITY FIX: Build caller_seed that includes merkle_root
    // This cryptographically binds the participant ordering to the VRF result
    // If server tries to change participant order after seeing VRF result,
    // the merkle_root changes, which changes the seed, which changes winning_index
    let timestamp = Clock::get()?.unix_timestamp;
    
    // Hash all entropy sources together to create 32-byte seed
    let seed_data = [
        period_id_bytes.as_slice(),
        &timestamp.to_le_bytes(),
        &participants_root.merkle_root,  // KEY: binds participant order to VRF
        &candidates_count.to_le_bytes(),
    ].concat();
    
    let caller_seed: [u8; 32] = solana_program::keccak::hash(&seed_data).0;

    // Request VRF randomness
    let ix = create_request_randomness_ix(RequestRandomnessParams {
        payer: ctx.accounts.authority.key(),
        oracle_queue: ctx.accounts.oracle_queue.key(),
        callback_program_id: crate::ID,
        callback_discriminator: crate::instruction::ConsumeLuckyDrawRandomness::DISCRIMINATOR.to_vec(),
        caller_seed,
        accounts_metas: Some(vec![
            SerializableAccountMeta {
                pubkey: ctx.accounts.lucky_draw_state.key(),
                is_signer: false,
                is_writable: true,
            },
        ]),
        ..Default::default()
    });

    ctx.accounts.request_randomness(&ctx.accounts.authority.to_account_info(), &ix)?;

    Ok(())
}

/// Callback: consume VRF randomness and select winning index
/// Only takes randomness - no external parameters (VRF oracle can only provide randomness)
/// Winner is verified via Merkle proof at claim time
pub fn consume_lucky_draw_randomness(
    ctx: Context<ConsumeLuckyDrawRandomness>,
    randomness: [u8; 32],
) -> Result<()> {
    let lucky_draw_state = &mut ctx.accounts.lucky_draw_state;

    require!(lucky_draw_state.is_pending, VobleError::InvalidPeriodState);
    require!(lucky_draw_state.candidates_count > 0, VobleError::NoParticipants);

    // Use VRF randomness to select winning index
    let winning_index = ephemeral_vrf_sdk::rnd::random_u32(&randomness) % lucky_draw_state.candidates_count;

    // Store winning index (winner Pubkey is verified via Merkle proof at claim time)
    lucky_draw_state.winning_index = winning_index;
    lucky_draw_state.is_pending = false;
    lucky_draw_state.is_claimed = false;

    msg!("Lucky Draw Winner Index Selected via VRF: {}", winning_index);
    msg!("Candidates count: {}", lucky_draw_state.candidates_count);

    // Emit event for indexing
    emit_cpi!(LuckyDrawWinner {
        period_id: lucky_draw_state.period_id,
        winning_index,
        randomness,
    });

    Ok(())
}

/// Claim lucky draw prize - winner must provide Merkle proof of their position
/// SECURITY: Uses index-aware Merkle proof verification
/// The leaf is hash(winning_index || pubkey), proving BOTH identity and position
pub fn claim_lucky_draw_prize(
    ctx: Context<ClaimLuckyDrawPrize>,
    period_id: String,
    merkle_proof: Vec<[u8; 32]>,
) -> Result<()> {
    validate_weekly_period_id(&period_id)?;
    require!(!ctx.accounts.global_config.paused, VobleError::GamePaused);

    let lucky_draw_state = &mut ctx.accounts.lucky_draw_state;
    let participants_root = &ctx.accounts.participants_root;
    let winner_pubkey = ctx.accounts.winner.key();
    let winning_index = lucky_draw_state.winning_index;
    
    // SECURITY FIX: Verify winner is at the WINNING INDEX in the Merkle tree
    // The leaf includes both index and pubkey: hash(index || pubkey)
    // This prevents anyone except the person at winning_index from claiming
    let winner_leaf = merkle::hash_leaf_with_index(winning_index, &winner_pubkey);
    require!(
        merkle::verify_proof(&merkle_proof, &participants_root.merkle_root, winner_leaf),
        VobleError::InvalidMerkleProof
    );

    msg!("Winner verified at index {} in Merkle tree", winning_index);

    // Use tracked per-period deposits if available (H-2 vault isolation).
    // Falls back to vault.amount for pre-upgrade periods (lucky_draw_pool == 0).
    let lucky_draw_vault = &ctx.accounts.lucky_draw_vault;
    let prize_amount = if ctx.accounts.weekly_leaderboard.lucky_draw_pool > 0 {
        std::cmp::min(ctx.accounts.weekly_leaderboard.lucky_draw_pool, lucky_draw_vault.amount)
    } else {
        lucky_draw_vault.amount
    };

    if prize_amount == 0 {
        return Err(VobleError::InsufficientFunds.into());
    }

    // Transfer from lucky_draw_vault to winner's ATA
    let bump = ctx.bumps.lucky_draw_vault;
    let signer_seeds: &[&[&[u8]]] = &[&[SEED_LUCKY_DRAW_VAULT, &[bump]]];
    let decimals = ctx.accounts.usdc_mint.decimals;

    transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.lucky_draw_vault.to_account_info(),
                to: ctx.accounts.winner_ata.to_account_info(),
                authority: ctx.accounts.lucky_draw_vault.to_account_info(),
                mint: ctx.accounts.usdc_mint.to_account_info(),
            },
            signer_seeds,
        ),
        prize_amount,
        decimals,
    )?;

    // Mark as claimed and store amount
    lucky_draw_state.is_claimed = true;
    lucky_draw_state.amount = prize_amount;

    // Update user profile
    let user_profile = &mut ctx.accounts.user_profile;
    user_profile.total_lucky_draw_winnings = user_profile
        .total_lucky_draw_winnings
        .saturating_add(prize_amount);

    // Update global lucky draw prizes counter
    let global_config = &mut ctx.accounts.global_config;
    global_config.total_lucky_draw_prizes_claimed = global_config
        .total_lucky_draw_prizes_claimed
        .saturating_add(prize_amount);

    emit_cpi!(PrizeClaimed {
        winner: winner_pubkey,
        period_type: "lucky_draw".to_string(),
        period_id: String::from_utf8_lossy(&lucky_draw_state.period_id).trim_end_matches('\0').to_string(),
        rank: 0,  // Lucky draw doesn't have rank
        amount: prize_amount,
    });

    msg!("Lucky Draw: {} tokens to {}", prize_amount, user_profile.username);

    Ok(())
}

/// Set weekly participants Merkle root (called before lucky draw)
pub fn set_weekly_participants_root(
    ctx: Context<SetWeeklyParticipantsRoot>,
    period_id: String,
    merkle_root: [u8; 32],
    participants_count: u32,
) -> Result<()> {
    validate_weekly_period_id(&period_id)?;
    let root = &mut ctx.accounts.participants_root;
    
    let mut period_id_bytes = [0u8; 10];
    let bytes = period_id.as_bytes();
    let len = bytes.len().min(10);
    period_id_bytes[..len].copy_from_slice(&bytes[..len]);
    
    root.period_id = period_id_bytes;
    root.merkle_root = merkle_root;
    root.participants_count = participants_count;
    root.timestamp = Clock::get()?.unix_timestamp;
    root.bump = ctx.bumps.participants_root;
    
    msg!("Merkle root set for {} with {} participants", period_id, participants_count);
    Ok(())
}
