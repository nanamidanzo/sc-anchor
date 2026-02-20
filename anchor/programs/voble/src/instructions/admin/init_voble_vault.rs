use anchor_lang::prelude::*;
use crate::contexts::InitializeVobleVault;

/// Initialize Voble token vault
pub fn initialize_voble_vault(ctx: Context<InitializeVobleVault>) -> Result<()> {
    msg!("Voble vault initialized: {}", ctx.accounts.voble_vault.key());
    msg!("Mint: {}", ctx.accounts.voble_mint.key());
    Ok(())
}
