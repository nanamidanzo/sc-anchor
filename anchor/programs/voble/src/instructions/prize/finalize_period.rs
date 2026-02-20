use crate::{constants::*, contexts::*, errors::VobleError, events::*, state::PeriodType, utils::validation::{validate_daily_period_id, validate_weekly_period_id, validate_monthly_period_id}};
use anchor_lang::prelude::*;
use anchor_spl::token_interface::{TokenAccount, TokenInterface, TransferChecked, transfer_checked};

use super::distribution;

/// Finalize a period and calculate prize distribution
///
/// This instruction finalizes a period (daily, weekly, or monthly) and
/// calculates the prize amounts for the top 3 winners based on the vault
/// balance and configured winner split percentages.
///
/// # What This Does
/// 1. Validates period is not already finalized
/// 2. Validates leaderboard is finalized (winners determined)
/// 3. Reads top 3 winners from finalized leaderboard
/// 4. Calculates prize amounts from vault balance
/// 5. Creates PeriodState to track finalization
/// 6. Emits PeriodFinalized event
///
/// # Arguments
/// * `ctx` - Context with config, period state, vault, and leaderboard
/// * `period_id` - Period identifier (e.g., "D123", "W45", "M12")
///
/// # Validation
/// - Game must not be paused
/// - Period ID must be valid length
/// - Vault must have sufficient balance
/// - Leaderboard must be finalized
/// - Period must not already be finalized
///
/// # Prize Calculation
/// Prizes are calculated from the vault balance using winner_splits config:
/// - 1st place: winner_splits[0] % of vault + remainder
/// - 2nd place: winner_splits[1] % of vault
/// - 3rd place: winner_splits[2] % of vault
///
/// The remainder from integer division is added to 1st place to ensure
/// ALL lamports are distributed (no lamports left behind).
///
/// # After Finalization
/// Admin must:
/// 1. Create winner entitlements for each winner
/// 2. Winners can then claim their prizes
///
/// # Notes
/// - This does NOT transfer funds - only calculates amounts
/// - Actual transfers happen when winners claim prizes
/// - If fewer than 3 players, only available positions get prizes
/// - Period is permanently finalized (cannot be undone)
///
/// # Example Flow
/// 1. Period ends → leaderboard::finalize_leaderboard()
/// 2. **Admin calls this instruction** ← You are here
/// 3. Admin creates entitlements (3 transactions)
/// 4. Winners claim prizes
pub fn finalize_daily(ctx: Context<FinalizeDaily>, period_id: String) -> Result<()> {
    finalize_period_internal(
        ctx.accounts,
        period_id,
        "daily",
        ctx.bumps.daily_prize_vault,
    )
}

pub fn finalize_weekly(ctx: Context<FinalizeWeekly>, period_id: String) -> Result<()> {
    finalize_period_internal(
        ctx.accounts,
        period_id,
        "weekly",
        ctx.bumps.weekly_prize_vault,
    )
}

pub fn finalize_monthly(ctx: Context<FinalizeMonthly>, period_id: String) -> Result<()> {
    finalize_period_internal(
        ctx.accounts,
        period_id,
        "monthly",
        ctx.bumps.monthly_prize_vault,
    )
}

/// Internal function to finalize any period type
///
/// This consolidates the logic for daily, weekly, and monthly periods to avoid
/// code duplication. The only differences are the vault account and period type.
fn finalize_period_internal<'info>(
    mut accounts: impl FinalizePeriodAccounts<'info>,
    period_id: String,
    period_type: &str,
    vault_bump: u8,
) -> Result<()> {

    // ========== VALIDATION ==========
    match period_type {
        "daily" => validate_daily_period_id(&period_id)?,
        "weekly" => validate_weekly_period_id(&period_id)?,
        "monthly" => validate_monthly_period_id(&period_id)?,
        _ => return Err(VobleError::InvalidPeriodType.into()),
    };

    // Scope all immutable borrows together to extract needed data
    let (
        winner_splits_vec,
        vault_balance,
        total_players,
        winners_data,
    ) = {
        let config = accounts.get_config();
        let vault = accounts.get_vault();
        let leaderboard = accounts.get_leaderboard();

        require!(!config.paused, VobleError::GamePaused);
        require!(leaderboard.finalized, VobleError::PeriodAlreadyFinalized);

        // Use tracked per-period deposits if available (M-6 fix).
        // Falls back to vault.amount for pre-upgrade leaderboards (prize_pool == 0).
        let vault_balance = if leaderboard.prize_pool > 0 {
            std::cmp::min(leaderboard.prize_pool, vault.amount)
        } else {
            vault.amount
        };
        require!(vault_balance > 0, VobleError::InsufficientVaultBalance);

        // Get period-specific winner count and splits
        let (max_winners, winner_splits) = match period_type {
            "daily" => (TOP_WINNERS_COUNT_DAILY, config.winner_splits_daily.clone()),
            "weekly" => (TOP_WINNERS_COUNT_WEEKLY, config.winner_splits_weekly.clone()),
            "monthly" => (TOP_WINNERS_COUNT_MONTHLY, config.winner_splits_monthly.clone()),
            _ => (TOP_WINNERS_COUNT_DAILY, config.winner_splits_daily.clone()),
        };

        // Extract winner data from leaderboard
        let winners_count = leaderboard.entries.len().min(max_winners);
        let mut winners_data = Vec::new();
        for entry in leaderboard.entries.iter().take(winners_count) {
            winners_data.push((entry.player, entry.username.clone(), entry.score));
        }

        (
            winner_splits,
            vault_balance,
            leaderboard.total_players,
            winners_data,
        )
    };

    // ========== REDISTRIBUTE SPLITS IF FEWER WINNERS ==========
    let actual_splits = distribution::redistribute_splits(&winner_splits_vec, winners_data.len());

    // ========== CALCULATE PRIZE SPLITS ==========
    let splits = distribution::calculate_prize_splits(vault_balance, &actual_splits);

    // Validate splits add up exactly to vault balance
    distribution::validate_prize_splits(vault_balance, &splits)?;

    // ========== DETERMINE WINNERS ==========
    let mut winners = Vec::new();
    let winners_count = winners_data.len();

    for (_, (player, _username, _score)) in winners_data.iter().enumerate() {
        winners.push(*player);
    }

    // ========== INITIALIZE PERIOD STATE ==========
    // Now we can safely get mutable borrow of period_state
    let period_state = accounts.get_period_state();
    period_state.period_type = match period_type {
        "daily" => PeriodType::Daily,
        "weekly" => PeriodType::Weekly,
        "monthly" => PeriodType::Monthly,
        _ => return Err(VobleError::InvalidPeriodType.into()),
    };
    period_state.period_id = period_id.clone();
    period_state.finalized = true;
    period_state.total_participants = total_players;
    period_state.vault_balance_at_finalization = vault_balance;
    period_state.winners = winners.clone();
    period_state.prize_amounts = splits.amounts.clone();

    // Emit event
    emit!(PeriodFinalized {
        period_type: period_type.to_string(),
        period_id,
        vault_balance,
        winner_amounts: splits.amounts.clone(),
    });

    msg!("Period {} finalized: {} winners", period_type, winners_count);

    // Transfer total prize amount to payout vault
    let total_prize: u64 = splits.amounts.iter().sum();
    if total_prize > 0 {
        let vault = accounts.get_vault();
        let payout_vault = accounts.get_payout_vault();
        let token_program = accounts.get_token_program();
        let mint = accounts.get_mint();
        
        let bump = vault_bump;
        let seeds = match period_type {
            "daily" => SEED_DAILY_PRIZE_VAULT,
            "weekly" => SEED_WEEKLY_PRIZE_VAULT,
            "monthly" => SEED_MONTHLY_PRIZE_VAULT,
            _ => return Err(VobleError::InvalidPeriodType.into()),
        };
        
        let signer_seeds: &[&[&[u8]]] = &[&[seeds, &[bump]]];

        transfer_checked(
            CpiContext::new_with_signer(
                token_program.to_account_info(),
                TransferChecked {
                    from: vault.to_account_info(),
                    mint: mint.to_account_info(),
                    to: payout_vault.to_account_info(),
                    authority: vault.to_account_info(),
                },
                signer_seeds,
            ),
            total_prize,
            mint.decimals,
        )?;
    }

    Ok(())
}

/// Trait to abstract over different period finalization contexts
trait FinalizePeriodAccounts<'info> {
    fn get_config(&self) -> &Account<'info, crate::state::GlobalConfig>;
    fn get_period_state(&mut self) -> &mut Account<'info, crate::state::PeriodState>;
    fn get_vault(&self) -> &InterfaceAccount<'info, TokenAccount>;
    fn get_payout_vault(&self) -> &InterfaceAccount<'info, TokenAccount>;
    fn get_leaderboard(&self) -> &Account<'info, crate::state::PeriodLeaderboard>;
    fn get_token_program(&self) -> &Interface<'info, TokenInterface>;
    fn get_mint(&self) -> &InterfaceAccount<'info, anchor_spl::token_interface::Mint>;
}

impl<'info> FinalizePeriodAccounts<'info> for &mut FinalizeDaily<'info> {
    fn get_config(&self) -> &Account<'info, crate::state::GlobalConfig> {
        &self.global_config
    }
    fn get_period_state(&mut self) -> &mut Account<'info, crate::state::PeriodState> {
        &mut self.period_state
    }
    fn get_vault(&self) -> &InterfaceAccount<'info, TokenAccount> {
        &self.daily_prize_vault
    }
    fn get_payout_vault(&self) -> &InterfaceAccount<'info, TokenAccount> {
        &self.payout_vault
    }
    fn get_leaderboard(&self) -> &Account<'info, crate::state::PeriodLeaderboard> {
        &self.leaderboard
    }

    fn get_token_program(&self) -> &Interface<'info, TokenInterface> {
        &self.token_program
    }
    fn get_mint(&self) -> &InterfaceAccount<'info, anchor_spl::token_interface::Mint> {
        &self.usdc_mint
    }
}

impl<'info> FinalizePeriodAccounts<'info> for &mut FinalizeWeekly<'info> {
    fn get_config(&self) -> &Account<'info, crate::state::GlobalConfig> {
        &self.global_config
    }
    fn get_period_state(&mut self) -> &mut Account<'info, crate::state::PeriodState> {
        &mut self.period_state
    }
    fn get_vault(&self) -> &InterfaceAccount<'info, TokenAccount> {
        &self.weekly_prize_vault
    }
    fn get_payout_vault(&self) -> &InterfaceAccount<'info, TokenAccount> {
        &self.payout_vault
    }
    fn get_leaderboard(&self) -> &Account<'info, crate::state::PeriodLeaderboard> {
        &self.leaderboard
    }

    fn get_token_program(&self) -> &Interface<'info, TokenInterface> {
        &self.token_program
    }
    fn get_mint(&self) -> &InterfaceAccount<'info, anchor_spl::token_interface::Mint> {
        &self.usdc_mint
    }
}

impl<'info> FinalizePeriodAccounts<'info> for &mut FinalizeMonthly<'info> {
    fn get_config(&self) -> &Account<'info, crate::state::GlobalConfig> {
        &self.global_config
    }
    fn get_period_state(&mut self) -> &mut Account<'info, crate::state::PeriodState> {
        &mut self.period_state
    }
    fn get_vault(&self) -> &InterfaceAccount<'info, TokenAccount> {
        &self.monthly_prize_vault
    }
    fn get_payout_vault(&self) -> &InterfaceAccount<'info, TokenAccount> {
        &self.payout_vault
    }
    fn get_leaderboard(&self) -> &Account<'info, crate::state::PeriodLeaderboard> {
        &self.leaderboard
    }

    fn get_token_program(&self) -> &Interface<'info, TokenInterface> {
        &self.token_program
    }
    fn get_mint(&self) -> &InterfaceAccount<'info, anchor_spl::token_interface::Mint> {
        &self.usdc_mint
    }
}
