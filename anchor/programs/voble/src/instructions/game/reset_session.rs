use crate::contexts::ResetSession;
use crate::errors::VobleError;
use crate::instructions::game::word_selection;
use crate::utils::{string_to_bytes, bytes_to_string};
use crate::utils::validation::validate_daily_period_id;
use anchor_lang::prelude::*;

/// Reset session state after session delegated on ER (useful for 2nd, 3rd, time of playing)
pub fn reset_session(ctx: Context<ResetSession>, period_id: String) -> Result<()> {
    validate_daily_period_id(&period_id)?;
    let user_profile = &ctx.accounts.user_profile;
    let now = Clock::get()?.unix_timestamp;

    let session_period_str = bytes_to_string(&ctx.accounts.session.period_id);

    // Ownership check is now enforced by the context constraint:
    // session.player == payer.key() @ VobleError::Unauthorized

    // Prevent resetting to the same period (already played this period)
    require!(
        session_period_str != period_id,
        VobleError::TicketAlreadyUsed
    );

    // SECURITY: Verify user has paid for this period via buy_ticket_and_start_game
    // This prevents free play by resetting to unpaid periods
    require!(
        user_profile.last_paid_period == period_id,
        VobleError::InvalidTicketReceipt
    );

    // Select word inside TEE and set it on target_word
    let word_bytes = word_selection::select_word_for_session(&ctx)?;
    ctx.accounts.target_word.word = word_bytes;

    let session = &mut ctx.accounts.session;
    session.period_id = string_to_bytes::<10>(&period_id);
    session.guesses = [None, None, None, None, None, None, None];
    session.is_solved = false;
    session.guesses_used = 0;
    session.time_ms = 0;
    session.score = 0;
    session.completed = false;
    session.vrf_request_timestamp = now;

    session.revealed_target_word = [0u8; 6];  // Clear revealed word for new game

    msg!("Session reset with word selected");
    
    Ok(())
}
