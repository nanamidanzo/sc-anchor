use crate::constants::*;
use crate::state::LetterResult;

/// Calculate final score for a completed game (base + time bonus)
/// Returns 0 if not solved
pub fn calculate_final_score(is_solved: bool, guesses_used: u8, time_ms: u32) -> u16 {
    if !is_solved {
        return 0;
    }

    (calculate_base_score(guesses_used) + calculate_time_bonus(time_ms as u64)) as u16
}

/// Base score from guesses used (1=1000, 2=950, 3=850, 4=700, 5=550, 6=400, 7=200)
fn calculate_base_score(guesses_used: u8) -> u32 {
    match guesses_used {
        1 => SCORE_GUESS_1,
        2 => SCORE_GUESS_2,
        3 => SCORE_GUESS_3,
        4 => SCORE_GUESS_4,
        5 => SCORE_GUESS_5,
        6 => SCORE_GUESS_6,
        7 => SCORE_GUESS_7,
        _ => 0,
    }
}

/// Time bonus (<3min=100, <5min=50, <7min=20)
fn calculate_time_bonus(time_ms: u64) -> u32 {
    if time_ms < TIME_BONUS_TIER_1 {
        BONUS_TIER_1
    } else if time_ms < TIME_BONUS_TIER_2 {
        BONUS_TIER_2
    } else if time_ms < TIME_BONUS_TIER_3 {
        BONUS_TIER_3
    } else {
        0
    }
}

/// Evaluate guess vs target word using Wordle logic
/// Returns: Correct (green), Present (yellow), Absent (gray)
pub fn evaluate_guess(guess: &str, target: &str) -> [LetterResult; WORD_LENGTH] {
    let mut result = [LetterResult::Absent; WORD_LENGTH];
    let mut target_chars = ['\0'; WORD_LENGTH];
    for (i, c) in target.chars().enumerate().take(WORD_LENGTH) {
        target_chars[i] = c;
    }
    let mut guess_chars = ['\0'; WORD_LENGTH];
    for (i, c) in guess.chars().enumerate().take(WORD_LENGTH) {
        guess_chars[i] = c.to_ascii_uppercase();
    }

    // First pass: exact matches (green)
    for i in 0..WORD_LENGTH {
        if guess_chars[i] == target_chars[i] {
            result[i] = LetterResult::Correct;
            target_chars[i] = '\0';
        }
    }

    // Second pass: wrong position matches (yellow)
    for i in 0..WORD_LENGTH {
        if matches!(result[i], LetterResult::Absent) {
            if let Some(pos) = target_chars
                .iter()
                .position(|&c| c == guess_chars[i] && c != '\0')
            {
                result[i] = LetterResult::Present;
                target_chars[pos] = '\0';
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_final_score() {
        assert_eq!(calculate_final_score(true, 1, 100_000), 1100);
        assert_eq!(calculate_final_score(true, 3, 240_000), 900);
        assert_eq!(calculate_final_score(false, 7, 60_000), 0);
    }

    #[test]
    fn test_evaluate_guess_all_correct() {
        // Using 6-letter words to match WORD_LENGTH
        let result = evaluate_guess("BEACON", "BEACON");
        assert!(result.iter().all(|&r| matches!(r, LetterResult::Correct)));
    }

    #[test]
    fn test_evaluate_guess_mixed() {
        // Target: BEACON, Guess: CANDLE
        let result = evaluate_guess("CANDLE", "BEACON");
        assert!(matches!(result[0], LetterResult::Present)); // C in BEACON
        assert!(matches!(result[1], LetterResult::Present)); // A in BEACON
        assert!(matches!(result[2], LetterResult::Present)); // N in BEACON
    }
}
