use crate::constants::*;
use crate::state::*;

use anchor_lang::prelude::*;
use anchor_spl::token_interface::{TokenInterface, TokenAccount, Mint};

/// Initialize global configuration
#[event_cpi]
#[derive(Accounts)]
pub struct InitializeGlobalConfig<'info> {
    #[account(
        init,
        payer = authority,
        space = 8 + GlobalConfig::INIT_SPACE,
        seeds = [SEED_GLOBAL_CONFIG],
        bump
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

/// Update configuration settings
#[derive(Accounts)]
pub struct SetConfig<'info> {
    #[account(
        mut,
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        has_one = authority
    )]
    pub global_config: Account<'info, GlobalConfig>,

    pub authority: Signer<'info>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct InitializeVaults<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        has_one = authority
    )]
    pub global_config: Box<Account<'info, GlobalConfig>>,

    #[account(
        init,
        payer = authority,
        seeds = [SEED_DAILY_PRIZE_VAULT],
        bump,
        token::mint = usdc_mint,
        token::authority = daily_prize_vault,
    )]
    pub daily_prize_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init,
        payer = authority,
        seeds = [SEED_WEEKLY_PRIZE_VAULT],
        bump,
        token::mint = usdc_mint,
        token::authority = weekly_prize_vault,
    )]
    pub weekly_prize_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init,
        payer = authority,
        seeds = [SEED_MONTHLY_PRIZE_VAULT],
        bump,
        token::mint = usdc_mint,
        token::authority = monthly_prize_vault,
    )]
    pub monthly_prize_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init,
        payer = authority,
        seeds = [SEED_PLATFORM_VAULT],
        bump,
        token::mint = usdc_mint,
        token::authority = platform_vault,
    )]
    pub platform_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init,
        payer = authority,
        seeds = [SEED_LUCKY_DRAW_VAULT],
        bump,
        token::mint = usdc_mint,
        token::authority = lucky_draw_vault,
    )]
    pub lucky_draw_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init,
        payer = authority,
        seeds = [SEED_PAYOUT_VAULT],
        bump,
        token::mint = usdc_mint,
        token::authority = payout_vault,
    )]
    pub payout_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    pub usdc_mint: InterfaceAccount<'info, Mint>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub rent: Sysvar<'info, Rent>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct WithdrawPlatformRevenue<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        has_one = authority
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        mut,
        seeds = [SEED_PLATFORM_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = platform_vault,
    )]
    pub platform_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        mut,
        token::mint = global_config.usdc_mint,
    )]
    pub destination: InterfaceAccount<'info, TokenAccount>,

    pub usdc_mint: InterfaceAccount<'info, Mint>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
}

/// Initialize Voble token vault
#[derive(Accounts)]
pub struct InitializeVobleVault<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        has_one = authority
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        init,
        payer = authority,
        seeds = [SEED_VOBLE_VAULT],
        bump,
        token::mint = voble_mint,
        token::authority = voble_vault,
    )]
    pub voble_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(address = global_config.voble_mint)]
    pub voble_mint: InterfaceAccount<'info, Mint>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
}

/// Pay referral commission from platform vault
#[event_cpi]
#[derive(Accounts)]
pub struct WithdrawReferralPayout<'info> {
    #[account(
        seeds = [SEED_GLOBAL_CONFIG],
        bump,
        has_one = authority
    )]
    pub global_config: Account<'info, GlobalConfig>,

    #[account(
        mut,
        seeds = [SEED_PLATFORM_VAULT],
        bump,
        token::mint = global_config.usdc_mint,
        token::authority = platform_vault,
    )]
    pub platform_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(mut)]
    pub authority: Signer<'info>,

    /// The referrer receiving the payout
    /// CHECK: Just used for logging, actual transfer goes to their token account
    pub referrer: UncheckedAccount<'info>,

    /// Referrer's USDC token account (created with init_if_needed)
    #[account(
        init_if_needed,
        payer = authority,
        associated_token::mint = usdc_mint,
        associated_token::authority = referrer,
    )]
    pub referrer_token_account: InterfaceAccount<'info, TokenAccount>,

    pub usdc_mint: InterfaceAccount<'info, Mint>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, anchor_spl::associated_token::AssociatedToken>,
}

