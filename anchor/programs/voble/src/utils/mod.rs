//! Utility Functions Module
//!
//! Reusable helpers for the Voble program:
//! - `bytes` - String/byte array conversions
//! - `math` - Basis points calculations
//! - `merkle` - Merkle proof verification
//! - `pda` - Program Derived Address derivation
//! - `period` - Period ID calculation/validation
//! - `validation` - Input validation

pub mod math;
pub mod merkle;
pub mod pda;
pub mod period;
pub mod validation;
pub mod bytes;

// Re-export commonly used items for convenience
pub use math::{calculate_bps, validate_bps_sum_equals_100};
pub use crate::constants::BASIS_POINTS_TOTAL;
pub use period::{
    get_current_period_id, validate_period_id as validate_period_id_format, PeriodType,
};
pub use validation::{
    validate_guess, validate_daily_period_id, validate_weekly_period_id, validate_monthly_period_id,
    validate_period_id_by_type, validate_rank_in_range, validate_username, validate_winner_splits,
    validate_winner_splits_counted,
};
pub use bytes::{string_to_bytes, bytes_to_string};
