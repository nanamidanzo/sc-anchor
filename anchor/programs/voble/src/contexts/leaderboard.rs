use anchor_lang::prelude::*;
use crate::constants::*;
use crate::state::*;

/// Initialize period leaderboard
#[event_cpi]
#[derive(Accounts)]
#[instruction(period_id: String, period_type: u8)]
pub struct InitializePeriodLeaderboard<'info> {
    #[account(
        init,
        payer = authority,
        space = 8 + PeriodLeaderboard::INIT_SPACE,
        seeds = [
            SEED_LEADERBOARD,
            period_id.as_bytes(),
            &[period_type]
        ],
        bump
    )]
    pub leaderboard: Account<'info, PeriodLeaderboard>,

    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(mut)]
    pub authority: Signer<'info>,
    
    pub system_program: Program<'info, System>,
}

/// Update leaderboard with new score
#[derive(Accounts)]
#[instruction(period_id: String, period_type: u8)]
pub struct UpdateLeaderboard<'info> {
    #[account(
        mut,
        seeds = [
            SEED_LEADERBOARD,
            period_id.as_bytes(),
            &[period_type]
        ],
        bump
    )]
    pub leaderboard: Account<'info, PeriodLeaderboard>,
    
    #[account(
        seeds = [SEED_USER_PROFILE, player.key().as_ref()],
        bump,
        has_one = player
    )]
    pub user_profile: Account<'info, UserProfile>,
    
    /// CHECK: Player who achieved the score
    pub player: UncheckedAccount<'info>,
}

/// Finalize leaderboard for period
#[event_cpi]
#[derive(Accounts)]
#[instruction(period_id: String, period_type: u8)]
pub struct FinalizeLeaderboard<'info> {
    #[account(
        mut,
        seeds = [
            SEED_LEADERBOARD,
            period_id.as_bytes(),
            &[period_type]
        ],
        bump
    )]
    pub leaderboard: Account<'info, PeriodLeaderboard>,

    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        constraint = authority.key() == global_config.authority
            || authority.key() == global_config.cron_authority
            @ crate::errors::VobleError::Unauthorized
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(mut)]
    pub authority: Signer<'info>,
}
