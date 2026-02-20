use crate::{contexts::*, events::*};
use anchor_lang::prelude::*;

/// Initialize USDC prize vaults for the Voble game
pub fn initialize_vaults(ctx: Context<InitializeVaults>) -> Result<()> {
    let daily_vault_key = ctx.accounts.daily_prize_vault.key();
    let weekly_vault_key = ctx.accounts.weekly_prize_vault.key();
    let monthly_vault_key = ctx.accounts.monthly_prize_vault.key();
    let platform_vault_key = ctx.accounts.platform_vault.key();
    let lucky_draw_vault_key = ctx.accounts.lucky_draw_vault.key();
    let payout_vault_key = ctx.accounts.payout_vault.key();
    let authority_key = ctx.accounts.authority.key();

    emit_cpi!(VaultsInitialized {
        daily_vault: daily_vault_key,
        weekly_vault: weekly_vault_key,
        monthly_vault: monthly_vault_key,
        platform_vault: platform_vault_key,
        lucky_draw_vault: lucky_draw_vault_key,
        payout_vault: payout_vault_key,
        authority: authority_key,
    });

    msg!("USDC vaults initialized");

    Ok(())
}
