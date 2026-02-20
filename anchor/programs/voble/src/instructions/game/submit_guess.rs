use crate::{constants::*, contexts::*, errors::VobleError, events::*, state::*, utils::{bytes_to_string, validate_guess}};
use anchor_lang::prelude::*;

use super::scoring;

/// Submit a guess for the current Voble game
pub fn submit_guess(ctx: Context<SubmitGuess>, guess: String) -> Result<()> {
    validate_guess(&guess)?;

    let session = &mut ctx.accounts.session;

    require!(!session.completed, VobleError::AlreadyClaimed);
    require!(
        session.guesses_used < MAX_GUESSES,
        VobleError::InvalidGuessCount
    );

    require!(
        ctx.accounts.target_word.word.iter().any(|&b| b != 0),
        VobleError::WordNotSet
    );

    let target_word_str = bytes_to_string(&ctx.accounts.target_word.word);

    let guess_upper = guess.to_uppercase();
    let result = scoring::evaluate_guess(&guess_upper, &target_word_str);

    let is_correct = result.iter().all(|&r| matches!(r, LetterResult::Correct));

    if is_correct {
        session.is_solved = true;
    }

    let guess_data = GuessData {
        guess: guess_upper.clone(),
        result,
    };

    let guess_index = session.guesses_used as usize;
    session.guesses[guess_index] = Some(guess_data);
    session.guesses_used += 1;

    let period_id_str = bytes_to_string(&session.period_id);
    emit_cpi!(GuessSubmitted {
        player: session.player,
        period_id: period_id_str,
        guess: guess_upper.clone(),
        guess_number: session.guesses_used,
        is_correct,
        result,
    });

    let game_ended = is_correct || session.guesses_used >= MAX_GUESSES;

    if game_ended {
        let now = Clock::get()?.unix_timestamp;
        let time_elapsed = (now.saturating_sub(session.vrf_request_timestamp).max(0) as u64 * 1000) as u32;
        session.time_ms = time_elapsed;
        
        let final_score = super::scoring::calculate_final_score(
            session.is_solved,
            session.guesses_used,
            session.time_ms
        );
        session.score = final_score;
        session.completed = true;
        
        // Reveal target word now that game is over
        session.revealed_target_word = ctx.accounts.target_word.word;

        msg!("Game completed: score={}, time={}ms", final_score, time_elapsed);
    }

    Ok(())
}
