use anchor_lang::prelude::*;
use crate::constants::MAX_LEADERBOARD_SIZE;
use crate::contexts::*;
use crate::state::*;
use crate::events::*;
use crate::instructions::leaderboard::ranking::{compare_entries, compare_entries_by_average};

/// Magic Actions handler - runs on base layer after session commit
/// Updates leaderboard automatically when game is completed
pub fn update_player_stats(
    ctx: Context<UpdatePlayerStats>,
    _daily_period_id: String,
    _weekly_period_id: String,
    _monthly_period_id: String,
) -> Result<()> {
    let session_info = &ctx.accounts.committed_session.to_account_info();
    let mut data: &[u8] = &session_info.try_borrow_data()?;
    let session = crate::state::SessionAccount::try_deserialize(&mut data)?;

    if !session.completed {
        return Ok(());
    }

    let final_score = session.score;
    let player = session.player;
    let now = Clock::get()?.unix_timestamp;

    let update_daily = |leaderboard: &mut PeriodLeaderboard| {
        if leaderboard.finalized || final_score == 0 {
            return;
        }

        let new_entry = LeaderEntry {
            player,
            score: final_score,
            guesses_used: session.guesses_used,
            time_ms: session.time_ms,
            timestamp: now,
            username: ctx.accounts.user_profile.username.clone(),
            games_played: 1,
        };

        for entry in &mut leaderboard.entries {
            if entry.player == player {
                // Always increment games played
                entry.games_played = entry.games_played.saturating_add(1);
                
                if final_score > entry.score {
                    entry.score = final_score;
                    entry.guesses_used = session.guesses_used;
                    entry.time_ms = session.time_ms;
                    entry.timestamp = now;
                    entry.username = ctx.accounts.user_profile.username.clone();
                }
                return;
            }
        }

        if leaderboard.entries.len() >= MAX_LEADERBOARD_SIZE {
            // Only insert if better than worst entry
            if let Some(worst) = leaderboard.entries.last() {
                if matches!(compare_entries(&new_entry, worst), std::cmp::Ordering::Less) {
                    let last_idx = leaderboard.entries.len() - 1;
                    leaderboard.entries[last_idx] = new_entry;
                }
            }
        } else {
            leaderboard.entries.push(new_entry);
            leaderboard.total_players = leaderboard.total_players.saturating_add(1);
        }
    };

    let accumulate_score = |leaderboard: &mut PeriodLeaderboard,
                            cmp: fn(&LeaderEntry, &LeaderEntry) -> std::cmp::Ordering| {
        if leaderboard.finalized || final_score == 0 {
            return;
        }

        let mut updated_existing = false;
        for entry in &mut leaderboard.entries {
            if entry.player == player {
                entry.score = entry.score.saturating_add(final_score);
                entry.timestamp = now;
                entry.username = ctx.accounts.user_profile.username.clone();
                entry.guesses_used = session.guesses_used;
                entry.time_ms = session.time_ms;
                entry.games_played = entry.games_played.saturating_add(1);
                updated_existing = true;
                break;
            }
        }

        if !updated_existing {
            let new_entry = LeaderEntry {
                player,
                score: final_score,
                guesses_used: session.guesses_used,
                time_ms: session.time_ms,
                timestamp: now,
                username: ctx.accounts.user_profile.username.clone(),
                games_played: 1,
            };

            if leaderboard.entries.len() >= MAX_LEADERBOARD_SIZE {
                // Only insert if better than worst entry
                if let Some(worst) = leaderboard.entries.last() {
                    if matches!(cmp(&new_entry, worst), std::cmp::Ordering::Less) {
                        let last_idx = leaderboard.entries.len() - 1;
                        leaderboard.entries[last_idx] = new_entry;
                    }
                }
            } else {
                leaderboard.entries.push(new_entry);
                leaderboard.total_players = leaderboard.total_players.saturating_add(1);
            }
        }
    };

    update_daily(&mut ctx.accounts.daily_leaderboard);
    accumulate_score(&mut ctx.accounts.weekly_leaderboard, compare_entries_by_average);
    accumulate_score(&mut ctx.accounts.monthly_leaderboard, compare_entries_by_average);

    // Daily: sort by best single-game score
    ctx.accounts.daily_leaderboard.entries.sort_by(|a, b| compare_entries(a, b));
    if ctx.accounts.daily_leaderboard.entries.len() > MAX_LEADERBOARD_SIZE {
        ctx.accounts.daily_leaderboard.entries.truncate(MAX_LEADERBOARD_SIZE);
    }

    // Weekly/Monthly: sort by average score per game
    for leaderboard in [
        &mut ctx.accounts.weekly_leaderboard,
        &mut ctx.accounts.monthly_leaderboard,
    ] {
        leaderboard.entries.sort_by(|a, b| compare_entries_by_average(a, b));
        if leaderboard.entries.len() > MAX_LEADERBOARD_SIZE {
            leaderboard.entries.truncate(MAX_LEADERBOARD_SIZE);
        }
    }

    let profile = &mut ctx.accounts.user_profile;
    profile.total_games_played = profile.total_games_played.saturating_add(1);
    profile.activity_points = profile.activity_points.saturating_add(1);
    
    if session.is_solved {
        profile.games_won = profile.games_won.saturating_add(1);
    }

    profile.total_score = profile.total_score.saturating_add(final_score as u32);

    if final_score > profile.best_score {
        profile.best_score = final_score;
    }

    let period_id_str = String::from_utf8_lossy(&session.period_id)
        .trim_end_matches('\0')
        .to_string();

    profile.last_played = now;
    
    // ========== EMIT GAME COMPLETION EVENT ==========
    // Note: target_word emitted separately from submit_guess on TEE
    emit_cpi!(VobleGameCompleted {
        player: session.player,
        period_id: period_id_str,
        target_word: String::from_utf8_lossy(&session.revealed_target_word).to_string(),
        is_solved: session.is_solved,
        guesses_used: session.guesses_used,
        final_score: final_score,
        time_ms: session.time_ms,
        total_games_played: profile.total_games_played,
        games_won: profile.games_won,
    });

    msg!("Game completed: player={}, score={}, guesses={}, time_ms={}", profile.username, final_score, session.guesses_used, session.time_ms);

    Ok(())
}
