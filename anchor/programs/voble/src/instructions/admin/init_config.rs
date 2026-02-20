use crate::{constants::*, contexts::*, errors::VobleError, events::*, utils::validation::validate_winner_splits_counted};
use anchor_lang::prelude::*;

/// Initialize the global configuration for the Voble game
///
/// This instruction sets up the core game parameters including:
/// - Ticket pricing
/// - Prize distribution splits (daily, weekly, monthly)
/// - Platform revenue split
/// - Winner payout percentages per period type
///
/// # Arguments
/// * `ctx` - The context containing the global config account and authority
/// * `ticket_price` - Price in lamports to play one game
/// * `prize_split_daily` - Basis points (0-10000) for daily prize pool
/// * `prize_split_weekly` - Basis points (0-10000) for weekly prize pool
/// * `prize_split_monthly` - Basis points (0-10000) for monthly prize pool
/// * `platform_revenue_split` - Basis points (0-10000) for platform revenue
/// * `winner_splits_daily` - Vec of 10 basis points for daily winners
/// * `winner_splits_weekly` - Vec of 5 basis points for weekly winners
/// * `winner_splits_monthly` - Vec of 3 basis points for monthly winners
///
pub fn initialize_global_config(
    ctx: Context<InitializeGlobalConfig>,
    ticket_price: u64,
    prize_split_daily: u16,
    prize_split_weekly: u16,
    prize_split_monthly: u16,
    platform_revenue_split: u16,
    lucky_draw_split: u16,
    winner_splits_daily: Vec<u16>,
    winner_splits_weekly: Vec<u16>,
    winner_splits_monthly: Vec<u16>,
    usdc_mint: Pubkey,
    voble_mint: Pubkey,
    cron_authority: Option<Pubkey>,
) -> Result<()> {

    // ========== VALIDATION: Ticket Price ==========
    require!(
        ticket_price >= MIN_TICKET_PRICE,
        VobleError::InvalidPrizeSplits
    );


    // ========== VALIDATION: Prize Splits (Must Add to 100%) ==========
    // All splits must add up to exactly 10000 basis points (100%)
    let total_splits = prize_split_daily as u32
        + prize_split_weekly as u32
        + prize_split_monthly as u32
        + platform_revenue_split as u32
        + lucky_draw_split as u32;

    require!(
        total_splits == BASIS_POINTS_TOTAL as u32,
        VobleError::InvalidPrizeSplits
    );


    // ========== VALIDATION: Winner Splits (Must Add to 100% each) ==========
    validate_winner_splits_counted(&winner_splits_daily, TOP_WINNERS_COUNT_DAILY)?;
    validate_winner_splits_counted(&winner_splits_weekly, TOP_WINNERS_COUNT_WEEKLY)?;
    validate_winner_splits_counted(&winner_splits_monthly, TOP_WINNERS_COUNT_MONTHLY)?;


    // ========== INITIALIZE CONFIG ==========
    let config = &mut ctx.accounts.global_config;
    config.authority = ctx.accounts.authority.key();
    config.cron_authority = cron_authority.unwrap_or(ctx.accounts.authority.key());
    config.ticket_price = ticket_price;
    config.prize_split_daily = prize_split_daily;
    config.prize_split_weekly = prize_split_weekly;
    config.prize_split_monthly = prize_split_monthly;
    config.platform_revenue_split = platform_revenue_split;
    config.lucky_draw_split = lucky_draw_split;
    config.winner_splits_daily = winner_splits_daily;
    config.winner_splits_weekly = winner_splits_weekly;
    config.winner_splits_monthly = winner_splits_monthly;
    config.paused = false;
    config.usdc_mint = usdc_mint;
    config.voble_mint = voble_mint;

    // ========== EMIT EVENT ==========
    emit_cpi!(GlobalConfigInitialized {
        authority: config.authority,
        ticket_price: config.ticket_price,
    });

    msg!("Global config initialized");

    Ok(())
}

