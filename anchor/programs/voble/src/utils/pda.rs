//! PDA derivation helpers for all program accounts

use crate::constants::*;
use anchor_lang::prelude::*;

// ============ GLOBAL PDAs ============

/// Derive global config PDA
pub fn derive_global_config_pda(program_id: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[SEED_GLOBAL_CONFIG], program_id)
}

/// Derive daily prize vault PDA
pub fn derive_daily_vault_pda(program_id: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[SEED_DAILY_PRIZE_VAULT], program_id)
}

/// Derive weekly prize vault PDA
pub fn derive_weekly_vault_pda(program_id: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[SEED_WEEKLY_PRIZE_VAULT], program_id)
}

/// Derive monthly prize vault PDA
pub fn derive_monthly_vault_pda(program_id: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[SEED_MONTHLY_PRIZE_VAULT], program_id)
}

/// Derive platform revenue vault PDA
pub fn derive_platform_vault_pda(program_id: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[SEED_PLATFORM_VAULT], program_id)
}

/// Derive lucky draw vault PDA
pub fn derive_lucky_draw_vault_pda(program_id: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[SEED_LUCKY_DRAW_VAULT], program_id)
}

/// Derive vault PDA by period type ("daily", "weekly", "monthly")
pub fn derive_vault_pda_for_period(period_type: &str, program_id: &Pubkey) -> Option<(Pubkey, u8)> {
    match period_type {
        "daily" => Some(derive_daily_vault_pda(program_id)),
        "weekly" => Some(derive_weekly_vault_pda(program_id)),
        "monthly" => Some(derive_monthly_vault_pda(program_id)),
        _ => None,
    }
}

// ============ USER PDAs ============

/// Derive user profile PDA
pub fn derive_user_profile_pda(user: &Pubkey, program_id: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[SEED_USER_PROFILE, user.as_ref()], program_id)
}

// ============ HELPERS ============

/// Get period seed prefix by type
pub fn get_period_seed_prefix(period_type: &str) -> Option<&'static [u8]> {
    match period_type {
        "daily" => Some(SEED_DAILY_PERIOD),
        "weekly" => Some(SEED_WEEKLY_PERIOD),
        "monthly" => Some(SEED_MONTHLY_PERIOD),
        _ => None,
    }
}

/// Get vault seed by period type
pub fn get_vault_seed(period_type: &str) -> Option<&'static [u8]> {
    match period_type {
        "daily" => Some(SEED_DAILY_PRIZE_VAULT),
        "weekly" => Some(SEED_WEEKLY_PRIZE_VAULT),
        "monthly" => Some(SEED_MONTHLY_PRIZE_VAULT),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_global_config_pda() {
        let program_id = Pubkey::new_unique();
        let (pda, _) = derive_global_config_pda(&program_id);
        assert!(pda != Pubkey::default());
    }

    #[test]
    fn test_user_profile_pda() {
        let program_id = Pubkey::new_unique();
        let user = Pubkey::new_unique();
        let (pda, _) = derive_user_profile_pda(&user, &program_id);
        assert!(pda != Pubkey::default());
    }

    #[test]
    fn test_vault_for_period() {
        let program_id = Pubkey::new_unique();
        assert!(derive_vault_pda_for_period("daily", &program_id).is_some());
        assert!(derive_vault_pda_for_period("invalid", &program_id).is_none());
    }

    #[test]
    fn test_pda_determinism() {
        let program_id = Pubkey::new_unique();
        let user = Pubkey::new_unique();
        let (pda1, bump1) = derive_user_profile_pda(&user, &program_id);
        let (pda2, bump2) = derive_user_profile_pda(&user, &program_id);
        assert_eq!(pda1, pda2);
        assert_eq!(bump1, bump2);
    }
}
