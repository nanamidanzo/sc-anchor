use crate::{constants::*, contexts::*, errors::VobleError, utils::math::calculate_bps, utils::validation::{validate_daily_period_id, validate_weekly_period_id, validate_monthly_period_id}};
use anchor_lang::prelude::*;
use anchor_spl::token_interface::{TransferChecked, transfer_checked};
use ephemeral_rollups_sdk::cpi::DelegateConfig;

use ephemeral_rollups_sdk::ephem::{MagicInstructionBuilder, MagicAction, CallHandler, CommitType};
use ephemeral_rollups_sdk::{ActionArgs, ShortAccountMeta};
use ephemeral_rollups_sdk::access_control::{
    instructions::{
        CreatePermissionCpiBuilder, DelegatePermissionCpiBuilder,
        CommitAndUndelegatePermissionCpiBuilder, ClosePermissionCpiBuilder,

    },
    structs::{Member, MembersArgs, AUTHORITY_FLAG, TX_LOGS_FLAG},
};

/// Buy ticket and start a new Voble game
pub fn buy_ticket_and_start_game(
    ctx: Context<BuyTicketAndStartGame>,
    daily_period_id: String,
    weekly_period_id: String,
    monthly_period_id: String,
    authorized_session_key: Pubkey,
) -> Result<()> {
    let config = &ctx.accounts.global_config;

    require!(!config.paused, VobleError::GamePaused);
    validate_daily_period_id(&daily_period_id)?;
    validate_weekly_period_id(&weekly_period_id)?;
    validate_monthly_period_id(&monthly_period_id)?;

    // Check if user already played this period before transfer funds (fail-fast)
    require!(
        ctx.accounts.user_profile.last_paid_period != daily_period_id,
        VobleError::AlreadyPlayedThisPeriod
    );

    let ticket_price = config.ticket_price;
    let decimals = ctx.accounts.mint.decimals;

    // Calculate prize distribution splits (using u128 intermediate to prevent overflow)
    let daily_amount = calculate_bps(ticket_price, config.prize_split_daily);
    let weekly_amount = calculate_bps(ticket_price, config.prize_split_weekly);
    let monthly_amount = calculate_bps(ticket_price, config.prize_split_monthly);
    let lucky_draw_amount = calculate_bps(ticket_price, config.lucky_draw_split);

    // Calculate platform amount last, adding any remainder from rounding
    // This ensures ALL tokens are distributed (no dust left behind)
    let base_platform_amount = calculate_bps(ticket_price, config.platform_revenue_split);
    let subtotal = daily_amount + weekly_amount + monthly_amount + lucky_draw_amount + base_platform_amount;
    let remainder = ticket_price.saturating_sub(subtotal);
    let platform_amount = base_platform_amount + remainder;

    // Validate total equals ticket price (should always pass with remainder handling)
    let total_distributed = daily_amount + weekly_amount + monthly_amount + platform_amount + lucky_draw_amount;
    require!(
        total_distributed == ticket_price,
        VobleError::InvalidPrizeSplits
    );

    let token_program_info = ctx.accounts.token_program.to_account_info();
    let from_info = ctx.accounts.payer_token_account.to_account_info();
    let authority_info = ctx.accounts.payer.to_account_info();
    let mint_info = ctx.accounts.mint.to_account_info();

    transfer_checked(
        CpiContext::new(
            token_program_info.clone(),
            TransferChecked {
                from: from_info.clone(),
                to: ctx.accounts.daily_prize_vault.to_account_info(),
                authority: authority_info.clone(),
                mint: mint_info.clone()
            },
        ),
        daily_amount,
        decimals
    )?;

    transfer_checked(
        CpiContext::new(
            token_program_info.clone(),
            TransferChecked {
                from: from_info.clone(),
                to: ctx.accounts.weekly_prize_vault.to_account_info(),
                authority: authority_info.clone(),
                mint: mint_info.clone()
            },
        ),
        weekly_amount,
        decimals
    )?;

    transfer_checked(
        CpiContext::new(
            token_program_info.clone(),
            TransferChecked {
                from: from_info.clone(),
                to: ctx.accounts.monthly_prize_vault.to_account_info(),
                authority: authority_info.clone(),
                mint: mint_info.clone()
            },
        ),
        monthly_amount,
        decimals
    )?;

    transfer_checked(
        CpiContext::new(
            token_program_info.clone(),
            TransferChecked {
                from: from_info.clone(),
                to: ctx.accounts.platform_vault.to_account_info(),
                authority: authority_info.clone(),
                mint: mint_info.clone()
            },
        ),
        platform_amount,
        decimals
    )?;

    transfer_checked(
        CpiContext::new(
            token_program_info,
            TransferChecked {
                from: from_info,
                to: ctx.accounts.lucky_draw_vault.to_account_info(),
                authority: authority_info,
                mint: mint_info
            },
        ),
        lucky_draw_amount,
        decimals
    )?;

    // Track per-period deposits for vault isolation (M-6 fix)
    ctx.accounts.daily_leaderboard.prize_pool = ctx.accounts.daily_leaderboard.prize_pool
        .checked_add(daily_amount).ok_or(VobleError::MathOverflow)?;
    ctx.accounts.weekly_leaderboard.prize_pool = ctx.accounts.weekly_leaderboard.prize_pool
        .checked_add(weekly_amount).ok_or(VobleError::MathOverflow)?;
    ctx.accounts.monthly_leaderboard.prize_pool = ctx.accounts.monthly_leaderboard.prize_pool
        .checked_add(monthly_amount).ok_or(VobleError::MathOverflow)?;

    // Track lucky draw deposits on weekly leaderboard (H-2 vault isolation)
    ctx.accounts.weekly_leaderboard.lucky_draw_pool = ctx.accounts.weekly_leaderboard.lucky_draw_pool
        .checked_add(lucky_draw_amount).ok_or(VobleError::MathOverflow)?;

    let user_profile = &mut ctx.accounts.user_profile;
    user_profile.last_paid_period = daily_period_id.clone();
    user_profile.authorized_session_key = authorized_session_key;

    Ok(())
}

pub fn initialize_session(ctx: Context<InitializeSession>) -> Result<()> {
    let session = &mut ctx.accounts.session;
    session.player = ctx.accounts.payer.key();

    session.revealed_target_word = [0u8; 6];  // Empty until game completes

    Ok(())
}

/// Delegate session and permission to Ephemeral Rollup for privacy
pub fn delegate_session_permission(ctx: Context<DelegateSessionPermission>) -> Result<()> {
    let DelegateSessionPermission {
        payer,
        player,
        session,
        permission,
        permission_program,
        system_program,
        owner_program,
        delegation_buffer,
        delegation_record,
        delegation_metadata,
        delegation_program,
        validator,
    } = ctx.accounts;

    // SDK 0.8.0: DelegatePermissionCpiBuilder - matches program-implementation.md exactly
    DelegatePermissionCpiBuilder::new(permission_program)
        .payer(payer)
        .authority(player, false)
        .permissioned_account(&session.to_account_info(), true) // program is permissioned_account owner
        .permission(permission)
        .system_program(system_program)
        .owner_program(owner_program)
        .delegation_buffer(delegation_buffer)
        .delegation_record(delegation_record)
        .delegation_metadata(delegation_metadata)
        .delegation_program(delegation_program)
        .validator(Some(validator))
        .invoke_signed(&[&[
            SEED_SESSION,
            player.key().as_ref(),
            &[ctx.bumps.session],
        ]])?; // seeds of permissioned_account + bump

    msg!("Secure session delegated");
    Ok(())
}

/// Create permission for session account (Private ER)
/// This restricts read access to only the player via TEE
pub fn create_session_permission(ctx: Context<CreateSessionPermission>) -> Result<()> {
    let CreateSessionPermission {
        payer,
        player,
        session,
        permission,
        permission_program,
        system_program,
    } = ctx.accounts;

    // Create permission with PLAYER as member (player can read session)
    // SDK 0.8.0: CreatePermissionCpiBuilder now handles both group and permission creation
    let members = Some(vec![
        Member {
            flags: AUTHORITY_FLAG | TX_LOGS_FLAG, // authority + can see transaction logs
            pubkey: player.key(),
        },
    ]);

    CreatePermissionCpiBuilder::new(permission_program)
        .permissioned_account(&session.to_account_info())
        .permission(permission)
        .payer(payer)
        .system_program(system_program)
        .args(MembersArgs { members })
        .invoke_signed(&[&[
            SEED_SESSION,
            player.key().as_ref(),
            &[ctx.bumps.session],
        ]])?;

    Ok(())
}

/// Initialize target word account
pub fn initialize_target_word(ctx: Context<InitializeTargetWord>) -> Result<()> {
    ctx.accounts.target_word.word = [0u8; 6];
    ctx.accounts.target_word.bump = ctx.bumps.target_word;

    Ok(())
}

/// Create permission for target word (with empty members - no one can read)
/// No one can read the target word during gameplay
pub fn create_target_word_permission(ctx: Context<CreateTargetWordPermission>) -> Result<()> {
    let CreateTargetWordPermission {
        payer,
        player,
        target_word,
        permission,
        permission_program,
        system_program,
    } = ctx.accounts;

    // SDK 0.8.0: CreatePermissionCpiBuilder with None members = no one can read
    CreatePermissionCpiBuilder::new(permission_program)
        .permissioned_account(&target_word.to_account_info())
        .permission(permission)
        .payer(payer)
        .system_program(system_program)
        .args(MembersArgs { members: None }) // EMPTY - blocks all read access
        .invoke_signed(&[&[
            SEED_TARGET_WORD,
            player.key().as_ref(),
            &[ctx.bumps.target_word],
        ]])?;

    Ok(())
}

/// Delegate target word account and permission to TEE for privacy
pub fn delegate_target_word_permission(ctx: Context<DelegateTargetWordPermission>) -> Result<()> {
    let DelegateTargetWordPermission {
        payer,
        player,
        target_word,
        permission,
        permission_program,
        system_program,
        owner_program,
        delegation_buffer,
        delegation_record,
        delegation_metadata,
        delegation_program,
        validator,
    } = ctx.accounts;

    // SDK 0.8.0: DelegatePermissionCpiBuilder - matches program-implementation.md exactly
    DelegatePermissionCpiBuilder::new(permission_program)
        .payer(payer)
        .authority(player, false)
        .permissioned_account(&target_word.to_account_info(), true) // program is permissioned_account owner
        .permission(permission)
        .system_program(system_program)
        .owner_program(owner_program)
        .delegation_buffer(delegation_buffer)
        .delegation_record(delegation_record)
        .delegation_metadata(delegation_metadata)
        .delegation_program(delegation_program)
        .validator(Some(validator))
        .invoke_signed(&[&[
            SEED_TARGET_WORD,
            player.key().as_ref(),
            &[ctx.bumps.target_word],
        ]])?; // seeds of permissioned_account + bump
    
    msg!("Target word delegated");

    Ok(())
}


/// Undelegate session and permission, commit to base layer
pub fn undelegate_session_permission(ctx: Context<UndelegateSessionPermission>) -> Result<()> {
    let UndelegateSessionPermission {
        payer: _payer,
        player,
        session,
        permission,
        permission_program,
        magic_program,
        magic_context,
    } = ctx.accounts;

    // SDK 0.8.0: CommitAndUndelegatePermissionCpiBuilder undelegates both permission and account
    CommitAndUndelegatePermissionCpiBuilder::new(permission_program)
        .authority(player, false)
        .permissioned_account(&session.to_account_info(), true)
        .permission(permission)
        .magic_program(magic_program)
        .magic_context(magic_context)
        .invoke_signed(&[&[
            SEED_SESSION,
            player.key().as_ref(),
            &[ctx.bumps.session],
        ]])?;
    
    msg!("Session committed");
    
    Ok(())
}

/// Close session permission to receive deposit back
pub fn close_session_permission(ctx: Context<CloseSessionPermission>) -> Result<()> {
    let CloseSessionPermission {
        payer,
        player,
        session,
        permission,
        permission_program,
    } = ctx.accounts;

    ClosePermissionCpiBuilder::new(permission_program)
        .payer(payer)
        .authority(player, true)
        .permissioned_account(&session.to_account_info(), true)
        .permission(permission)
        .invoke_signed(&[&[
            SEED_SESSION,
            player.key().as_ref(),
            &[ctx.bumps.session],
        ]])?;

    msg!("Session closed");
    Ok(())
}

/// Close target word permission to receive deposit back
pub fn close_target_word_permission(ctx: Context<CloseTargetWordPermission>) -> Result<()> {
    let CloseTargetWordPermission {
        payer,
        player,
        target_word,
        permission,
        permission_program,
    } = ctx.accounts;

    ClosePermissionCpiBuilder::new(permission_program)
        .payer(payer)
        .authority(player, true)
        .permissioned_account(&target_word.to_account_info(), true)
        .permission(permission)
        .invoke_signed(&[&[
            SEED_TARGET_WORD,
            player.key().as_ref(),
            &[ctx.bumps.target_word],
        ]])?;

    msg!("Target word closed");
    Ok(())
}

/// Commit and update stats when undelegate
pub fn commit_and_update_stats(
    ctx: Context<CommitAndUpdateStats>,
    daily_period_id: String,
    weekly_period_id: String,
    monthly_period_id: String,
) -> Result<()> {
    validate_daily_period_id(&daily_period_id)?;
    validate_weekly_period_id(&weekly_period_id)?;
    validate_monthly_period_id(&monthly_period_id)?;

    let instruction_data = anchor_lang::InstructionData::data(
        &crate::instruction::UpdatePlayerStats {
            daily_period_id: daily_period_id.clone(),
            weekly_period_id: weekly_period_id.clone(),
            monthly_period_id: monthly_period_id.clone(),
        }
    );

    let action_args = ActionArgs::new(instruction_data);

    // Derive event_authority PDA for emit_cpi!
    let (event_authority, _) = Pubkey::find_program_address(
        &[b"__event_authority"],
        &crate::ID
    );

    let action_accounts = vec![
        ShortAccountMeta {
            pubkey: ctx.accounts.daily_leaderboard.key(),
            is_writable: true,
        },
        ShortAccountMeta {
            pubkey: ctx.accounts.weekly_leaderboard.key(),
            is_writable: true,
        },
        ShortAccountMeta {
            pubkey: ctx.accounts.monthly_leaderboard.key(),
            is_writable: true,
        },
        ShortAccountMeta {
            pubkey: ctx.accounts.user_profile.key(),
            is_writable: true,
        },
        ShortAccountMeta {
            pubkey: ctx.accounts.session.key(),
            is_writable: false,
        },
        
        // Required by #[event_cpi] for emit_cpi! macro 
        ShortAccountMeta {
            pubkey: event_authority,
            is_writable: false,
        },
        ShortAccountMeta {
            pubkey: crate::ID,
            is_writable: false,
        },
    ];


    let action = CallHandler {
        destination_program: crate::ID,
        accounts: action_accounts,
        args: action_args,
        escrow_authority: ctx.accounts.payer.to_account_info(),
        compute_units: 400_000,
    };

    let magic_action = MagicInstructionBuilder {
        payer: ctx.accounts.payer.to_account_info(),
        magic_context: ctx.accounts.magic_context.to_account_info(),
        magic_program: ctx.accounts.magic_program.to_account_info(),
        magic_action: MagicAction::Commit(CommitType::WithHandler {
            commited_accounts: vec![ctx.accounts.session.to_account_info()],
            call_handlers: vec![action],
        }),
    };

    magic_action.build_and_invoke()?;

    msg!("Stats updated");
    
    Ok(())
}

/// Delegate session account to TEE for write access (standard ER delegation)
/// This complements the Permission Program delegation which handles privacy
pub fn delegate_session(ctx: Context<DelegateSession>, player: Pubkey) -> Result<()> {
    let validator = ctx.accounts.validator.as_ref().map(|v| v.key());
    
    ctx.accounts.delegate_session(
        &ctx.accounts.payer,
        &[SEED_SESSION, player.as_ref()],
        DelegateConfig {
            validator,
            commit_frequency_ms: 0,
        },
    )?;
    
    msg!("Session writable");
    Ok(())
}

/// Delegate target word account to TEE for write access (standard ER delegation)
/// This complements the Permission Program delegation which handles privacy
pub fn delegate_target_word(ctx: Context<DelegateTargetWord>, player: Pubkey) -> Result<()> {
    let validator = ctx.accounts.validator.as_ref().map(|v| v.key());
    
    ctx.accounts.delegate_target_word(
        &ctx.accounts.payer,
        &[SEED_TARGET_WORD, player.as_ref()],
        DelegateConfig {
            validator,
            commit_frequency_ms: 0,
        },
    )?;
    
    msg!("Target word writable");
    Ok(())
}
