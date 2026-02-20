use anchor_lang::prelude::*;
use crate::state::{LetterResult, PeriodType};

// ============ CORE EVENTS ============

#[event]
pub struct GlobalConfigInitialized {
    pub authority: Pubkey,
    pub ticket_price: u64,
}

#[event]
pub struct VaultsInitialized {
    pub daily_vault: Pubkey,
    pub weekly_vault: Pubkey,
    pub monthly_vault: Pubkey,
    pub platform_vault: Pubkey,
    pub lucky_draw_vault: Pubkey,
    pub payout_vault: Pubkey,
    pub authority: Pubkey,
}

// ============ TICKET & PAYMENT EVENTS ============

#[event]
pub struct TicketPurchased {
    pub player: Pubkey,
    pub amount: u64,
    pub daily_amount: u64,
    pub weekly_amount: u64,
    pub monthly_amount: u64,
    pub platform_amount: u64,
    pub lucky_draw_amount: u64,
}

#[event]
pub struct ActivityPointsTraded {
    pub player: Pubkey,
    pub points_traded: u32,
    pub tokens_received: u64,
    pub new_points_balance: u32,
}

#[event]
pub struct PlatformRevenueWithdrawn {
    pub authority: Pubkey,
    pub destination: Pubkey,
    pub amount: u64,
    pub remaining_balance: u64,
}

// ============ PROFILE EVENTS ============

#[event]
pub struct UserProfileCreated {
    pub player: Pubkey,
    pub username: String,
    pub created_at: i64,
}

// ============ GAME SESSION EVENTS ============

#[event]
pub struct GameSessionStarted {
    pub player: Pubkey,
    pub period_id: String,
    pub timestamp: i64,
}

#[event]
pub struct VobleGameStarted {
    pub player: Pubkey,
    pub period_id: String,
    pub timestamp: i64,
}

#[event]
pub struct GuessSubmitted {
    pub player: Pubkey,
    pub period_id: String,
    pub guess: String,
    pub guess_number: u8,
    pub is_correct: bool,
    pub result: [LetterResult; 6],
}



#[event]
pub struct VobleGameCompleted {
    pub player: Pubkey,
    pub period_id: String,
    pub target_word: String,
    pub is_solved: bool,
    pub guesses_used: u8,
    pub final_score: u16,
    pub time_ms: u32,
    pub total_games_played: u16,
    pub games_won: u16,
}

// ============ LEADERBOARD EVENTS ============

#[event]
pub struct LeaderboardInitialized {
    pub period_id: String,
    pub period_type: PeriodType,
    pub created_at: i64,
}

#[event]
pub struct LeaderboardUpdated {
    pub period_id: String,
    pub player: Pubkey,
    pub score: u16,
    pub rank: u8,
    pub total_players: u32,
}

#[event]
pub struct LeaderboardFinalized {
    pub period_id: String,
    pub period_type: PeriodType,
    pub total_players: u32,
    pub winners_count: u8,
    pub finalized_at: i64,
}

// ============ PRIZE EVENTS ============

#[event]
pub struct PeriodFinalized {
    pub period_type: String,
    pub period_id: String,
    pub vault_balance: u64,
    pub winner_amounts: Vec<u64>,
}

#[event]
pub struct PeriodFinalizedWithWinners {
    pub period_type: String,
    pub period_id: String,
    pub vault_balance: u64,
    pub winners: Vec<Pubkey>,
    pub winner_amounts: Vec<u64>,
    pub total_participants: u32,
}

#[event]
pub struct WinnerDetermined {
    pub period_id: String,
    pub player: Pubkey,
    pub rank: u8,
    pub score: u16,
    pub username: String,
}

#[event]
pub struct PrizeClaimed {
    pub winner: Pubkey,
    pub period_type: String,
    pub period_id: String,
    pub rank: u8,
    pub amount: u64,
}

#[event]
pub struct LuckyDrawWinner {
    pub period_id: [u8; 20],
    pub winning_index: u32,
    pub randomness: [u8; 32],
}

#[event]
pub struct ReferralPayoutSent {
    pub referrer: Pubkey,
    pub amount: u64,
    pub remaining_balance: u64,
}

