use crate::{constants::*, contexts::*, errors::VobleError, utils::validation::validate_winner_splits_counted};
use anchor_lang::prelude::*;

/// Update the global configuration settings
///
/// This instruction allows the authority to modify game settings:
/// - Ticket price
/// - Game pause state
///
/// # Arguments
/// * `ctx` - The context containing the global config account and authority
/// * `ticket_price` - Optional new ticket price in lamports
/// * `paused` - Optional new pause state (true = game paused, false = active)
///
/// # Validation
/// - Only the authority can call this instruction
/// - If ticket_price is provided, it must be >= MIN_TICKET_PRICE
///
/// # Notes
/// This is a flexible update function that allows updating individual fields
/// without requiring all fields to be passed.
pub fn set_config(
    ctx: Context<SetConfig>,
    ticket_price: Option<u64>,
    paused: Option<bool>,
    prize_split_daily: Option<u16>,
    prize_split_weekly: Option<u16>,
    prize_split_monthly: Option<u16>,
    platform_revenue_split: Option<u16>,
    lucky_draw_split: Option<u16>,
    winner_splits_daily: Option<Vec<u16>>,
    winner_splits_weekly: Option<Vec<u16>>,
    winner_splits_monthly: Option<Vec<u16>>,
    cron_authority: Option<Pubkey>,
) -> Result<()> {
    let config = &mut ctx.accounts.global_config;
    let mut updated_fields = Vec::new();

    // Update ticket price if provided
    if let Some(price) = ticket_price {
        require!(price >= MIN_TICKET_PRICE, VobleError::InvalidPrizeSplits);

        config.ticket_price = price;

        updated_fields.push("ticket_price");
    }

    // Update pause state if provided
    if let Some(pause_state) = paused {
        config.paused = pause_state;

        updated_fields.push("paused");
    }

    // Update prize splits
    let mut splits_updated = false;

    if let Some(daily) = prize_split_daily {
        config.prize_split_daily = daily;
        updated_fields.push("prize_split_daily");
        splits_updated = true;
    }
    if let Some(weekly) = prize_split_weekly {
        config.prize_split_weekly = weekly;
        updated_fields.push("prize_split_weekly");
        splits_updated = true;
    }
    if let Some(monthly) = prize_split_monthly {
        config.prize_split_monthly = monthly;
        updated_fields.push("prize_split_monthly");
        splits_updated = true;
    }
    if let Some(platform) = platform_revenue_split {
        config.platform_revenue_split = platform;
        updated_fields.push("platform_revenue_split");
        splits_updated = true;
    }
    if let Some(lucky) = lucky_draw_split {
        config.lucky_draw_split = lucky;
        updated_fields.push("lucky_draw_split");
        splits_updated = true;
    }

    // Validate total split if any split was updated
    if splits_updated {
        let total_split = config.prize_split_daily
            .checked_add(config.prize_split_weekly).ok_or(VobleError::InvalidPrizeSplits)?
            .checked_add(config.prize_split_monthly).ok_or(VobleError::InvalidPrizeSplits)?
            .checked_add(config.platform_revenue_split).ok_or(VobleError::InvalidPrizeSplits)?
            .checked_add(config.lucky_draw_split).ok_or(VobleError::InvalidPrizeSplits)?;

        require!(total_split == 10000, VobleError::InvalidPrizeSplits);
    }

    // Update daily winner splits if provided
    if let Some(splits) = winner_splits_daily {
        validate_winner_splits_counted(&splits, TOP_WINNERS_COUNT_DAILY)?;
        config.winner_splits_daily = splits;
        updated_fields.push("winner_splits_daily");
    }

    // Update weekly winner splits if provided
    if let Some(splits) = winner_splits_weekly {
        validate_winner_splits_counted(&splits, TOP_WINNERS_COUNT_WEEKLY)?;
        config.winner_splits_weekly = splits;
        updated_fields.push("winner_splits_weekly");
    }

    // Update monthly winner splits if provided
    if let Some(splits) = winner_splits_monthly {
        validate_winner_splits_counted(&splits, TOP_WINNERS_COUNT_MONTHLY)?;
        config.winner_splits_monthly = splits;
        updated_fields.push("winner_splits_monthly");
    }

    // Update cron authority if provided
    if let Some(new_cron_authority) = cron_authority {
        config.cron_authority = new_cron_authority;
        updated_fields.push("cron_authority");
    }

    // Log summary
    if !updated_fields.is_empty() {
        msg!("Config updated: {:?}", updated_fields);
    }

    Ok(())
}
