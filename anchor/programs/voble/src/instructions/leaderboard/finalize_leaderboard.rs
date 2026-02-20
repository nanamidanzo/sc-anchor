use crate::{
    constants::*,
    contexts::*,
    errors::VobleError,
    events::*,
    utils::validation::validate_period_id_by_type,
};
use anchor_lang::prelude::*;

/// Finalize the period leaderboard and officially determine winners
///
/// This instruction locks the leaderboard at the end of a period and
/// officially determines the top 3 winners who will receive prizes.
/// After finalization, no more scores can be added to this leaderboard.
///
/// # Arguments
/// * `ctx` - The context containing the leaderboard account and authority
/// * `period_id` - The period ID being finalized (for logging/validation)
/// * `_period_type` - Period type (prefixed with _ as not used in logic)
///
/// # Validation
/// - Only authority can finalize leaderboards
/// - Leaderboard must not already be finalized
/// - Leaderboard must have at least 1 entry (at least one player played)
/// - Period ID must match leaderboard's period_id
///
/// # What Happens
/// 1. Marks leaderboard as finalized (locked)
/// 2. Sets finalization timestamp
/// 3. Determines top 3 winners from sorted entries
/// 4. Emits WinnerDetermined event for each winner (top 3)
/// 5. Emits LeaderboardFinalized event
///
/// # Winner Determination
/// Winners are determined by:
/// - Primary: Highest score
/// - Leaderboard entries are already sorted by score (descending)
/// - Top 3 entries become 1st, 2nd, 3rd place winners
///
/// # After Finalization
/// - Leaderboard is locked (no more updates)
/// - Admin can create winner entitlements
/// - Admin can finalize the period (distribute prizes)
/// - Winners can claim their prizes
///
/// # When to Call
/// This should be called at the END of each period:
/// - Daily: After 7 minutes (testing) / 24 hours (production)
/// - Weekly: After 12 minutes (testing) / 7 days (production)
/// - Monthly: After 15 minutes (testing) / 30 days (production)
///
/// # Notes
/// - Usually called by admin or automated cron job
/// - Must be called BEFORE prize finalization
/// - Cannot be undone - leaderboard is permanently locked
/// - If fewer than 3 players, only available positions get prizes
///
/// # Example Flow
/// 1. Initialize leaderboard (period starts)
/// 2. Players complete games (leaderboard updates)
/// 3. **Finalize leaderboard (this instruction)** ← You are here
/// 4. Admin creates winner entitlements
/// 5. Winners claim prizes
pub fn finalize_leaderboard(
    ctx: Context<FinalizeLeaderboard>,
    period_id: String,
    period_type: u8,
) -> Result<()> {
    let leaderboard = &mut ctx.accounts.leaderboard;
    let now = Clock::get()?.unix_timestamp;

    // ========== VALIDATION ==========
    validate_period_id_by_type(&period_id, period_type)?;
    require!(!leaderboard.finalized, VobleError::AlreadyClaimed);
    require!(
        leaderboard.entries.len() > 0,
        VobleError::InvalidWinnerCount
    );
    require!(
        leaderboard.period_id == period_id,
        VobleError::InvalidPeriodState
    );

    // ========== FINALIZE LEADERBOARD ==========
    leaderboard.finalized = true;
    leaderboard.finalized_at = Some(now);

    // ========== DETERMINE WINNERS ==========
    // Get period-specific winner count and minimum games threshold
    let max_winners = match leaderboard.period_type {
        crate::state::PeriodType::Daily => TOP_WINNERS_COUNT_DAILY,
        crate::state::PeriodType::Weekly => TOP_WINNERS_COUNT_WEEKLY,
        crate::state::PeriodType::Monthly => TOP_WINNERS_COUNT_MONTHLY,
    };
    let min_games = match leaderboard.period_type {
        crate::state::PeriodType::Daily => 0_u16,
        crate::state::PeriodType::Weekly => MIN_GAMES_WEEKLY,
        crate::state::PeriodType::Monthly => MIN_GAMES_MONTHLY,
    };

    // Filter to eligible entries (meeting minimum games threshold)
    let eligible_count = leaderboard.entries.iter()
        .filter(|e| e.games_played >= min_games)
        .count();
    let winners_count = eligible_count.min(max_winners);

    // Emit winner events for eligible top N (skip ineligible entries)
    let mut rank = 0u8;
    for entry in leaderboard.entries.iter() {
        if entry.games_played < min_games { continue; }
        rank += 1;
        if rank as usize > winners_count { break; }

        emit_cpi!(WinnerDetermined {
            period_id: leaderboard.period_id.clone(),
            player: entry.player,
            rank,
            score: entry.score,
            username: entry.username.clone(),
        });

        msg!("  Rank {}: {} - {} pts", rank, entry.username, entry.score);
    }

    // ========== EMIT FINALIZATION EVENT ==========
    emit_cpi!(LeaderboardFinalized {
        period_id: leaderboard.period_id.clone(),
        period_type: leaderboard.period_type.clone(),
        total_players: leaderboard.total_players,
        winners_count: winners_count as u8,
        finalized_at: now,
    });

    msg!("Leaderboard finalized: {} ({:?}), {} entries", period_id, leaderboard.period_type, winners_count);

    Ok(())
}
