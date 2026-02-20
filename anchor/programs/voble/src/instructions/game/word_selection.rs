use crate::constants::*;
use crate::contexts::ResetSession;
use anchor_lang::prelude::*;

/// Select a random word for a new game session.
/// Word selection runs inside the TEE (Private Ephemeral Rollup),
/// so the computation and result are shielded from external observers.
pub fn select_word_for_session(ctx: &Context<ResetSession>) -> Result<[u8; 6]> {
    let clock = Clock::get()?;
    let session_key_bytes = ctx.accounts.session.key().to_bytes();
    let player_bytes = ctx.accounts.session.player.to_bytes();
    let total_games = ctx.accounts.user_profile.total_games_played;

    let seed = clock.slot
        .wrapping_add(clock.unix_timestamp as u64)
        .wrapping_add(u64::from_le_bytes(session_key_bytes[0..8].try_into().unwrap()))
        .wrapping_add(u64::from_le_bytes(player_bytes[0..8].try_into().unwrap()))
        .wrapping_add(total_games as u64);

    let word_index = (seed as usize) % VOBLE_WORDS.len();
    let selected_word = VOBLE_WORDS[word_index];

    let mut word_bytes = [0u8; 6];
    let src = selected_word.as_bytes();
    word_bytes[..src.len().min(6)].copy_from_slice(&src[..src.len().min(6)]);

    msg!("Secret word selected");

    Ok(word_bytes)
}

/// Get a word from the word list by index
pub fn get_word_by_index(word_index: u32) -> Result<&'static str> {
    VOBLE_WORDS
        .get(word_index as usize)
        .copied()
        .ok_or_else(|| error!(crate::errors::VobleError::InvalidPeriodState))
}
