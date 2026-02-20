use crate::{constants::*, contexts::*, errors::VobleError, state::*, utils::validation::{validate_daily_period_id, validate_weekly_period_id, validate_monthly_period_id}};
use anchor_lang::prelude::*;

/// Create a winner entitlement for a specific period
///
/// This instruction creates a WinnerEntitlement account that grants a winner
/// the right to claim their prize. After a period is finalized, the admin must
/// create one entitlement for each of the top 3 winners.
///
/// # What This Does
/// 1. Validates period is finalized
/// 2. Validates rank (1-3)
/// 3. Validates prize amount
/// 4. Creates WinnerEntitlement account
/// 5. Sets entitlement data (player, period, rank, amount)
/// 6. Marks as not claimed
///
/// # Arguments
/// * `ctx` - Context with config, period state, and entitlement account
/// * `period_id` - Period identifier (e.g., "D123", "W45", "M12")
/// * `rank` - Winner's rank (1 = first place, 2 = second, 3 = third)
/// * `amount` - Prize amount in lamports
///
/// # Validation
/// - Period must be finalized
/// - Rank must be 1, 2, or 3
/// - Period ID must be valid length
/// - Amount must match calculated prize for that rank
///
/// # Security
/// - Only authority can create entitlements
/// - Entitlement is a PDA (derived from player + period + type)
/// - Cannot create duplicate entitlements (enforced by init constraint)
/// - Winner must be in the finalized winners list
///
/// # After Creation
/// Winner can:
/// - Call claim_prize() to receive their lamports
/// - Entitlement is marked as claimed
/// - Cannot claim twice (enforced)
///
/// # Notes
/// - Admin must create 3 entitlements (one for each winner)
/// - This does NOT transfer funds - only creates the entitlement
/// - Actual transfer happens when winner claims
/// - Winners have unlimited time to claim (no expiry)
///
/// # Example Flow
/// 1. Period finalized → prize amounts calculated
/// 2. **Admin creates entitlement for 1st place** ← You are here
/// 3. Admin creates entitlement for 2nd place
/// 4. Admin creates entitlement for 3rd place
/// 5. Winners claim their prizes
pub fn create_daily_winner_entitlement(
    ctx: Context<CreateDailyWinnerEntitlement>,
    period_id: String,
    rank: u8,
    amount: u64,
) -> Result<()> {
    create_entitlement_internal(ctx.accounts, period_id, rank, amount, "daily")
}

pub fn create_weekly_winner_entitlement(
    ctx: Context<CreateWeeklyWinnerEntitlement>,
    period_id: String,
    rank: u8,
    amount: u64,
) -> Result<()> {
    create_entitlement_internal(ctx.accounts, period_id, rank, amount, "weekly")
}

pub fn create_monthly_winner_entitlement(
    ctx: Context<CreateMonthlyWinnerEntitlement>,
    period_id: String,
    rank: u8,
    amount: u64,
) -> Result<()> {
    create_entitlement_internal(ctx.accounts, period_id, rank, amount, "monthly")
}

/// Internal function to create entitlement for any period type
///
/// This consolidates the logic for daily, weekly, and monthly entitlements
/// to avoid code duplication.
fn create_entitlement_internal<'info>(
    mut accounts: impl CreateEntitlementAccounts<'info>,
    period_id: String,
    rank: u8,
    amount: u64,
    period_type: &str,
) -> Result<()> {
    // Check if game is paused
    require!(!accounts.get_config().paused, VobleError::GamePaused);

    // Get winner pubkey first (immutable borrow)
    let winner_pubkey = accounts.get_winner_key();

    // ========== VALIDATION: Period ID ==========
    match period_type {
        "daily" => validate_daily_period_id(&period_id)?,
        "weekly" => validate_weekly_period_id(&period_id)?,
        "monthly" => validate_monthly_period_id(&period_id)?,
        _ => return Err(VobleError::InvalidPeriodType.into()),
    };

    // ========== VALIDATION: Rank ==========
    let max_rank = match period_type {
        "daily" => TOP_WINNERS_COUNT_DAILY as u8,
        "weekly" => TOP_WINNERS_COUNT_WEEKLY as u8,
        "monthly" => TOP_WINNERS_COUNT_MONTHLY as u8,
        _ => TOP_WINNERS_COUNT_DAILY as u8,
    };
    require!(
        rank >= 1 && rank <= max_rank,
        VobleError::InvalidWinnerSplits
    );

    // ========== VALIDATION: Period Finalized ==========
    let (finalized, _total_participants, period_id_matches, winner_at_rank, expected_amount) = {
        let period_state = accounts.get_period_state();
        let finalized = period_state.finalized;
        let total_participants = period_state.total_participants;
        let period_id_matches = period_state.period_id == period_id;
        // Get the winner at the specified rank position (rank is 1-indexed, array is 0-indexed)
        let winner_at_rank = period_state.winners.get((rank - 1) as usize).copied();
        let expected_amount = period_state.prize_amounts.get((rank - 1) as usize).copied();
        (finalized, total_participants, period_id_matches, winner_at_rank, expected_amount)
    };

    require!(finalized, VobleError::InvalidPeriodState);
    require!(period_id_matches, VobleError::PeriodNotFound);

    // ========== VALIDATION: Winner at Correct Rank Position ==========
    // Verify the winner pubkey matches the winner at the specified rank position
    require!(
        winner_at_rank == Some(winner_pubkey),
        VobleError::InvalidWinnerRank
    );

    // ========== VALIDATION: Amount matches on-chain calculation ==========
    require!(
        expected_amount == Some(amount),
        VobleError::InvalidPrizeAmount
    );

    // ========== CREATE ENTITLEMENT ==========
    let entitlement = accounts.get_entitlement();
    entitlement.player = winner_pubkey;
    entitlement.period_type = match period_type {
        "daily" => PeriodType::Daily,
        "weekly" => PeriodType::Weekly,
        "monthly" => PeriodType::Monthly,
        _ => return Err(VobleError::InvalidPeriodType.into()),
    };
    entitlement.period_id = period_id.clone();
    entitlement.rank = rank;
    entitlement.amount = amount;
    entitlement.claimed = false;

    msg!("Entitlement created: rank={}, amount={}", rank, amount);

    Ok(())
}

/// Trait to abstract over different entitlement creation contexts
trait CreateEntitlementAccounts<'info> {
    fn get_period_state(&self) -> &Account<'info, PeriodState>;
    fn get_entitlement(&mut self) -> &mut Account<'info, WinnerEntitlement>;
    fn get_winner_key(&self) -> Pubkey;
    fn get_config(&self) -> &Account<'info, GlobalConfig>;
}

impl<'info> CreateEntitlementAccounts<'info> for &mut CreateDailyWinnerEntitlement<'info> {
    fn get_period_state(&self) -> &Account<'info, PeriodState> {
        &self.period_state
    }
    fn get_entitlement(&mut self) -> &mut Account<'info, WinnerEntitlement> {
        &mut self.winner_entitlement
    }
    fn get_winner_key(&self) -> Pubkey {
        self.winner.key()
    }
    fn get_config(&self) -> &Account<'info, GlobalConfig> {
        &self.global_config
    }
}

impl<'info> CreateEntitlementAccounts<'info> for &mut CreateWeeklyWinnerEntitlement<'info> {
    fn get_period_state(&self) -> &Account<'info, PeriodState> {
        &self.period_state
    }
    fn get_entitlement(&mut self) -> &mut Account<'info, WinnerEntitlement> {
        &mut self.winner_entitlement
    }
    fn get_winner_key(&self) -> Pubkey {
        self.winner.key()
    }
    fn get_config(&self) -> &Account<'info, GlobalConfig> {
        &self.global_config
    }
}

impl<'info> CreateEntitlementAccounts<'info> for &mut CreateMonthlyWinnerEntitlement<'info> {
    fn get_period_state(&self) -> &Account<'info, PeriodState> {
        &self.period_state
    }
    fn get_entitlement(&mut self) -> &mut Account<'info, WinnerEntitlement> {
        &mut self.winner_entitlement
    }
    fn get_winner_key(&self) -> Pubkey {
        self.winner.key()
    }
    fn get_config(&self) -> &Account<'info, GlobalConfig> {
        &self.global_config
    }
}
