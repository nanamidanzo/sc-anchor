use crate::{constants::*, contexts::*, errors::VobleError, events::*};
use anchor_lang::prelude::*;

/// Withdraw referral payout from the platform vault
///
/// This instruction allows the authority (backend) to pay referral commissions
/// directly from the platform vault to a referrer's token account.
///
/// # Arguments
/// * `ctx` - The context containing the platform vault and authority
/// * `amount` - Amount to pay in USDC (smallest units)
///
/// # Validation
/// - Only the authority can call this instruction
/// - Vault must have sufficient balance
///
/// # Safety
/// - Uses PDA signer seeds to authorize the transfer
/// - Creates ATA for referrer if it doesn't exist
pub fn withdraw_referral_payout(
    ctx: Context<WithdrawReferralPayout>,
    amount: u64,
) -> Result<()> {
    let vault_balance = ctx.accounts.platform_vault.amount;

    // ========== VALIDATION ==========
    require!(
        amount <= vault_balance,
        VobleError::InsufficientVaultBalance
    );

    require!(amount > 0, VobleError::InvalidInput);

    // ========== TRANSFER ==========
    let vault_seeds = &[SEED_PLATFORM_VAULT, &[ctx.bumps.platform_vault]];
    let signer_seeds = &[&vault_seeds[..]];

    let decimals = ctx.accounts.usdc_mint.decimals;

    anchor_spl::token_interface::transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            anchor_spl::token_interface::TransferChecked {
                from: ctx.accounts.platform_vault.to_account_info(),
                to: ctx.accounts.referrer_token_account.to_account_info(),
                authority: ctx.accounts.platform_vault.to_account_info(),
                mint: ctx.accounts.usdc_mint.to_account_info(),
            },
            signer_seeds,
        ),
        amount,
        decimals,
    )?;

    let remaining_balance = vault_balance - amount;

    // ========== EMIT EVENT ==========
    emit_cpi!(ReferralPayoutSent {
        referrer: ctx.accounts.referrer.key(),
        amount,
        remaining_balance,
    });

    msg!("Referral payout: {} USDC to {}", amount, ctx.accounts.referrer.key());

    Ok(())
}
