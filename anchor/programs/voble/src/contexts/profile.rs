use anchor_lang::prelude::*;
use crate::constants::*;
use crate::state::*;
use anchor_spl::token_interface::{TokenAccount, Mint, TokenInterface};

/// Initialize user profile
#[event_cpi]
#[derive(Accounts)]
#[instruction(username: String)]
pub struct InitializeUserProfile<'info> {
    #[account(
        init,
        payer = payer,
        space = 8 + UserProfile::INIT_SPACE,
        seeds = [SEED_USER_PROFILE, payer.key().as_ref()],
        bump
    )]
    pub user_profile: Account<'info, UserProfile>,
    
    #[account(mut)]
    pub payer: Signer<'info>,
    
    pub system_program: Program<'info, System>,
}

/// Trade activity points for Voble tokens
#[event_cpi]
#[derive(Accounts)]
pub struct TradeActivityPoints<'info> {
    #[account(mut)]
    pub player: Signer<'info>,

    #[account(
        mut,
        seeds = [SEED_USER_PROFILE, player.key().as_ref()],
        bump,
        has_one = player
    )]
    pub user_profile: Account<'info, UserProfile>,

    #[account(
        mut,
        seeds = [SEED_VOBLE_VAULT],
        bump,
        token::mint = global_config.voble_mint,
        token::authority = voble_vault,
    )]
    pub voble_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = global_config.voble_mint,
        token::authority = player,
    )]
    pub user_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        address = global_config.voble_mint
    )]
    pub voble_mint: InterfaceAccount<'info, Mint>,

    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
    )]
    pub global_config: Account<'info, GlobalConfig>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}
