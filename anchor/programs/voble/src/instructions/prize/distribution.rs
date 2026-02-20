use crate::constants::*;
use crate::errors::VobleError;
use anchor_lang::prelude::*;

/// Payment accounts for ticket distribution
pub struct PaymentAccounts<'a, 'info> {
    pub player: &'a AccountInfo<'info>,
    pub vault_daily: &'a AccountInfo<'info>,
    pub vault_weekly: &'a AccountInfo<'info>,
    pub vault_monthly: &'a AccountInfo<'info>,
    pub vault_platform: &'a AccountInfo<'info>,
    pub system_program: &'a AccountInfo<'info>,
}

/// Prize split amounts for variable number of winners
pub struct PrizeSplits {
    pub amounts: Vec<u64>,
}

/// Calculate prize splits for winners based on vault balance
///
/// This function calculates how much each winner should receive
/// based on the current vault balance and the configured winner split percentages.
///
/// # Arguments
/// * `vault_balance` - Total lamports in the prize vault
/// * `winner_splits` - Slice of percentages in basis points for each winner
///
/// # Returns
/// `PrizeSplits` struct with exact amounts for each winner
///
/// # Important: Remainder Handling
/// Due to integer division, there may be a small remainder after calculating
/// all splits. This remainder is added to the first place prize to ensure
/// ALL lamports are distributed (no lamports left behind).
///
/// # Example
/// ```
/// let vault_balance = 1_000_000; // 1 SOL
/// let winner_splits = vec![3500, 2000, 1200, 800, 600, 500, 400, 400, 300, 300];
/// let splits = calculate_prize_splits(vault_balance, &winner_splits);
/// // First place: 350,000 + remainder
/// // Second place: 200,000
/// // etc.
/// ```
pub fn calculate_prize_splits(vault_balance: u64, winner_splits: &[u16]) -> PrizeSplits {
    // Calculate base amounts using basis points
    let mut amounts: Vec<u64> = winner_splits
        .iter()
        .map(|&split| (vault_balance * split as u64) / BASIS_POINTS_TOTAL as u64)
        .collect();

    // Calculate remainder and add to first place (prevents lamport loss)
    let total_distributed: u64 = amounts.iter().sum();
    let remainder = vault_balance.saturating_sub(total_distributed);
    
    if !amounts.is_empty() {
        amounts[0] += remainder;
    }

    PrizeSplits { amounts }
}

/// Validate that prize splits add up exactly to vault balance
///
/// This is a critical validation to ensure no lamports are lost or created
/// during prize distribution.
///
/// # Arguments
/// * `vault_balance` - Total vault balance
/// * `splits` - Calculated prize splits
///
/// # Returns
/// `Ok(())` if validation passes, `Err` otherwise
pub fn validate_prize_splits(vault_balance: u64, splits: &PrizeSplits) -> Result<()> {
    let total: u64 = splits.amounts.iter().sum();

    require!(total == vault_balance, VobleError::InvalidPrizeAmount);

    Ok(())
}

/// Calculate ticket payment distribution
///
/// Splits the ticket price across all prize pools and platform revenue
/// according to the configured percentages.
///
/// # Arguments
/// * `ticket_price` - Total ticket price in lamports
/// * `daily_split` - Daily pool percentage in basis points
/// * `weekly_split` - Weekly pool percentage in basis points
/// * `monthly_split` - Monthly pool percentage in basis points
/// * `platform_split` - Platform revenue percentage in basis points
///
/// # Returns
/// Tuple of (daily_amount, weekly_amount, monthly_amount, platform_amount)
pub fn calculate_ticket_distribution(
    ticket_price: u64,
    daily_split: u16,
    weekly_split: u16,
    monthly_split: u16,
    platform_split: u16,
) -> (u64, u64, u64, u64) {
    let daily = (ticket_price * daily_split as u64) / BASIS_POINTS_TOTAL as u64;
    let weekly = (ticket_price * weekly_split as u64) / BASIS_POINTS_TOTAL as u64;
    let monthly = (ticket_price * monthly_split as u64) / BASIS_POINTS_TOTAL as u64;
    let platform = (ticket_price * platform_split as u64) / BASIS_POINTS_TOTAL as u64;

    (daily, weekly, monthly, platform)
}

/// Validate ticket distribution adds up to ticket price
///
/// # Arguments
/// * `ticket_price` - Total ticket price
/// * `amounts` - Tuple of (daily, weekly, monthly, platform) amounts
///
/// # Returns
/// `Ok(())` if validation passes, `Err` otherwise
pub fn validate_ticket_distribution(
    ticket_price: u64,
    amounts: (u64, u64, u64, u64),
) -> Result<()> {
    let (daily, weekly, monthly, platform) = amounts;
    let total = daily + weekly + monthly + platform;

    require!(total == ticket_price, VobleError::InvalidPrizeSplits);

    Ok(())
}

/// Get the appropriate vault seed based on period type
///
/// # Arguments
/// * `period_type` - The period type ("daily", "weekly", or "monthly")
///
/// # Returns
/// The corresponding vault seed bytes
pub fn get_vault_seed_for_period(period_type: &str) -> &'static [u8] {
    match period_type {
        "daily" => SEED_DAILY_PRIZE_VAULT,
        "weekly" => SEED_WEEKLY_PRIZE_VAULT,
        "monthly" => SEED_MONTHLY_PRIZE_VAULT,
        _ => SEED_DAILY_PRIZE_VAULT, // Default fallback
    }
}

/// Get the appropriate period seed based on period type
///
/// # Arguments
/// * `period_type` - The period type ("daily", "weekly", or "monthly")
///
/// # Returns
/// The corresponding period seed bytes
pub fn get_period_seed_for_type(period_type: &str) -> &'static [u8] {
    match period_type {
        "daily" => SEED_DAILY_PERIOD,
        "weekly" => SEED_WEEKLY_PERIOD,
        "monthly" => SEED_MONTHLY_PERIOD,
        _ => SEED_DAILY_PERIOD, // Default fallback
    }
}

/// Calculate the minimum vault balance needed to pay out prizes
///
/// # Arguments
/// * `vault_account` - The vault account info
/// * `prize_amount` - Amount to pay out
///
/// # Returns
/// `Ok(())` if vault has sufficient balance, `Err` otherwise
pub fn validate_vault_balance(vault_account: &AccountInfo, prize_amount: u64) -> Result<()> {
    let vault_balance = vault_account.lamports();
    let rent = Rent::get()?;
    let min_balance = rent.minimum_balance(vault_account.data_len());

    // Ensure vault has enough for prize + rent
    require!(
        vault_balance >= prize_amount + min_balance,
        VobleError::InsufficientVaultBalance
    );

    Ok(())
}

/// Redistribute winner splits when fewer winners than configured slots.
///
/// Takes the first `actual_winners` splits and scales them proportionally
/// so they sum to BASIS_POINTS_TOTAL (10,000 bps = 100%).
///
/// Example: splits = [3500, 2000, 1200, 800, 600, ...], actual_winners = 2
///   → sum of first 2 = 5500
///   → redistributed = [3500/5500 * 10000, 2000/5500 * 10000] = [6363, 3637]
pub fn redistribute_splits(winner_splits: &[u16], actual_winners: usize) -> Vec<u16> {
    if actual_winners == 0 || actual_winners >= winner_splits.len() {
        return winner_splits.to_vec();
    }

    let active_splits = &winner_splits[..actual_winners];
    let active_sum: u64 = active_splits.iter().map(|&s| s as u64).sum();

    if active_sum == 0 {
        return active_splits.to_vec();
    }

    let mut redistributed: Vec<u16> = active_splits
        .iter()
        .map(|&s| ((s as u64 * BASIS_POINTS_TOTAL as u64) / active_sum) as u16)
        .collect();

    // Fix rounding remainder — add to 1st place
    let redistributed_sum: u16 = redistributed.iter().sum();
    let remainder = (BASIS_POINTS_TOTAL as u16).saturating_sub(redistributed_sum);
    if !redistributed.is_empty() {
        redistributed[0] += remainder;
    }

    redistributed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_prize_splits_3_winners() {
        let vault_balance = 1_000_000;
        let winner_splits = [5000u16, 3000, 2000]; // 50%, 30%, 20%

        let splits = calculate_prize_splits(vault_balance, &winner_splits);

        // Check individual amounts
        assert!(splits.amounts[0] >= 500_000); // At least 50%
        assert_eq!(splits.amounts[1], 300_000); // Exactly 30%
        assert_eq!(splits.amounts[2], 200_000); // Exactly 20%

        // Check total adds up exactly
        let total: u64 = splits.amounts.iter().sum();
        assert_eq!(total, vault_balance);
    }

    #[test]
    fn test_calculate_prize_splits_10_winners() {
        let vault_balance = 1_000_000;
        // Daily splits: 35/20/12/8/6/5/4/4/3/3
        let winner_splits = [3500u16, 2000, 1200, 800, 600, 500, 400, 400, 300, 300];

        let splits = calculate_prize_splits(vault_balance, &winner_splits);

        // Check we have 10 amounts
        assert_eq!(splits.amounts.len(), 10);

        // Check total adds up exactly
        let total: u64 = splits.amounts.iter().sum();
        assert_eq!(total, vault_balance);
    }

    #[test]
    fn test_calculate_prize_splits_with_remainder() {
        let vault_balance = 999_999; // Odd number that creates remainder
        let winner_splits = [5000u16, 3000, 2000];

        let splits = calculate_prize_splits(vault_balance, &winner_splits);

        // Total should still equal vault balance exactly
        let total: u64 = splits.amounts.iter().sum();
        assert_eq!(total, vault_balance);
    }

    #[test]
    fn test_validate_prize_splits() {
        let vault_balance = 1_000_000;
        let splits = PrizeSplits {
            amounts: vec![500_000, 300_000, 200_000],
        };

        assert!(validate_prize_splits(vault_balance, &splits).is_ok());
    }

    #[test]
    fn test_calculate_ticket_distribution() {
        let ticket_price = 1_000_000;
        let (daily, weekly, monthly, platform) =
            calculate_ticket_distribution(ticket_price, 4000, 3000, 2000, 1000);

        assert_eq!(daily, 400_000); // 40%
        assert_eq!(weekly, 300_000); // 30%
        assert_eq!(monthly, 200_000); // 20%
        assert_eq!(platform, 100_000); // 10%
    }

    #[test]
    fn test_validate_ticket_distribution() {
        let ticket_price = 1_000_000;
        let amounts = (400_000, 300_000, 200_000, 100_000);

        assert!(validate_ticket_distribution(ticket_price, amounts).is_ok());
    }

    #[test]
    fn test_get_vault_seed_for_period() {
        assert_eq!(get_vault_seed_for_period("daily"), SEED_DAILY_PRIZE_VAULT);
        assert_eq!(get_vault_seed_for_period("weekly"), SEED_WEEKLY_PRIZE_VAULT);
        assert_eq!(
            get_vault_seed_for_period("monthly"),
            SEED_MONTHLY_PRIZE_VAULT
        );
        assert_eq!(get_vault_seed_for_period("invalid"), SEED_DAILY_PRIZE_VAULT);
        // Default
    }

    #[test]
    fn test_redistribute_splits_5_of_10_winners() {
        let splits = [3500u16, 2000, 1200, 800, 600, 500, 400, 400, 300, 300];
        let result = redistribute_splits(&splits, 5);

        assert_eq!(result.len(), 5);
        let total: u16 = result.iter().sum();
        assert_eq!(total, 10_000);
        // 1st place should get the largest share
        assert!(result[0] > result[1]);
    }

    #[test]
    fn test_redistribute_splits_2_of_10_winners() {
        let splits = [3500u16, 2000, 1200, 800, 600, 500, 400, 400, 300, 300];
        let result = redistribute_splits(&splits, 2);

        assert_eq!(result.len(), 2);
        let total: u16 = result.iter().sum();
        assert_eq!(total, 10_000);
        // 3500/5500 * 10000 = 6363, 2000/5500 * 10000 = 3636, remainder to 1st
        assert_eq!(result[0], 6364);
        assert_eq!(result[1], 3636);
    }

    #[test]
    fn test_redistribute_splits_1_winner() {
        let splits = [3500u16, 2000, 1200, 800, 600, 500, 400, 400, 300, 300];
        let result = redistribute_splits(&splits, 1);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0], 10_000);
    }

    #[test]
    fn test_redistribute_splits_0_winners_returns_original() {
        let splits = [3500u16, 2000, 1200, 800, 600, 500, 400, 400, 300, 300];
        let result = redistribute_splits(&splits, 0);

        assert_eq!(result.len(), 10);
        assert_eq!(result, splits.to_vec());
    }

    #[test]
    fn test_redistribute_splits_all_winners_returns_original() {
        let splits = [3500u16, 2000, 1200, 800, 600, 500, 400, 400, 300, 300];
        let result = redistribute_splits(&splits, 10);

        assert_eq!(result.len(), 10);
        assert_eq!(result, splits.to_vec());
    }

    #[test]
    fn test_redistribute_splits_rounding_remainder_to_first() {
        // 3 of 10: sum of first 3 = 6700
        // 3500/6700*10000 = 5223, 2000/6700*10000 = 2985, 1200/6700*10000 = 1791
        // sum = 9999, remainder = 1 → 1st gets +1
        let splits = [3500u16, 2000, 1200, 800, 600, 500, 400, 400, 300, 300];
        let result = redistribute_splits(&splits, 3);

        assert_eq!(result.len(), 3);
        let total: u16 = result.iter().sum();
        assert_eq!(total, 10_000);
        // Verify 1st place got the rounding remainder
        let first_without_remainder = ((3500u64 * 10000) / 6700) as u16; // 5223
        assert!(result[0] >= first_without_remainder);
    }
}

