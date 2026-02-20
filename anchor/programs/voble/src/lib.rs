use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::anchor::ephemeral;

pub mod constants;
pub mod contexts;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;
pub mod utils;

use contexts::*;
pub use constants::*;
pub use events::*;
pub use state::*;

use instructions::{admin, game, leaderboard, prize, profile};


declare_id!("VBLyB3nFkiLeYP14DHqtYGP9tyYRbR9igkTkeBj3n3A");

#[cfg(not(feature = "no-entrypoint"))]
use solana_security_txt::security_txt;

#[cfg(not(feature = "no-entrypoint"))]
security_txt! {
    name: "Voble",
    project_url: "https://voble.fun",
    contacts: "email:security@voble.fun",
    policy: "https://github.com/voble-fun/voble-security/blob/main/SECURITY.md"
}

#[ephemeral]
#[program]
pub mod voble {
    use super::*;


    use crate::contexts::leaderboard::{FinalizeLeaderboard, InitializePeriodLeaderboard};
    use crate::contexts::gameplay::ResetSession;
    use crate::contexts::prize::{ClaimLuckyDrawPrize, InitializeLuckyDrawState, RequestLuckyDraw, ConsumeLuckyDrawRandomness, SetWeeklyParticipantsRoot};
    
    pub fn initialize_global_config(
        ctx: Context<InitializeGlobalConfig>,
        ticket_price: u64,
        prize_split_daily: u16,
        prize_split_weekly: u16,
        prize_split_monthly: u16,
        platform_revenue_split: u16,
        lucky_draw_split: u16,
        winner_splits_daily: Vec<u16>,
        winner_splits_weekly: Vec<u16>,
        winner_splits_monthly: Vec<u16>,
        usdc_mint: Pubkey,
        voble_mint: Pubkey,
        cron_authority: Option<Pubkey>,
    ) -> Result<()> {
        admin::initialize_global_config(
            ctx,
            ticket_price,
            prize_split_daily,
            prize_split_weekly,
            prize_split_monthly,
            platform_revenue_split,
            lucky_draw_split,
            winner_splits_daily,
            winner_splits_weekly,
            winner_splits_monthly,
            usdc_mint,
            voble_mint,
            cron_authority,
        )
    }

    pub fn set_config(
        ctx: Context<SetConfig>,
        ticket_price: Option<u64>,
        paused: Option<bool>,
        prize_split_daily: Option<u16>,
        prize_split_weekly: Option<u16>,
        prize_split_monthly: Option<u16>,
        platform_revenue_split: Option<u16>,
        lucky_draw_split: Option<u16>,
        winner_splits_daily: Option<Vec<u16>>,
        winner_splits_weekly: Option<Vec<u16>>,
        winner_splits_monthly: Option<Vec<u16>>,
        cron_authority: Option<Pubkey>,
    ) -> Result<()> {
        admin::set_config(
            ctx,
            ticket_price,
            paused,
            prize_split_daily,
            prize_split_weekly,
            prize_split_monthly,
            platform_revenue_split,
            lucky_draw_split,
            winner_splits_daily,
            winner_splits_weekly,
            winner_splits_monthly,
            cron_authority,
        )
    }

    pub fn initialize_vaults(ctx: Context<InitializeVaults>) -> Result<()> {
        admin::initialize_vaults(ctx)
    }

    pub fn withdraw_platform_revenue(
        ctx: Context<WithdrawPlatformRevenue>,
        amount: Option<u64>,
    ) -> Result<()> {
        admin::withdraw_platform_revenue(ctx, amount)
    }

    /// Initialize Voble token vault
    pub fn initialize_voble_vault(ctx: Context<InitializeVobleVault>) -> Result<()> {
        admin::initialize_voble_vault(ctx)
    }

    /// Pay referral commission from platform vault to referrer
    pub fn withdraw_referral_payout(
        ctx: Context<WithdrawReferralPayout>,
        amount: u64,
    ) -> Result<()> {
        admin::withdraw_referral_payout(ctx, amount)
    }


    pub fn initialize_user_profile(
        ctx: Context<InitializeUserProfile>,
        username: String,
    ) -> Result<()> {
        profile::initialize_user_profile(ctx, username)
    }

    pub fn trade_activity_points(
        ctx: Context<TradeActivityPoints>,
        points_to_trade: u32,
    ) -> Result<()> {
        profile::trade_activity_points(ctx, points_to_trade)
    }

    pub fn finalize_daily(ctx: Context<FinalizeDaily>, period_id: String) -> Result<()> {
        prize::finalize_daily(ctx, period_id)
    }

    pub fn finalize_weekly(ctx: Context<FinalizeWeekly>, period_id: String) -> Result<()> {
        prize::finalize_weekly(ctx, period_id)
    }

    pub fn finalize_monthly(ctx: Context<FinalizeMonthly>, period_id: String) -> Result<()> {
        prize::finalize_monthly(ctx, period_id)
    }

    pub fn claim_daily(ctx: Context<ClaimDaily>) -> Result<()> {
        prize::claim_daily(ctx)
    }

    pub fn claim_weekly(ctx: Context<ClaimWeekly>) -> Result<()> {
        prize::claim_weekly(ctx)
    }

    pub fn claim_monthly(ctx: Context<ClaimMonthly>) -> Result<()> {
        prize::claim_monthly(ctx)
    }

    pub fn create_daily_winner_entitlement(
        ctx: Context<CreateDailyWinnerEntitlement>,
        period_id: String,
        rank: u8,
        amount: u64,
    ) -> Result<()> {
        prize::create_daily_winner_entitlement(ctx, period_id, rank, amount)
    }

    pub fn create_weekly_winner_entitlement(
        ctx: Context<CreateWeeklyWinnerEntitlement>,
        period_id: String,
        rank: u8,
        amount: u64,
    ) -> Result<()> {
        prize::create_weekly_winner_entitlement(ctx, period_id, rank, amount)
    }

    pub fn create_monthly_winner_entitlement(
        ctx: Context<CreateMonthlyWinnerEntitlement>,
        period_id: String,
        rank: u8,
        amount: u64,
    ) -> Result<()> {
        prize::create_monthly_winner_entitlement(ctx, period_id, rank, amount)
    }


    /// Set weekly participants Merkle root (called before lucky draw)
    pub fn set_weekly_participants_root(
        ctx: Context<SetWeeklyParticipantsRoot>,
        period_id: String,
        merkle_root: [u8; 32],
        participants_count: u32,
    ) -> Result<()> {
        prize::set_weekly_participants_root(ctx, period_id, merkle_root, participants_count)
    }

    /// Initialize lucky draw state (must be called before request_lucky_draw)
    pub fn initialize_lucky_draw_state(
        ctx: Context<InitializeLuckyDrawState>,
        period_id: String,
    ) -> Result<()> {
        prize::initialize_lucky_draw_state(ctx, period_id)
    }

    /// Request VRF randomness for lucky draw
    /// SECURITY: participants_root must be set BEFORE calling this
    pub fn request_lucky_draw(
        ctx: Context<RequestLuckyDraw>,
        period_id: String,
    ) -> Result<()> {
        prize::request_lucky_draw(ctx, period_id)
    }

    /// Consume VRF randomness and select lucky draw winning index
    pub fn consume_lucky_draw_randomness(
        ctx: Context<ConsumeLuckyDrawRandomness>,
        randomness: [u8; 32],
    ) -> Result<()> {
        prize::consume_lucky_draw_randomness(ctx, randomness)
    }

    /// Claim lucky draw prize - winner must provide Merkle proof of their position
    pub fn claim_lucky_draw_prize(
        ctx: Context<ClaimLuckyDrawPrize>,
        period_id: String,
        merkle_proof: Vec<[u8; 32]>,
    ) -> Result<()> {
        prize::claim_lucky_draw_prize(ctx, period_id, merkle_proof)
    }


    pub fn initialize_period_leaderboard(
        ctx: Context<InitializePeriodLeaderboard>,
        period_id: String,
        period_type: u8,
    ) -> Result<()> {
        leaderboard::initialize_period_leaderboard(ctx, period_id, period_type)
    }

    pub fn finalize_leaderboard(
        ctx: Context<FinalizeLeaderboard>,
        period_id: String,
        period_type: u8,
    ) -> Result<()> {
        leaderboard::finalize_leaderboard(ctx, period_id, period_type)
    }



    /// Initialize session account (one-time setup)
    pub fn initialize_session(ctx: Context<InitializeSession>) -> Result<()> {
        game::initialize_session(ctx)
    }

    /// Buy ticket and start game in one transaction (RECOMMENDED)
    pub fn buy_ticket_and_start_game(
        ctx: Context<BuyTicketAndStartGame>,
        daily_period_id: String,
        weekly_period_id: String,
        monthly_period_id: String,
        authorized_session_key: Pubkey,
    ) -> Result<()> {
        game::buy_ticket_and_start_game(ctx, daily_period_id, weekly_period_id, monthly_period_id, authorized_session_key)
    }

    /// Delegate session to Ephemeral Rollup
    pub fn delegate_session_permission(ctx: Context<DelegateSessionPermission>) -> Result<()> {
        game::delegate_session_permission(ctx)
    }

    /// Create session permission for Private ER (player can read session)
    pub fn create_session_permission(ctx: Context<CreateSessionPermission>) -> Result<()> {
        game::create_session_permission(ctx)
    }

    /// Initialize target word account (stores secret word separately)
    pub fn initialize_target_word(ctx: Context<InitializeTargetWord>) -> Result<()> {
        game::initialize_target_word(ctx)
    }

    /// Create permission for target word (with empty members - no one can read)
    pub fn create_target_word_permission(ctx: Context<CreateTargetWordPermission>) -> Result<()> {
        game::create_target_word_permission(ctx)
    }

    /// Delegate target word and permission to TEE
    pub fn delegate_target_word_permission(ctx: Context<DelegateTargetWordPermission>) -> Result<()> {
        game::delegate_target_word_permission(ctx)
    }

    /// Delegate session to TEE for write access (standard ER delegation)
    pub fn delegate_session(ctx: Context<DelegateSession>, player: Pubkey) -> Result<()> {
        game::delegate_session(ctx, player)
    }

    /// Delegate target word to TEE for write access (standard ER delegation)
    pub fn delegate_target_word(ctx: Context<DelegateTargetWord>, player: Pubkey) -> Result<()> {
        game::delegate_target_word(ctx, player)
    }
    
    /// Reset session state and select word (runs inside TEE)
    pub fn reset_session(ctx: Context<ResetSession>, period_id: String) -> Result<()> {
        game::reset_session(ctx, period_id)
    }

    pub fn submit_guess(ctx: Context<SubmitGuess>, guess: String) -> Result<()> {
        game::submit_guess(ctx, guess)
    }

    pub fn update_player_stats(
        ctx: Context<UpdatePlayerStats>,
        daily_period_id: String,
        weekly_period_id: String,
        monthly_period_id: String,
    ) -> Result<()> {
        game::update_player_stats(ctx, daily_period_id, weekly_period_id, monthly_period_id)
    }

    /// Undelegate session and permission from Ephemeral Rollup
    pub fn undelegate_session_permission(ctx: Context<UndelegateSessionPermission>) -> Result<()> {
        game::undelegate_session_permission(ctx)
    }

    /// Close session permission to receive deposit back
    pub fn close_session_permission(ctx: Context<CloseSessionPermission>) -> Result<()> {
        game::close_session_permission(ctx)
    }

    /// Close target word permission to receive deposit back
    pub fn close_target_word_permission(ctx: Context<CloseTargetWordPermission>) -> Result<()> {
        game::close_target_word_permission(ctx)
    }

    pub fn commit_and_update_stats(
        ctx: Context<CommitAndUpdateStats>,
        daily_period_id: String,
        weekly_period_id: String,
        monthly_period_id: String,
    ) -> Result<()> {
        game::commit_and_update_stats(ctx, daily_period_id, weekly_period_id, monthly_period_id)
    }


}
