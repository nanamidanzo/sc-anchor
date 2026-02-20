//! Math utilities: basis points, safe arithmetic, percentages

use crate::constants::BASIS_POINTS_TOTAL;

/// Max percentage (100% = 10,000 bps)
pub const MAX_PERCENTAGE: u16 = 10_000;

// ============ BASIS POINTS ============

/// Calculate amount from basis points (5000 bps = 50%)
pub fn calculate_bps(total: u64, basis_points: u16) -> u64 {
    (total as u128 * basis_points as u128 / BASIS_POINTS_TOTAL as u128) as u64
}

/// Convert basis points to percentage (pass-through)
pub fn bps_to_percentage(basis_points: u16) -> u16 {
    basis_points
}

/// Convert percentage to basis points (50% -> 5000 bps)
pub fn percentage_to_bps(percentage: u8) -> u16 {
    (percentage as u16) * 100
}

/// Check if bps is valid (≤ 10000)
pub fn is_valid_bps(basis_points: u16) -> bool {
    basis_points <= MAX_PERCENTAGE
}

/// Check if bps array sums to exactly 100%
pub fn validate_bps_sum_equals_100(splits: &[u16]) -> bool {
    let sum: u32 = splits.iter().map(|&x| x as u32).sum();
    sum == BASIS_POINTS_TOTAL as u32
}

/// Check if bps array sums to ≤ 100%
pub fn validate_bps_sum_max_100(splits: &[u16]) -> bool {
    let sum: u32 = splits.iter().map(|&x| x as u32).sum();
    sum <= BASIS_POINTS_TOTAL as u32
}

// ============ SAFE ARITHMETIC ============

/// Safe add (returns None on overflow)
pub fn safe_add(a: u64, b: u64) -> Option<u64> {
    a.checked_add(b)
}

/// Safe subtract (returns None on underflow)
pub fn safe_sub(a: u64, b: u64) -> Option<u64> {
    a.checked_sub(b)
}

/// Safe multiply (returns None on overflow)
pub fn safe_mul(a: u64, b: u64) -> Option<u64> {
    a.checked_mul(b)
}

/// Safe divide (returns None on zero divisor)
pub fn safe_div(a: u64, b: u64) -> Option<u64> {
    a.checked_div(b)
}

// ============ PERCENTAGES ============

/// Get percentage of part/total as basis points
pub fn calculate_percentage_bps(part: u64, total: u64) -> u16 {
    if total == 0 {
        return 0;
    }
    ((part as u128 * BASIS_POINTS_TOTAL as u128) / total as u128) as u16
}

/// Calculate remaining bps to reach 100%
pub fn remaining_bps(used_bps: &[u16]) -> u16 {
    let sum: u32 = used_bps.iter().map(|&x| x as u32).sum();
    (BASIS_POINTS_TOTAL as u32).saturating_sub(sum) as u16
}

// ============ PRIZE DISTRIBUTION ============

/// Split amount by bps array (last item gets remainder)
pub fn split_by_bps(total: u64, splits: &[u16]) -> Vec<u64> {
    let mut amounts = Vec::new();
    let mut remaining = total;

    for (i, &bps) in splits.iter().enumerate() {
        if i == splits.len() - 1 {
            amounts.push(remaining);
        } else {
            let amount = calculate_bps(total, bps);
            amounts.push(amount);
            remaining = remaining.saturating_sub(amount);
        }
    }

    amounts
}

/// Calculate undistributed remainder from bps split
pub fn calculate_remainder(total: u64, splits: &[u16]) -> u64 {
    let distributed: u64 = splits.iter().map(|&bps| calculate_bps(total, bps)).sum();
    total.saturating_sub(distributed)
}

// ============ CONVERSIONS ============

/// Convert lamports to SOL (integer division)
pub fn lamports_to_sol_u64(lamports: u64) -> u64 {
    lamports / 1_000_000_000
}

/// Convert SOL to lamports
pub fn sol_to_lamports(sol: u64) -> u64 {
    sol.saturating_mul(1_000_000_000)
}

// ============ ROUNDING ============

/// Round down to nearest multiple
pub fn round_down(value: u64, multiple: u64) -> u64 {
    if multiple == 0 {
        return value;
    }
    (value / multiple) * multiple
}

/// Round up to nearest multiple
pub fn round_up(value: u64, multiple: u64) -> u64 {
    if multiple == 0 {
        return value;
    }
    ((value + multiple - 1) / multiple) * multiple
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_bps() {
        assert_eq!(calculate_bps(1_000_000, 5000), 500_000);
        assert_eq!(calculate_bps(1_000_000, 2500), 250_000);
        assert_eq!(calculate_bps(1_000_000, 10_000), 1_000_000);
        assert_eq!(calculate_bps(1_000_000, 0), 0);
    }

    #[test]
    fn test_is_valid_bps() {
        assert!(is_valid_bps(0));
        assert!(is_valid_bps(5000));
        assert!(is_valid_bps(10_000));
        assert!(!is_valid_bps(10_001));
    }

    #[test]
    fn test_validate_bps_sum() {
        assert!(validate_bps_sum_equals_100(&[5000, 3000, 2000]));
        assert!(!validate_bps_sum_equals_100(&[5000, 3000, 1000]));
        assert!(validate_bps_sum_max_100(&[5000, 3000, 2000]));
        assert!(!validate_bps_sum_max_100(&[6000, 3000, 2000]));
    }

    #[test]
    fn test_split_by_bps() {
        let total = 1_000_000;
        let splits = [5000, 3000, 2000];
        let amounts = split_by_bps(total, &splits);
        assert_eq!(amounts[0], 500_000);
        assert_eq!(amounts[1], 300_000);
        assert_eq!(amounts.iter().sum::<u64>(), total);
    }

    #[test]
    fn test_calculate_remainder() {
        assert_eq!(calculate_remainder(1_000_000, &[5000, 5000]), 0);
        assert!(calculate_remainder(1_000_000, &[3333, 3333, 3333]) > 0);
    }

    #[test]
    fn test_calculate_percentage_bps() {
        assert_eq!(calculate_percentage_bps(500_000, 1_000_000), 5000);
        assert_eq!(calculate_percentage_bps(100, 0), 0);
    }

    #[test]
    fn test_remaining_bps() {
        assert_eq!(remaining_bps(&[5000, 3000]), 2000);
        assert_eq!(remaining_bps(&[10_000]), 0);
        assert_eq!(remaining_bps(&[]), 10_000);
    }

    #[test]
    fn test_safe_operations() {
        assert_eq!(safe_add(100, 200), Some(300));
        assert_eq!(safe_add(u64::MAX, 1), None);
        assert_eq!(safe_sub(200, 100), Some(100));
        assert_eq!(safe_sub(100, 200), None);
        assert_eq!(safe_mul(100, 200), Some(20_000));
        assert_eq!(safe_div(100, 0), None);
    }

    #[test]
    fn test_sol_conversions() {
        assert_eq!(sol_to_lamports(1), 1_000_000_000);
        assert_eq!(lamports_to_sol_u64(1_000_000_000), 1);
    }

    #[test]
    fn test_rounding() {
        assert_eq!(round_down(105, 10), 100);
        assert_eq!(round_up(99, 10), 100);
    }

    #[test]
    fn test_percentage_conversions() {
        assert_eq!(percentage_to_bps(50), 5000);
        assert_eq!(percentage_to_bps(100), 10_000);
    }
}
