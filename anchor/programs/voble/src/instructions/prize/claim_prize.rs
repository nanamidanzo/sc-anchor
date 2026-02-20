use crate::{constants::*, contexts::*, errors::VobleError, events::*};
use anchor_lang::prelude::*;

/// Claim a prize for a finalized period
pub fn claim_daily(ctx: Context<ClaimDaily>) -> Result<()> {
    claim_prize_internal(
        &mut ctx.accounts.winner_entitlement,
        &mut ctx.accounts.user_profile,
        &mut ctx.accounts.global_config,
        &ctx.accounts.payout_vault,
        &ctx.accounts.winner,
        &ctx.accounts.winner_token_account,
        &ctx.accounts.token_program,
        &ctx.accounts.usdc_mint,
        ctx.bumps.payout_vault,
        SEED_PAYOUT_VAULT,
        "daily",
    )
}

pub fn claim_weekly(ctx: Context<ClaimWeekly>) -> Result<()> {
    claim_prize_internal(
        &mut ctx.accounts.winner_entitlement,
        &mut ctx.accounts.user_profile,
        &mut ctx.accounts.global_config,
        &ctx.accounts.payout_vault,
        &ctx.accounts.winner,
        &ctx.accounts.winner_token_account,
        &ctx.accounts.token_program,
        &ctx.accounts.usdc_mint,
        ctx.bumps.payout_vault,
        SEED_PAYOUT_VAULT,
        "weekly",
    )
}

pub fn claim_monthly(ctx: Context<ClaimMonthly>) -> Result<()> {
    claim_prize_internal(
        &mut ctx.accounts.winner_entitlement,
        &mut ctx.accounts.user_profile,
        &mut ctx.accounts.global_config,
        &ctx.accounts.payout_vault,
        &ctx.accounts.winner,
        &ctx.accounts.winner_token_account,
        &ctx.accounts.token_program,
        &ctx.accounts.usdc_mint,
        ctx.bumps.payout_vault,
        SEED_PAYOUT_VAULT,
        "monthly",
    )
}

/// Internal function to claim prize for any period type
fn claim_prize_internal<'info>(
    entitlement: &mut Account<'info, crate::state::WinnerEntitlement>,
    user_profile: &mut Account<'info, crate::state::UserProfile>,
    global_config: &mut Account<'info, crate::state::GlobalConfig>,
    vault: &InterfaceAccount<'info, anchor_spl::token_interface::TokenAccount>,
    winner: &Signer<'info>,
    winner_token_account: &InterfaceAccount<'info, anchor_spl::token_interface::TokenAccount>,
    token_program: &Interface<'info, anchor_spl::token_interface::TokenInterface>,
    usdc_mint: &InterfaceAccount<'info, anchor_spl::token_interface::Mint>,
    vault_bump: u8,
    vault_seed: &[u8],
    period_type: &str,
) -> Result<()> {
    require!(!global_config.paused, VobleError::GamePaused);
    require!(!entitlement.claimed, VobleError::AlreadyClaimed);

    let amount = entitlement.amount;
    let vault_balance = vault.amount;

    require!(
        vault_balance >= amount,
        VobleError::InsufficientVaultBalance
    );


    let vault_seeds = &[vault_seed, &[vault_bump]];
    let signer_seeds = &[&vault_seeds[..]];

    let decimals = usdc_mint.decimals;

    anchor_spl::token_interface::transfer_checked(
        CpiContext::new_with_signer(
            token_program.to_account_info(),
            anchor_spl::token_interface::TransferChecked {
                from: vault.to_account_info(),
                to: winner_token_account.to_account_info(),
                authority: vault.to_account_info(),
                mint: usdc_mint.to_account_info(),
            },
            signer_seeds,
        ),
        amount,
        decimals,
    )?;

    entitlement.claimed = true;

    // Update user profile stats
    user_profile.total_prize_winnings = user_profile
        .total_prize_winnings
        .saturating_add(amount);

    // Update global leaderboard prizes counter
    global_config.total_leaderboard_prizes_claimed = global_config
        .total_leaderboard_prizes_claimed
        .saturating_add(amount);

    // ========== EMIT EVENT ==========
    emit!(PrizeClaimed {
        winner: winner.key(),
        period_type: period_type.to_string(),
        period_id: entitlement.period_id.clone(),
        rank: entitlement.rank,
        amount,
    });

    msg!("Prize claimed: {} USDC", amount);

    Ok(())
}
