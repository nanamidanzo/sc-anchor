use crate::{contexts::*, events::*};
use crate::utils::validation::validate_username;
use anchor_lang::prelude::*;

/// Initialize a user profile for the Voble game
pub fn initialize_user_profile(
    ctx: Context<InitializeUserProfile>,
    username: String,
) -> Result<()> {
    // ========== VALIDATION ==========
    // Use validation utility for comprehensive username checks
    validate_username(&username)?;

    let profile = &mut ctx.accounts.user_profile;
    let now = Clock::get()?.unix_timestamp;

    // ========== INITIALIZE PROFILE DATA ==========
    profile.player = ctx.accounts.payer.key();
    profile.username = username.clone();

    // Initialize game stats
    profile.total_games_played = 0;
    profile.games_won = 0;
    profile.total_prize_winnings = 0;
    profile.total_lucky_draw_winnings = 0;
    profile.total_score = 0;
    profile.best_score = 0;

    // Initialize period tracking
    profile.last_paid_period = String::new();

    // Set timestamps
    profile.created_at = now;
    profile.last_played = now;

    // Initialize activity points
    profile.activity_points = 0;

    // Session key not set until buy_ticket_and_start_game
    profile.authorized_session_key = Pubkey::default();

    // ========== EMIT EVENT ==========
    emit_cpi!(UserProfileCreated {
        player: profile.player,
        username: profile.username.clone(),
        created_at: now,
    });

    msg!("Profile created");

    Ok(())
}
