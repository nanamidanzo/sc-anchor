use crate::{contexts::*, errors::VobleError, events::*, constants::*};
use anchor_lang::prelude::*;
use anchor_spl::token_interface::{transfer_checked, TransferChecked};

/// Trade activity points for Voble tokens
///
/// Exchange rate: 1 Activity Point = 500 Voble Tokens
pub fn trade_activity_points(ctx: Context<TradeActivityPoints>, points_to_trade: u32) -> Result<()> {
    let user_profile = &mut ctx.accounts.user_profile;
    
    // 1. Validate user has enough points
    require!(
        user_profile.activity_points >= points_to_trade,
        VobleError::InsufficientActivityPoints
    );

    // 2. Calculate token amount
    // 1 point = 500 tokens
    let points_multiplier: u64 = 500;
    let decimals = ctx.accounts.voble_mint.decimals;
    
    // Calculate raw amount: points * 500 * 10^decimals
    let token_amount_base = (points_to_trade as u64).checked_mul(points_multiplier)
        .ok_or(VobleError::MathOverflow)?;
        
    let token_amount = token_amount_base.checked_mul(10u64.pow(decimals as u32))
        .ok_or(VobleError::MathOverflow)?;

    // 3. Decrement activity points
    user_profile.activity_points = user_profile.activity_points.checked_sub(points_to_trade)
        .ok_or(VobleError::MathOverflow)?;

    // 4. Transfer tokens from vault to user
    let seeds = &[SEED_VOBLE_VAULT, &[ctx.bumps.voble_vault]];
    let signer = &[&seeds[..]];

    let transfer_accounts = TransferChecked {
        from: ctx.accounts.voble_vault.to_account_info(),
        mint: ctx.accounts.voble_mint.to_account_info(),
        to: ctx.accounts.user_token_account.to_account_info(),
        authority: ctx.accounts.voble_vault.to_account_info(),
    };
    
    let cpi_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        transfer_accounts,
        signer
    );
    
    transfer_checked(cpi_ctx, token_amount, decimals)?;

    // 5. Emit event
    emit_cpi!(ActivityPointsTraded {
        player: ctx.accounts.player.key(),
        points_traded: points_to_trade,
        tokens_received: token_amount,
        new_points_balance: user_profile.activity_points,
    });

    msg!("Traded {} points for {} Voble tokens", points_to_trade, token_amount_base);

    Ok(())
}
