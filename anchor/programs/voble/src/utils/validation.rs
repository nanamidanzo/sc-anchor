//! Input validation utilities: username, period ID, guess, amount, etc.

use crate::constants::*;
use crate::errors::VobleError;
use anchor_lang::prelude::*;

// ============ USERNAME ============

/// Validate username (3-20 chars, alphanumeric + _ -, no consecutive special chars)
pub fn validate_username(username: &str) -> Result<()> {
    let len = username.len();
    require!(len >= MIN_USERNAME_LENGTH && len <= MAX_USERNAME_LENGTH, VobleError::InvalidUsername);
    require!(!username.trim().is_empty(), VobleError::InvalidUsername);

    let first_char = username.chars().next().unwrap();
    let last_char = username.chars().last().unwrap();
    require!(first_char.is_alphanumeric(), VobleError::InvalidUsername);
    require!(last_char.is_alphanumeric(), VobleError::InvalidUsername);

    let mut prev_was_special = false;
    for ch in username.chars() {
        let is_valid = ch.is_alphanumeric() || ch == '_' || ch == '-';
        require!(is_valid, VobleError::InvalidUsername);

        let is_special = ch == '_' || ch == '-';
        if is_special && prev_was_special {
            return Err(VobleError::InvalidUsername.into());
        }
        prev_was_special = is_special;
    }

    Ok(())
}


// ============ PERIOD ID ============

/// Validate daily period ID format: YYYY-MM-DD (exactly 10 chars)
pub fn validate_daily_period_id(period_id: &str) -> Result<()> {
    let bytes = period_id.as_bytes();
    require!(bytes.len() == 10, VobleError::InvalidPeriodState);
    // YYYY-MM-DD: digits at 0-3, 5-6, 8-9; dashes at 4, 7
    require!(
        bytes[0].is_ascii_digit()
            && bytes[1].is_ascii_digit()
            && bytes[2].is_ascii_digit()
            && bytes[3].is_ascii_digit()
            && bytes[4] == b'-'
            && bytes[5].is_ascii_digit()
            && bytes[6].is_ascii_digit()
            && bytes[7] == b'-'
            && bytes[8].is_ascii_digit()
            && bytes[9].is_ascii_digit(),
        VobleError::InvalidPeriodState
    );
    Ok(())
}

/// Validate weekly period ID format: W{digits} (e.g. W1, W52)
pub fn validate_weekly_period_id(period_id: &str) -> Result<()> {
    let bytes = period_id.as_bytes();
    require!(bytes.len() >= 2 && bytes.len() <= MAX_PERIOD_ID_LENGTH, VobleError::InvalidPeriodState);
    require!(bytes[0] == b'W', VobleError::InvalidPeriodState);
    for &b in &bytes[1..] {
        require!(b.is_ascii_digit(), VobleError::InvalidPeriodState);
    }
    Ok(())
}

/// Validate monthly period ID format: YYYY-MM (exactly 7 chars)
pub fn validate_monthly_period_id(period_id: &str) -> Result<()> {
    let bytes = period_id.as_bytes();
    require!(bytes.len() == 7, VobleError::InvalidPeriodState);
    // YYYY-MM: digits at 0-3, 5-6; dash at 4
    require!(
        bytes[0].is_ascii_digit()
            && bytes[1].is_ascii_digit()
            && bytes[2].is_ascii_digit()
            && bytes[3].is_ascii_digit()
            && bytes[4] == b'-'
            && bytes[5].is_ascii_digit()
            && bytes[6].is_ascii_digit(),
        VobleError::InvalidPeriodState
    );
    Ok(())
}

/// Validate period ID format by numeric period type (0=Daily, 1=Weekly, 2=Monthly)
pub fn validate_period_id_by_type(period_id: &str, period_type: u8) -> Result<()> {
    match period_type {
        0 => validate_daily_period_id(period_id),
        1 => validate_weekly_period_id(period_id),
        2 => validate_monthly_period_id(period_id),
        _ => Err(VobleError::InvalidPeriodState.into()),
    }
}

// ============ GUESS ============

/// Validate Wordle guess (exact length, alphabetic only)
pub fn validate_guess(guess: &str) -> Result<()> {
    require!(guess.len() == WORD_LENGTH, VobleError::InvalidGuessLength);
    for ch in guess.chars() {
        require!(ch.is_alphabetic(), VobleError::InvalidGuess);
    }
    Ok(())
}

/// Normalize guess to uppercase
pub fn normalize_guess(guess: &str) -> String {
    guess.to_uppercase()
}

// ============ AMOUNT ============

/// Validate amount is positive
pub fn validate_amount_positive(amount: u64) -> Result<()> {
    require!(amount > 0, VobleError::InvalidPrizeAmount);
    Ok(())
}

/// Validate amount is within range
pub fn validate_amount_range(amount: u64, min: u64, max: u64) -> Result<()> {
    require!(amount >= min && amount <= max, VobleError::InvalidPrizeAmount);
    Ok(())
}

// ============ RANK ============

/// Validate winner rank (period-specific validation done inline in create_entitlement)
/// This is a convenience function for basic rank validation
pub fn validate_rank_in_range(rank: u8, max_rank: u8) -> Result<()> {
    require!(rank >= 1 && rank <= max_rank, VobleError::InvalidWinnerSplits);
    Ok(())
}

// ============ BASIS POINTS ============

/// Validate bps doesn't exceed 100%
pub fn validate_basis_points(bps: u16) -> Result<()> {
    require!(bps <= BASIS_POINTS_TOTAL as u16, VobleError::InvalidWinnerSplits);
    Ok(())
}

/// Validate winner splits with expected count check
pub fn validate_winner_splits_counted(splits: &[u16], expected_count: usize) -> Result<()> {
    require!(splits.len() == expected_count, VobleError::InvalidWinnerCount);
    validate_winner_splits(splits)
}

/// Validate winner splits (sums to 100%, variable length)
pub fn validate_winner_splits(splits: &[u16]) -> Result<()> {
    for &split in splits.iter() {
        validate_basis_points(split)?;
    }
    let sum: u32 = splits.iter().map(|&x| x as u32).sum();
    require!(sum == BASIS_POINTS_TOTAL as u32, VobleError::InvalidWinnerSplits);
    Ok(())
}

// ============ STRING ============

/// Sanitize string (remove control chars, keep newlines/tabs)
pub fn sanitize_string(input: &str) -> String {
    input.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').collect()
}

/// Trim and sanitize string
pub fn clean_string(input: &str) -> String {
    sanitize_string(input.trim())
}


/// Validate two pubkeys match
pub fn validate_pubkey_match(expected: &Pubkey, actual: &Pubkey) -> Result<()> {
    require!(expected == actual, VobleError::Unauthorized);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_username() {
        assert!(validate_username("alice").is_ok());
        assert!(validate_username("bob_123").is_ok());
        assert!(validate_username("ab").is_err());
        assert!(validate_username("_alice").is_err());
        assert!(validate_username("alice__bob").is_err());
    }

    #[test]
    fn test_validate_daily_period_id() {
        assert!(validate_daily_period_id("2026-02-16").is_ok());
        assert!(validate_daily_period_id("2025-12-31").is_ok());
        // wrong length
        assert!(validate_daily_period_id("2026-2-16").is_err());
        // missing dash
        assert!(validate_daily_period_id("2026X02-16").is_err());
        // non-digit
        assert!(validate_daily_period_id("20AB-02-16").is_err());
        // empty
        assert!(validate_daily_period_id("").is_err());
        // garbage
        assert!(validate_daily_period_id("aaaaaaaaaa").is_err());
    }

    #[test]
    fn test_validate_weekly_period_id() {
        assert!(validate_weekly_period_id("W1").is_ok());
        assert!(validate_weekly_period_id("W52").is_ok());
        assert!(validate_weekly_period_id("W123").is_ok());
        // wrong prefix
        assert!(validate_weekly_period_id("D52").is_err());
        // no digits after W
        assert!(validate_weekly_period_id("W").is_err());
        // non-digit after W
        assert!(validate_weekly_period_id("Wabc").is_err());
        // empty
        assert!(validate_weekly_period_id("").is_err());
    }

    #[test]
    fn test_validate_monthly_period_id() {
        assert!(validate_monthly_period_id("2026-02").is_ok());
        assert!(validate_monthly_period_id("2025-12").is_ok());
        // wrong length
        assert!(validate_monthly_period_id("2026-2").is_err());
        // too long
        assert!(validate_monthly_period_id("2026-022").is_err());
        // missing dash
        assert!(validate_monthly_period_id("2026X02").is_err());
        // non-digit
        assert!(validate_monthly_period_id("20AB-02").is_err());
        // empty
        assert!(validate_monthly_period_id("").is_err());
    }

    #[test]
    fn test_validate_guess() {
        assert!(validate_guess("BEACON").is_ok());
        assert!(validate_guess("HEL").is_err());
        assert!(validate_guess("HEL10").is_err());
    }

    #[test]
    fn test_normalize_guess() {
        assert_eq!(normalize_guess("hello"), "HELLO");
    }

    #[test]
    fn test_validate_rank_in_range() {
        assert!(validate_rank_in_range(1, 10).is_ok());
        assert!(validate_rank_in_range(10, 10).is_ok());
        assert!(validate_rank_in_range(0, 10).is_err());
        assert!(validate_rank_in_range(11, 10).is_err());
    }

    #[test]
    fn test_validate_winner_splits() {
        // 3 winners
        assert!(validate_winner_splits(&[5000, 3000, 2000]).is_ok());
        // 10 winners
        assert!(validate_winner_splits(&[3500, 2000, 1200, 800, 600, 500, 400, 400, 300, 300]).is_ok());
        // Doesn't add up to 100%
        assert!(validate_winner_splits(&[5000, 3000, 1000]).is_err());
    }

    #[test]
    fn test_sanitize_string() {
        assert_eq!(sanitize_string("hello\x00world"), "helloworld");
        assert_eq!(sanitize_string("hello\nworld"), "hello\nworld");
    }
}
