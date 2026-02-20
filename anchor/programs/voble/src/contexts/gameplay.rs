use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken; 
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::constants::*;
use crate::errors::VobleError;
use crate::state::*;
use ephemeral_rollups_sdk::anchor::{action, commit, delegate};
use ephemeral_rollups_sdk::consts::PERMISSION_PROGRAM_ID;
use ephemeral_rollups_sdk::cpi::DELEGATION_PROGRAM_ID;


#[derive(Accounts)]
#[instruction(daily_period_id: String, weekly_period_id: String, monthly_period_id: String)]
pub struct BuyTicketAndStartGame<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(address = global_config.usdc_mint)]
    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        seeds = [SEED_USER_PROFILE, payer.key().as_ref()],
        bump,
        realloc = 8 + UserProfile::INIT_SPACE,
        realloc::payer = payer,
        realloc::zero = false,
    )]
    pub user_profile: Box<Account<'info, UserProfile>>,

    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump
    )]
    pub global_config: Box<Account<'info, GlobalConfig>>,

    // Prize vaults for payment distribution
    #[account(
        mut,
        seeds = [SEED_DAILY_PRIZE_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = daily_prize_vault,
    )]
    pub daily_prize_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [SEED_WEEKLY_PRIZE_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = weekly_prize_vault,
    )]
    pub weekly_prize_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [SEED_MONTHLY_PRIZE_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = monthly_prize_vault,
    )]
    pub monthly_prize_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [SEED_PLATFORM_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = platform_vault,
    )]
    pub platform_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [SEED_LUCKY_DRAW_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = lucky_draw_vault,
    )]
    pub lucky_draw_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [SEED_PAYOUT_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = payout_vault,
    )]
    pub payout_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        associated_token::mint = global_config.usdc_mint,
        associated_token::authority = payer,
        associated_token::token_program = token_program
    )]
    pub payer_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Per-period leaderboards for deposit tracking (M-6 vault isolation)
    #[account(
        mut,
        seeds = [SEED_LEADERBOARD, daily_period_id.as_bytes(), &[0]],
        bump,
    )]
    pub daily_leaderboard: Box<Account<'info, PeriodLeaderboard>>,

    #[account(
        mut,
        seeds = [SEED_LEADERBOARD, weekly_period_id.as_bytes(), &[1]],
        bump,
    )]
    pub weekly_leaderboard: Box<Account<'info, PeriodLeaderboard>>,

    #[account(
        mut,
        seeds = [SEED_LEADERBOARD, monthly_period_id.as_bytes(), &[2]],
        bump,
    )]
    pub monthly_leaderboard: Box<Account<'info, PeriodLeaderboard>>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,

}

// Submit Guess
#[event_cpi]
#[derive(Accounts)]
pub struct SubmitGuess<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(
        mut,
        seeds = [SEED_SESSION, session.player.as_ref()],
        bump
    )]
    pub session: Account<'info, SessionAccount>,

    /// The target word account (private, but readable by TEE for evaluation)
    #[account(
        seeds = [SEED_TARGET_WORD, session.player.as_ref()],
        bump
    )]
    pub target_word: Account<'info, TargetWordAccount>,

    /// User profile — verified for authorized session key
    #[account(
        seeds = [SEED_USER_PROFILE, session.player.as_ref()],
        bump,
        constraint = user_profile.authorized_session_key != Pubkey::default() @ VobleError::SessionKeyNotSet,
        constraint = payer.key() == user_profile.authorized_session_key @ VobleError::UnauthorizedSessionKey,
    )]
    pub user_profile: Account<'info, UserProfile>,
}

/// Handler context for Magic Actions - updates leaderboard after game completion
/// PDA seed constraints prevent arbitrary leaderboard manipulation (C-3 fix)
#[event_cpi]
#[action]
#[derive(Accounts)]
#[instruction(
    daily_period_id: String,
    weekly_period_id: String,
    monthly_period_id: String,
)]
pub struct UpdatePlayerStats<'info> {
    /// Daily leaderboard to update - PDA-verified
    #[account(mut, seeds = [SEED_LEADERBOARD, daily_period_id.as_bytes(), &[0]], bump)]
    pub daily_leaderboard: Account<'info, PeriodLeaderboard>,

    /// Weekly leaderboard to update - PDA-verified
    #[account(mut, seeds = [SEED_LEADERBOARD, weekly_period_id.as_bytes(), &[1]], bump)]
    pub weekly_leaderboard: Account<'info, PeriodLeaderboard>,

    /// Monthly leaderboard to update - PDA-verified
    #[account(mut, seeds = [SEED_LEADERBOARD, monthly_period_id.as_bytes(), &[2]], bump)]
    pub monthly_leaderboard: Account<'info, PeriodLeaderboard>,

    /// User profile to update stats
    #[account(mut)]
    pub user_profile: Account<'info, UserProfile>,

    /// CHECK: Committed session account (manually deserialized)
    pub committed_session: UncheckedAccount<'info>,

}



/// Context for initializing session (one-time setup)
#[derive(Accounts)]
pub struct InitializeSession<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    
    #[account(
        init,
        payer = payer,
        space = 8 + SessionAccount::INIT_SPACE,
        seeds = [SEED_SESSION, payer.key().as_ref()],
        bump
    )]
    pub session: Account<'info, SessionAccount>,
    
    pub system_program: Program<'info, System>,
}

/// Context for creating session permission (Private ER)
/// Only the player can read the session account after permission is created
#[derive(Accounts)]
pub struct CreateSessionPermission<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    
    /// The player who owns the session
    pub player: Signer<'info>,
    
    /// The session account to protect
    #[account(
        seeds = [SEED_SESSION, player.key().as_ref()],
        bump
    )]
    pub session: Account<'info, SessionAccount>,
    
    /// CHECK: Permission PDA - validated by permission program
    #[account(mut)]
    pub permission: UncheckedAccount<'info>,
    
    /// CHECK: Permission program - validated by address constraint
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

/// Context for delegating session and permission to TEE (SDK 0.8.0)
#[derive(Accounts)]
pub struct DelegateSessionPermission<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    
    /// The player who owns the session (authority)
    pub player: Signer<'info>,
    
    /// The session account to delegate
    #[account(
        mut,
        seeds = [SEED_SESSION, player.key().as_ref()],
        bump
    )]
    pub session: Account<'info, SessionAccount>,
    
    /// CHECK: Permission PDA
    #[account(mut)]
    pub permission: AccountInfo<'info>,

    /// CHECK: Permission program - validated by address constraint
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: AccountInfo<'info>,

    pub system_program: Program<'info, System>,

    /// CHECK: Owner program (our program)
    pub owner_program: AccountInfo<'info>,

    /// CHECK: Delegation buffer
    #[account(mut)]
    pub delegation_buffer: AccountInfo<'info>,

    /// CHECK: Delegation record
    #[account(mut)]
    pub delegation_record: AccountInfo<'info>,

    /// CHECK: Delegation metadata
    #[account(mut)]
    pub delegation_metadata: AccountInfo<'info>,

    /// CHECK: Delegation program - validated by address constraint
    #[account(address = DELEGATION_PROGRAM_ID)]
    pub delegation_program: AccountInfo<'info>,

    /// CHECK: Validator to delegate to
    pub validator: AccountInfo<'info>,
}

/// Context for initializing target word account
#[derive(Accounts)]
pub struct InitializeTargetWord<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    
    /// The player who owns the session
    pub player: Signer<'info>,
    
    /// The session account
    #[account(
        seeds = [SEED_SESSION, player.key().as_ref()],
        bump
    )]
    pub session: Account<'info, SessionAccount>,
    
    /// The target word account to create
    #[account(
        init,
        payer = payer,
        space = 8 + TargetWordAccount::INIT_SPACE,
        seeds = [SEED_TARGET_WORD, player.key().as_ref()],
        bump
    )]
    pub target_word: Account<'info, TargetWordAccount>,
    
    pub system_program: Program<'info, System>,
}

/// Context for creating permission for target word (SDK 0.8.0 - no group needed)
#[derive(Accounts)]
pub struct CreateTargetWordPermission<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    
    /// The player who owns the target word
    pub player: Signer<'info>,
    
    /// The target word account to protect
    #[account(
        seeds = [SEED_TARGET_WORD, player.key().as_ref()],
        bump
    )]
    pub target_word: Account<'info, TargetWordAccount>,
    
    /// CHECK: Permission PDA - validated by permission program
    #[account(mut)]
    pub permission: UncheckedAccount<'info>,

    /// CHECK: Permission program - validated by address constraint
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

/// Context for delegating target word and permission to TEE (SDK 0.8.0)
#[derive(Accounts)]
pub struct DelegateTargetWordPermission<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// The player who owns the target word (authority)
    pub player: Signer<'info>,

    /// The target word account to delegate
    #[account(
        mut,
        seeds = [SEED_TARGET_WORD, player.key().as_ref()],
        bump
    )]
    pub target_word: Account<'info, TargetWordAccount>,
    
    /// CHECK: Permission PDA
    #[account(mut)]
    pub permission: AccountInfo<'info>,

    /// CHECK: Permission program - validated by address constraint
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: AccountInfo<'info>,

    pub system_program: Program<'info, System>,

    /// CHECK: Owner program (our program)
    pub owner_program: AccountInfo<'info>,

    /// CHECK: Delegation buffer
    #[account(mut)]
    pub delegation_buffer: AccountInfo<'info>,

    /// CHECK: Delegation record
    #[account(mut)]
    pub delegation_record: AccountInfo<'info>,

    /// CHECK: Delegation metadata
    #[account(mut)]
    pub delegation_metadata: AccountInfo<'info>,

    /// CHECK: Delegation program - validated by address constraint
    #[account(address = DELEGATION_PROGRAM_ID)]
    pub delegation_program: AccountInfo<'info>,

    /// CHECK: Validator to delegate to
    pub validator: AccountInfo<'info>,
}

/// Context for undelegating session and permission from ER (SDK 0.8.0)
#[derive(Accounts)]
pub struct UndelegateSessionPermission<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// The player who owns the session — must sign
    pub player: Signer<'info>,

    #[account(
        mut,
        seeds = [SEED_SESSION, player.key().as_ref()],
        bump,
        constraint = session.player == player.key() @ VobleError::Unauthorized
    )]
    pub session: Account<'info, SessionAccount>,

    /// CHECK: Permission PDA
    #[account(mut)]
    pub permission: AccountInfo<'info>,

    /// CHECK: Permission program - validated by address constraint
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: AccountInfo<'info>,

    /// CHECK: Magic program for committing
    pub magic_program: AccountInfo<'info>,

    /// CHECK: Magic context for committing
    #[account(mut)]
    pub magic_context: AccountInfo<'info>,
}

/// Context for closing session permission to reclaim rent
#[derive(Accounts)]
pub struct CloseSessionPermission<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    
    /// The player who owns the session (authority)
    pub player: Signer<'info>,
    
    /// The session account
    #[account(
        seeds = [SEED_SESSION, player.key().as_ref()],
        bump
    )]
    pub session: Account<'info, SessionAccount>,
    
    /// CHECK: Permission PDA to close
    #[account(mut)]
    pub permission: AccountInfo<'info>,

    /// CHECK: Permission program - validated by address constraint
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: AccountInfo<'info>,
}

/// Context for closing target word permission to reclaim rent
#[derive(Accounts)]
pub struct CloseTargetWordPermission<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    
    /// The player who owns the target word (authority)
    pub player: Signer<'info>,
    
    /// The target word account
    #[account(
        seeds = [SEED_TARGET_WORD, player.key().as_ref()],
        bump
    )]
    pub target_word: Account<'info, TargetWordAccount>,
    
    /// CHECK: Permission PDA to close
    #[account(mut)]
    pub permission: AccountInfo<'info>,

    /// CHECK: Permission program - validated by address constraint
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: AccountInfo<'info>,
}

#[commit]
#[derive(Accounts)]
#[instruction(
    daily_period_id: String,
    weekly_period_id: String,
    monthly_period_id: String
)]
pub struct CommitAndUpdateStats<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// CHECK: The actual player who owns the session
    pub player: AccountInfo<'info>,  
    
    #[account(
        mut,
        seeds = [SEED_SESSION, player.key().as_ref()],
        bump,
        constraint = session.player == player.key() @ VobleError::Unauthorized,
    )]
    pub session: Account<'info, SessionAccount>,

    /// CHECK: Daily leaderboard - not mut here, writable set in handler
    #[account(seeds = [SEED_LEADERBOARD, daily_period_id.as_bytes(), &[0]], bump)]
    pub daily_leaderboard: UncheckedAccount<'info>,

    /// CHECK: Weekly leaderboard - not mut here, writable set in handler
    #[account(seeds = [SEED_LEADERBOARD, weekly_period_id.as_bytes(), &[1]], bump)]
    pub weekly_leaderboard: UncheckedAccount<'info>,

    /// CHECK: Monthly leaderboard - not mut here, writable set in handler
    #[account(seeds = [SEED_LEADERBOARD, monthly_period_id.as_bytes(), &[2]], bump)]
    pub monthly_leaderboard: UncheckedAccount<'info>,

    /// User profile — verified for authorized session key
    #[account(
        seeds = [SEED_USER_PROFILE, player.key().as_ref()],
        bump,
        constraint = user_profile.authorized_session_key != Pubkey::default() @ VobleError::SessionKeyNotSet,
        constraint = payer.key() == user_profile.authorized_session_key @ VobleError::UnauthorizedSessionKey,
    )]
    pub user_profile: Account<'info, UserProfile>,

    /// CHECK: Your program ID
    pub program_id: AccountInfo<'info>,
}


#[derive(Accounts)]
#[instruction(period_id: String)]
pub struct ResetSession<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(
        mut,
        seeds = [SEED_SESSION, session.player.as_ref()],
        bump,
        // No payer == player constraint needed:
        // 1. reset_session runs on TEE with authenticated access (auth token)
        // 2. Payment validated via user_profile.last_paid_period check in handler
        // 3. PDA derivation ensures correct session/target_word accounts
        // This allows temp keypair to pay for TEE transactions (seamless UX)
    )]
    pub session: Account<'info, SessionAccount>,

    /// The target word account for storing the secret word
    #[account(
        mut,
        seeds = [SEED_TARGET_WORD, session.player.as_ref()],
        bump
    )]
    pub target_word: Account<'info, TargetWordAccount>,

    #[account(
        seeds = [SEED_USER_PROFILE, session.player.as_ref()],
        bump,
        constraint = user_profile.authorized_session_key != Pubkey::default() @ VobleError::SessionKeyNotSet,
        constraint = payer.key() == user_profile.authorized_session_key @ VobleError::UnauthorizedSessionKey,
    )]
    pub user_profile: Account<'info, UserProfile>,
}

// =========================================================================
// STANDARD ER DELEGATION - For write access on TEE
// These complement the Permission Program delegation which handles privacy
// Pattern from private-payments.rs (SDK 0.8.0)
// =========================================================================

/// Context for delegating session account to TEE for write access (standard ER)
/// Uses #[instruction(player)] pattern from private-payments.rs
#[delegate]
#[derive(Accounts)]
#[instruction(player: Pubkey)]
pub struct DelegateSession<'info> {
    #[account(
        mut,
        constraint = payer.key() == player @ VobleError::Unauthorized,
    )]
    pub payer: Signer<'info>,

    /// CHECK: Optional validator for delegation
    pub validator: Option<AccountInfo<'info>>,

    /// CHECK: Session PDA to delegate for write access
    #[account(
        mut,
        del,
        seeds = [SEED_SESSION, player.as_ref()],
        bump,
    )]
    pub session: AccountInfo<'info>,
}

/// Context for delegating target word account to TEE for write access (standard ER)
/// Uses #[instruction(player)] pattern from private-payments.rs
#[delegate]
#[derive(Accounts)]
#[instruction(player: Pubkey)]
pub struct DelegateTargetWord<'info> {
    #[account(
        mut,
        constraint = payer.key() == player @ VobleError::Unauthorized,
    )]
    pub payer: Signer<'info>,

    /// CHECK: Optional validator for delegation
    pub validator: Option<AccountInfo<'info>>,

    /// CHECK: TargetWord PDA to delegate for write access
    #[account(
        mut,
        del,
        seeds = [SEED_TARGET_WORD, player.as_ref()],
        bump,
    )]
    pub target_word: AccountInfo<'info>,
}