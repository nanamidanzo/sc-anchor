//! Period utilities: calculate and validate game periods (daily, weekly, monthly)

use crate::constants::*;

// Re-export PeriodType from state.rs
pub use crate::state::PeriodType;

/// Get current period ID (e.g., "D123", "W45", "M12")
pub fn get_current_period_id(period_type: PeriodType, current_timestamp: i64) -> String {
    let period_number = calculate_period_number(period_type, current_timestamp);
    format!("{}{}", period_type.prefix(), period_number)
}

/// Calculate period number from timestamp
pub fn calculate_period_number(period_type: PeriodType, timestamp: i64) -> i64 {
    let elapsed_seconds = timestamp.saturating_sub(PERIOD_EPOCH_START);

    match period_type {
        PeriodType::Daily => elapsed_seconds / PERIOD_DAILY_DURATION,
        PeriodType::Weekly => elapsed_seconds / PERIOD_WEEKLY_DURATION,
        PeriodType::Monthly => elapsed_seconds / PERIOD_MONTHLY_DURATION,
    }
}

/// Validate period ID format (e.g., "D123", "W45", "M12")
pub fn validate_period_id(period_id: &str) -> bool {
    if period_id.is_empty() || period_id.len() < 2 {
        return false;
    }

    let prefix = period_id.chars().next().unwrap();
    let number_part = &period_id[1..];

    let valid_prefix = matches!(prefix, 'D' | 'W' | 'M');
    let valid_number = number_part.parse::<u64>().is_ok();

    valid_prefix && valid_number
}

/// Parse period ID into (PeriodType, number)
pub fn parse_period_id(period_id: &str) -> Option<(PeriodType, u64)> {
    if !validate_period_id(period_id) {
        return None;
    }

    let prefix = period_id.chars().next().unwrap();
    let number = period_id[1..].parse::<u64>().ok()?;

    let period_type = match prefix {
        'D' => PeriodType::Daily,
        'W' => PeriodType::Weekly,
        'M' => PeriodType::Monthly,
        _ => return None,
    };

    Some((period_type, number))
}

/// Check if a period has ended
pub fn has_period_ended(period_id: &str, current_timestamp: i64) -> bool {
    if let Some((period_type, period_number)) = parse_period_id(period_id) {
        let current_period_number = calculate_period_number(period_type, current_timestamp);
        current_period_number > period_number as i64
    } else {
        false
    }
}

/// Get start timestamp for a period
pub fn get_period_start_timestamp(period_id: &str) -> Option<i64> {
    let (period_type, period_number) = parse_period_id(period_id)?;

    let seconds_offset = match period_type {
        PeriodType::Daily => period_number as i64 * PERIOD_DAILY_DURATION,
        PeriodType::Weekly => period_number as i64 * PERIOD_WEEKLY_DURATION,
        PeriodType::Monthly => period_number as i64 * PERIOD_MONTHLY_DURATION,
    };

    Some(PERIOD_EPOCH_START + seconds_offset)
}

/// Get end timestamp for a period
pub fn get_period_end_timestamp(period_id: &str) -> Option<i64> {
    let (period_type, _period_number) = parse_period_id(period_id)?;

    let duration = match period_type {
        PeriodType::Daily => PERIOD_DAILY_DURATION,
        PeriodType::Weekly => PERIOD_WEEKLY_DURATION,
        PeriodType::Monthly => PERIOD_MONTHLY_DURATION,
    };

    let start = get_period_start_timestamp(period_id)?;
    Some(start + duration)
}

/// Get previous period ID
pub fn get_previous_period_id(period_id: &str) -> Option<String> {
    let (period_type, period_number) = parse_period_id(period_id)?;

    if period_number == 0 {
        return None;
    }

    Some(format!("{}{}", period_type.prefix(), period_number - 1))
}

/// Get next period ID
pub fn get_next_period_id(period_id: &str) -> Option<String> {
    let (period_type, period_number) = parse_period_id(period_id)?;
    Some(format!("{}{}", period_type.prefix(), period_number + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_period_id() {
        assert!(validate_period_id("D123"));
        assert!(validate_period_id("W45"));
        assert!(validate_period_id("M12"));
        assert!(!validate_period_id(""));
        assert!(!validate_period_id("D"));
        assert!(!validate_period_id("X123"));
    }

    #[test]
    fn test_parse_period_id() {
        let (period_type, number) = parse_period_id("D123").unwrap();
        assert_eq!(period_type, PeriodType::Daily);
        assert_eq!(number, 123);
        assert!(parse_period_id("X999").is_none());
    }

    #[test]
    fn test_get_previous_next_period() {
        assert_eq!(get_previous_period_id("D123"), Some("D122".to_string()));
        assert_eq!(get_previous_period_id("D0"), None);
        assert_eq!(get_next_period_id("D123"), Some("D124".to_string()));
    }

    #[test]
    fn test_calculate_period_number() {
        assert_eq!(calculate_period_number(PeriodType::Daily, PERIOD_EPOCH_START), 0);
        assert_eq!(
            calculate_period_number(PeriodType::Daily, PERIOD_EPOCH_START + PERIOD_DAILY_DURATION),
            1
        );
    }
}
