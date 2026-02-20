use anchor_lang::prelude::*;
use crate::constants::*;
use crate::state::*;
use anchor_spl::{
    token_interface::{TokenInterface, TokenAccount, Mint},
    associated_token::AssociatedToken
};
use ephemeral_vrf_sdk::anchor::vrf;

/// Finalize daily period
#[event_cpi]
#[derive(Accounts)]
#[instruction(period_id: String)]
pub struct FinalizeDaily<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        init,
        payer = authority,
        space = 8 + PeriodState::INIT_SPACE,
        seeds = [SEED_DAILY_PERIOD, period_id.as_bytes()],
        bump
    )]
    pub period_state: Account<'info, PeriodState>,

    #[account(
        mut,
        seeds = [SEED_DAILY_PRIZE_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = daily_prize_vault,
    )]
    pub daily_prize_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [SEED_PAYOUT_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = payout_vault,
    )]
    pub payout_vault: InterfaceAccount<'info, TokenAccount>,

    /// Leaderboard to get top winners
    #[account(
        mut,
        seeds = [SEED_LEADERBOARD, period_id.as_bytes(), &[0]],
        bump
    )]
    pub leaderboard: Account<'info, PeriodLeaderboard>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub usdc_mint: InterfaceAccount<'info, Mint>,
}

/// Finalize weekly period
#[event_cpi]
#[derive(Accounts)]
#[instruction(period_id: String)]
pub struct FinalizeWeekly<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        init,
        payer = authority,
        space = 8 + PeriodState::INIT_SPACE,
        seeds = [SEED_WEEKLY_PERIOD, period_id.as_bytes()],
        bump
    )]
    pub period_state: Account<'info, PeriodState>,

    #[account(
        mut,
        seeds = [SEED_WEEKLY_PRIZE_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = weekly_prize_vault,
    )]
    pub weekly_prize_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [SEED_PAYOUT_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = payout_vault,
    )]
    pub payout_vault: InterfaceAccount<'info, TokenAccount>,

    /// Leaderboard to get top winners
    #[account(
        mut,
        seeds = [SEED_LEADERBOARD, period_id.as_bytes(), &[1]],
        bump
    )]
    pub leaderboard: Account<'info, PeriodLeaderboard>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub usdc_mint: InterfaceAccount<'info, Mint>,
}

/// Finalize monthly period
#[event_cpi]
#[derive(Accounts)]
#[instruction(period_id: String)]
pub struct FinalizeMonthly<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        init,
        payer = authority,
        space = 8 + PeriodState::INIT_SPACE,
        seeds = [SEED_MONTHLY_PERIOD, period_id.as_bytes()],
        bump
    )]
    pub period_state: Account<'info, PeriodState>,

    #[account(
        mut,
        seeds = [SEED_MONTHLY_PRIZE_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = monthly_prize_vault,
    )]
    pub monthly_prize_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [SEED_PAYOUT_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = payout_vault,
    )]
    pub payout_vault: InterfaceAccount<'info, TokenAccount>,

    /// Leaderboard to get top winners
    #[account(
        mut,
        seeds = [SEED_LEADERBOARD, period_id.as_bytes(), &[2]],
        bump
    )]
    pub leaderboard: Account<'info, PeriodLeaderboard>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub usdc_mint: InterfaceAccount<'info, Mint>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct ClaimDaily<'info> {
    #[account(
        mut,
        seeds = [SEED_WINNER_ENTITLEMENT, winner.key().as_ref(), b"daily", winner_entitlement.period_id.as_ref()],
        bump
    )]
    pub winner_entitlement: Account<'info, WinnerEntitlement>,

    #[account(
        mut,
        seeds = [SEED_USER_PROFILE, winner.key().as_ref()],
        bump
    )]
    pub user_profile: Account<'info, UserProfile>,

    #[account(
        mut,
        seeds = [SEED_PAYOUT_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = payout_vault,
    )]
    pub payout_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(mut)]
    pub winner: Signer<'info>,

    #[account(
        init_if_needed,
        payer = winner,
        associated_token::mint = usdc_mint,
        associated_token::authority = winner,
        associated_token::token_program = token_program
    )]
    pub winner_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
    )]
    pub global_config: Account<'info, GlobalConfig>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub usdc_mint: InterfaceAccount<'info, Mint>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct ClaimWeekly<'info> {
    #[account(
        mut,
        seeds = [SEED_WINNER_ENTITLEMENT, winner.key().as_ref(), b"weekly", winner_entitlement.period_id.as_ref()],
        bump
    )]
    pub winner_entitlement: Account<'info, WinnerEntitlement>,

    #[account(
        mut,
        seeds = [SEED_USER_PROFILE, winner.key().as_ref()],
        bump
    )]
    pub user_profile: Account<'info, UserProfile>,

    #[account(
        mut,
        seeds = [SEED_PAYOUT_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = payout_vault,
    )]
    pub payout_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(mut)]
    pub winner: Signer<'info>,

    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = winner,
        associated_token::token_program = token_program
    )]
    pub winner_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
    )]
    pub global_config: Account<'info, GlobalConfig>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub usdc_mint: InterfaceAccount<'info, Mint>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct ClaimMonthly<'info> {
    #[account(
        mut,
        seeds = [SEED_WINNER_ENTITLEMENT, winner.key().as_ref(), b"monthly", winner_entitlement.period_id.as_ref()],
        bump
    )]
    pub winner_entitlement: Account<'info, WinnerEntitlement>,

    #[account(
        mut,
        seeds = [SEED_USER_PROFILE, winner.key().as_ref()],
        bump
    )]
    pub user_profile: Account<'info, UserProfile>,

    #[account(
        mut,
        seeds = [SEED_PAYOUT_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = payout_vault,
    )]
    pub payout_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(mut)]
    pub winner: Signer<'info>,

    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = winner,
        associated_token::token_program = token_program
    )]
    pub winner_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
    )]
    pub global_config: Account<'info, GlobalConfig>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub usdc_mint: InterfaceAccount<'info, Mint>,
}

/// Create daily winner entitlement
#[derive(Accounts)]
#[instruction(period_id: String, rank: u8)]
pub struct CreateDailyWinnerEntitlement<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        seeds = [SEED_DAILY_PERIOD, period_id.as_bytes()],
        bump,
        constraint = period_state.finalized @ crate::errors::VobleError::InvalidPeriodState
    )]
    pub period_state: Account<'info, PeriodState>,

    #[account(
        init,
        payer = authority,
        space = 8 + WinnerEntitlement::INIT_SPACE,
        seeds = [SEED_WINNER_ENTITLEMENT, winner.key().as_ref(), b"daily", period_id.as_bytes()],
        bump
    )]
    pub winner_entitlement: Account<'info, WinnerEntitlement>,

    /// CHECK: Winner's public key
    pub winner: AccountInfo<'info>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

/// Create weekly winner entitlement
#[derive(Accounts)]
#[instruction(period_id: String, rank: u8)]
pub struct CreateWeeklyWinnerEntitlement<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        seeds = [SEED_WEEKLY_PERIOD, period_id.as_bytes()],
        bump,
        constraint = period_state.finalized @ crate::errors::VobleError::InvalidPeriodState
    )]
    pub period_state: Account<'info, PeriodState>,

    #[account(
        init,
        payer = authority,
        space = 8 + WinnerEntitlement::INIT_SPACE,
        seeds = [SEED_WINNER_ENTITLEMENT, winner.key().as_ref(), b"weekly", period_id.as_bytes()],
        bump
    )]
    pub winner_entitlement: Account<'info, WinnerEntitlement>,

    /// CHECK: Winner's public key
    pub winner: AccountInfo<'info>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

/// Create monthly winner entitlement
#[derive(Accounts)]
#[instruction(period_id: String, rank: u8)]
pub struct CreateMonthlyWinnerEntitlement<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        seeds = [SEED_MONTHLY_PERIOD, period_id.as_bytes()],
        bump,
        constraint = period_state.finalized @ crate::errors::VobleError::InvalidPeriodState
    )]
    pub period_state: Account<'info, PeriodState>,

    #[account(
        init,
        payer = authority,
        space = 8 + WinnerEntitlement::INIT_SPACE,
        seeds = [SEED_WINNER_ENTITLEMENT, winner.key().as_ref(), b"monthly", period_id.as_bytes()],
        bump
    )]
    pub winner_entitlement: Account<'info, WinnerEntitlement>,

    /// CHECK: Winner's public key
    pub winner: AccountInfo<'info>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

// LuckyDrawState and WeeklyParticipantsRoot moved to state.rs (ARCH-2)

/// Set weekly participants Merkle root (called before lucky draw)
#[derive(Accounts)]
#[instruction(period_id: String)]
pub struct SetWeeklyParticipantsRoot<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        init,
        payer = authority,
        space = 8 + WeeklyParticipantsRoot::INIT_SPACE,
        seeds = [SEED_PARTICIPANTS_ROOT, period_id.as_bytes()],
        bump
    )]
    pub participants_root: Account<'info, WeeklyParticipantsRoot>,

    pub system_program: Program<'info, System>,
}

/// Initialize lucky draw state (must be called before request_lucky_draw)
#[derive(Accounts)]
#[instruction(period_id: String)]
pub struct InitializeLuckyDrawState<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        init,
        payer = authority,
        space = 8 + LuckyDrawState::INIT_SPACE,
        seeds = [b"lucky_draw", period_id.as_bytes()],
        bump
    )]
    pub lucky_draw_state: Account<'info, LuckyDrawState>,

    pub system_program: Program<'info, System>,
}

/// Request lucky draw with VRF (call initialize_lucky_draw_state first)
/// Requires participants_root to already exist - enforces commit-before-reveal ordering
#[vrf]
#[derive(Accounts)]
#[instruction(period_id: String)]
pub struct RequestLuckyDraw<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [b"lucky_draw", period_id.as_bytes()],
        bump,
        constraint = !lucky_draw_state.is_pending @ crate::errors::VobleError::InvalidPeriodState,
    )]
    pub lucky_draw_state: Account<'info, LuckyDrawState>,

    /// Participants Merkle root - MUST exist before VRF request to prevent manipulation
    /// Binding this to the VRF seed makes reordering participants pointless
    #[account(
        seeds = [SEED_PARTICIPANTS_ROOT, period_id.as_bytes()],
        bump,
        constraint = participants_root.participants_count > 0 @ crate::errors::VobleError::NoParticipants,
    )]
    pub participants_root: Account<'info, WeeklyParticipantsRoot>,

    /// CHECK: The oracle queue for VRF (using DEFAULT_QUEUE for undelegated accounts)
    #[account(mut, address = ephemeral_vrf_sdk::consts::DEFAULT_QUEUE)]
    pub oracle_queue: AccountInfo<'info>,
}

impl<'info> RequestLuckyDraw<'info> {
    pub fn request_randomness(&self, payer: &AccountInfo<'info>, ix: &anchor_lang::solana_program::instruction::Instruction) -> Result<()> {
        Ok(self.invoke_signed_vrf(payer, ix)?)
    }
}

/// Callback for VRF lucky draw
#[event_cpi]
#[derive(Accounts)]
pub struct ConsumeLuckyDrawRandomness<'info> {
    /// VRF program identity ensures callback is from VRF program
    #[account(address = ephemeral_vrf_sdk::consts::VRF_PROGRAM_IDENTITY)]
    pub vrf_program_identity: Signer<'info>,

    #[account(mut)]
    pub lucky_draw_state: Account<'info, LuckyDrawState>,
}

#[event_cpi]
#[derive(Accounts)]
#[instruction(period_id: String)]
pub struct ClaimLuckyDrawPrize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>, 

    #[account(
        mut,
        seeds = [b"lucky_draw", period_id.as_bytes()],
        bump = lucky_draw_state.bump,
        constraint = !lucky_draw_state.is_pending @ crate::errors::VobleError::InvalidPeriodState,
        constraint = !lucky_draw_state.is_claimed @ crate::errors::VobleError::AlreadyClaimed,
    )]
    pub lucky_draw_state: Account<'info, LuckyDrawState>,

    /// Merkle root for verifying winner's position in candidates list
    #[account(
        seeds = [SEED_PARTICIPANTS_ROOT, period_id.as_bytes()],
        bump,
    )]
    pub participants_root: Account<'info, WeeklyParticipantsRoot>,

    /// Weekly leaderboard for vault isolation (H-2 fix)
    #[account(
        seeds = [SEED_LEADERBOARD, period_id.as_bytes(), &[1u8]],
        bump,
    )]
    pub weekly_leaderboard: Account<'info, PeriodLeaderboard>,

    #[account(
        mut,
        seeds = [SEED_USER_PROFILE, winner.key().as_ref()],
        bump
    )]
    pub user_profile: Account<'info, UserProfile>,

    #[account(
        mut,
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
    )]
    pub global_config: Account<'info, GlobalConfig>,

    /// Lucky draw vault - source of prize funds
    #[account(
        mut,
        seeds = [SEED_LUCKY_DRAW_VAULT],
        bump,
        token::mint = usdc_mint,
        token::authority = lucky_draw_vault,
    )]
    pub lucky_draw_vault: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: Winner address - verified via Merkle proof in instruction
    #[account(mut)]
    pub winner: AccountInfo<'info>,

    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = winner,
    )]
    pub winner_ata: InterfaceAccount<'info, TokenAccount>,

    pub usdc_mint: InterfaceAccount<'info, Mint>,
    pub token_program: Interface<'info, TokenInterface>,
}
