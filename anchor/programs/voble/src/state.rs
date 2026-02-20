//! On-chain account structures for the Voble game

use anchor_lang::prelude::*;



/// Global configuration for the Voble game
#[account]
#[derive(InitSpace)]
pub struct GlobalConfig {
    pub authority: Pubkey,
    pub cron_authority: Pubkey,
    pub ticket_price: u64,
    pub prize_split_daily: u16,
    pub prize_split_weekly: u16,
    pub prize_split_monthly: u16,
    pub platform_revenue_split: u16,
    pub lucky_draw_split: u16,
    #[max_len(10)]
    pub winner_splits_daily: Vec<u16>,    // 10 winners: 35/20/12/8/6/5/4/4/3/3
    #[max_len(5)]
    pub winner_splits_weekly: Vec<u16>,   // 5 winners: 40/25/15/12/8
    #[max_len(3)]
    pub winner_splits_monthly: Vec<u16>,  // 3 winners: 50/30/20
    pub paused: bool,
    pub usdc_mint: Pubkey,
    pub voble_mint: Pubkey,
    pub total_leaderboard_prizes_claimed: u64,
    pub total_lucky_draw_prizes_claimed: u64,
}



/// User profile storing player stats and history
#[account]
#[derive(InitSpace)]
pub struct UserProfile {
    pub player: Pubkey,
    #[max_len(10)]
    pub username: String,
    pub total_games_played: u16,
    pub games_won: u16,
    pub total_prize_winnings: u64,    
    pub total_lucky_draw_winnings: u64,
    pub total_score: u32,             // u32 supports 4.3B total score (1100 max/game × 65k games = 71.5M max realistic)
    pub best_score: u16,              

    #[max_len(20)]
    pub last_paid_period: String,
    pub created_at: i64,
    pub last_played: i64,
    pub activity_points: u32,
    pub authorized_session_key: Pubkey,
}

/// Active game session state (public - readable by player)
#[account]
#[derive(InitSpace)]
pub struct SessionAccount {
    pub player: Pubkey,
    pub guesses: [Option<GuessData>; 7],
    pub is_solved: bool,
    pub guesses_used: u8,
    pub time_ms: u32,                 
    pub score: u16,                   
    pub completed: bool,
    pub period_id: [u8; 10],        
    pub vrf_request_timestamp: i64,

    pub revealed_target_word: [u8; 6],  // Revealed when game completes (empty during gameplay)
}

/// Target word account (private - stored on TEE with empty permission)
/// Separated from SessionAccount to allow session to be readable while word is hidden
#[account]
#[derive(InitSpace)]
pub struct TargetWordAccount {
    pub word: [u8; 6],
    pub bump: u8,
}

/// Guess data with letter results
#[derive(AnchorSerialize, AnchorDeserialize, Clone, InitSpace)]
pub struct GuessData {
    #[max_len(6)]
    pub guess: String,
    pub result: [LetterResult; 6],
}

/// Result for each letter in a guess
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, InitSpace, PartialEq, Eq)]
pub enum LetterResult {
    Correct,
    Present,
    Absent,
}

/// Winner entitlement for prize claiming
#[account]
#[derive(InitSpace)]
pub struct WinnerEntitlement {
    pub player: Pubkey,
    pub period_type: PeriodType,
    #[max_len(20)]
    pub period_id: String,
    pub rank: u8,
    pub amount: u64,
    pub claimed: bool,
}

/// Period state tracking finalization and winners
#[account]
#[derive(InitSpace)]
pub struct PeriodState {
    pub period_type: PeriodType,
    #[max_len(20)]
    pub period_id: String,
    pub finalized: bool,
    pub total_participants: u32,
    pub vault_balance_at_finalization: u64,
    #[max_len(10)]
    pub winners: Vec<Pubkey>,
    #[max_len(10)]
    pub prize_amounts: Vec<u64>,
}



/// Period type enum
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PeriodType {
    Daily = 0,
    Weekly = 1,
    Monthly = 2,
}


impl anchor_lang::Space for PeriodType {
    const INIT_SPACE: usize = 1; // u8 repr
}

impl PeriodType {
    pub fn to_string(&self) -> String {
        match self {
            PeriodType::Daily => "daily".to_string(),
            PeriodType::Weekly => "weekly".to_string(),
            PeriodType::Monthly => "monthly".to_string(),
        }
    }

    pub fn prefix(&self) -> char {
        match self {
            PeriodType::Daily => 'D',
            PeriodType::Weekly => 'W',
            PeriodType::Monthly => 'M',
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "daily" => Some(PeriodType::Daily),
            "weekly" => Some(PeriodType::Weekly),
            "monthly" => Some(PeriodType::Monthly),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            PeriodType::Daily => "daily",
            PeriodType::Weekly => "weekly",
            PeriodType::Monthly => "monthly",
        }
    }
}

/// Single leaderboard entry
#[derive(AnchorSerialize, AnchorDeserialize, Clone, InitSpace)]
pub struct LeaderEntry {
    pub player: Pubkey,
    pub score: u16,                   // Max score ~1100 fits in u16
    pub guesses_used: u8,
    pub time_ms: u32,                
    pub timestamp: i64,
    #[max_len(32)]
    pub username: String,
    pub games_played: u16,            
}

/// Period leaderboard tracking top players
#[account]
#[derive(InitSpace)]
pub struct PeriodLeaderboard {
    #[max_len(20)]
    pub period_id: String,
    pub period_type: PeriodType,
    #[max_len(10)]
    pub entries: Vec<LeaderEntry>,
    pub total_players: u32,           
    pub prize_pool: u64,
    pub lucky_draw_pool: u64,
    pub finalized: bool,
    pub created_at: i64,
    pub finalized_at: Option<i64>,
}

/// Lucky Draw State (moved from prize.rs for ARCH-2)
#[account]
#[derive(InitSpace)]
pub struct LuckyDrawState {
    pub period_id: [u8; 20],
    pub winning_index: u32,     // VRF-selected index into candidates list
    pub amount: u64,
    pub is_claimed: bool,
    pub timestamp: i64,
    pub bump: u8,
    pub is_pending: bool,       // VRF request pending
    pub candidates_count: u32,  // Number of eligible candidates
}

/// Weekly participants Merkle root (moved from prize.rs for ARCH-2)
#[account]
#[derive(InitSpace)]
pub struct WeeklyParticipantsRoot {
    pub period_id: [u8; 10],       // e.g., "2025-W51"
    pub merkle_root: [u8; 32],     // Merkle root hash
    pub participants_count: u32,   // Number of participants
    pub timestamp: i64,            // When root was set
    pub bump: u8,
}
