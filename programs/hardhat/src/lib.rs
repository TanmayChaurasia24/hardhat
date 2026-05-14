use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_2022::{burn, mint_to, Burn, MintTo, Token2022},
    token_interface::{Mint, TokenAccount, TokenInterface},
};

declare_id!("78Ch3ELoBLhZZmnVnKdKbWBKcBFMq8B382AR7qYSwQ1G");

#[program]
pub mod hardhat {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        let config = &mut ctx.accounts.config;

        config.admin = ctx.accounts.admin.key();

        // FIXED
        config.mint = ctx.accounts.mint.key();

        config.paused = false;
        config.bump = ctx.bumps.config;
        config.mint_bump = ctx.bumps.mint;

        Ok(())
    }

    pub fn configure_minter(ctx: Context<ConfigureMinter>, allowance: u64) -> Result<()> {
        let minter_config = &mut ctx.accounts.minter_config;

        if !minter_config.is_init {
            minter_config.minter = ctx.accounts.minter.key();
            minter_config.total_amt_minted = 0;
            minter_config.is_init = true;
            minter_config.bump = ctx.bumps.minter_config;
        }

        minter_config.max_mint_allowed = allowance;

        msg!(
            "Configured minter {} with allowance {}",
            ctx.accounts.minter.key(),
            allowance
        );

        Ok(())
    }

    pub fn remove_minter(_ctx: Context<RemoveMinter>) -> Result<()> {
        msg!("minter removed");
        Ok(())
    }

    pub fn mint_token(ctx: Context<MintTokens>, amount: u64) -> Result<()> {
        let config = &ctx.accounts.config;

        require!(!config.paused, StablecoinError::Paused);

        let minter_config = &mut ctx.accounts.minter_config;
        let remaning = minter_config
            .max_mint_allowed
            .checked_sub(minter_config.total_amt_minted)
            .ok_or(StablecoinError::ExceedsAllowance)?;

        require!(amount <= remaning, StablecoinError::ExceedsAllowance);

        minter_config.total_amt_minted = minter_config
            .total_amt_minted
            .checked_add(amount)
            .ok_or(StablecoinError::Overflow)?;

        let signer_seeds: &[&[&[u8]]] = &[&[b"config", &[config.bump]]];

        mint_to(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                MintTo {
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.destination.to_account_info(),
                    authority: ctx.accounts.config.to_account_info(),
                },
                signer_seeds,
            ),
            amount,
        )?;

        msg!(
            "minted {} tokens to {}",
            amount,
            ctx.accounts.destination.key()
        );
        Ok(())
    }

    pub fn burn_tokens(ctx: Context<BurnTokens>, amount: u64) -> Result<()> {
        burn(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Burn {
                    mint: ctx.accounts.mint.to_account_info(),
                    from: ctx.accounts.token_account.to_account_info(),
                    authority: ctx.accounts.owner.to_account_info(),
                },
            ),
            amount,
        )?;

        msg!(
            "Burned {} tokens from {}",
            amount,
            ctx.accounts.token_account.key()
        );

        Ok(())
    }
    pub fn pause(ctx: Context<Pause>) -> Result<()> {
        ctx.accounts.config.paused = true;
        msg!("Stablecoin paused");
        Ok(())
    }
    pub fn unpause(ctx: Context<Unpause>) -> Result<()> {
        ctx.accounts.config.paused = false;
        msg!("Stablecoin unpaused");
        Ok(())
    }
}

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub admin: Pubkey,
    pub mint: Pubkey,
    pub paused: bool,
    pub bump: u8,
    pub mint_bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct MinterConfig {
    pub minter: Pubkey,
    pub max_mint_allowed: u64,
    pub total_amt_minted: u64,
    pub is_init: bool,
    pub bump: u8,
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    #[account(
        init,
        payer = admin,
        space = 8 + Config::INIT_SPACE,
        seeds = [b"config"],
        bump
    )]
    pub config: Account<'info, Config>,

    #[account(
        init,
        payer = admin,
        mint::decimals = 6,
        mint::authority = config,
        mint::freeze_authority = config,
        seeds = [b"mint"],
        bump
    )]
    pub mint: InterfaceAccount<'info, Mint>,

    // FIXED
    pub token_program: Interface<'info, TokenInterface>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ConfigureMinter<'info> {
    #[account(
        mut,
        constraint = admin.key() == config.admin @StablecoinError::Unauthorized
    )]
    pub admin: Signer<'info>,

    #[account(
        seeds = [b"config"],
        bump = config.bump
    )]
    pub config: Account<'info, Config>,

    /// CHECK: This account is simply the minter address being configured
    pub minter: UncheckedAccount<'info>,

    #[account(
        init_if_needed,
        payer = admin,
        space = 8 + MinterConfig::INIT_SPACE,
        seeds = [b"minter", minter.key().as_ref()],
        bump
    )]
    pub minter_config: Account<'info, MinterConfig>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RemoveMinter<'info> {
    #[account(
        mut,
        constraint = admin.key() == config.admin @StablecoinError::Unauthorized
    )]
    pub admin: Signer<'info>,

    #[account(
        seeds = [b"config"],
        bump = config.bump
    )]
    pub config: Account<'info, Config>,

    /// CHECK: This account is simply the minter address being removed
    pub minter: UncheckedAccount<'info>,

    #[account(
        mut,
        close = admin,
        seeds = [b"minter", minter.key().as_ref()],
        bump = minter_config.bump
    )]
    pub minter_config: Account<'info, MinterConfig>,
}

#[derive(Accounts)]
pub struct MintTokens<'info> {
    #[account(mut)]
    pub minter: Signer<'info>,

    #[account(
        seeds = [b"config"],
        bump = config.bump
    )]
    pub config: Account<'info, Config>,

    #[account(
        mut,
        seeds = [b"minter", minter.key().as_ref()],
        bump = minter_config.bump,
        constraint = minter_config.is_init @StablecoinError::NotMinter
    )]
    pub minter_config: Account<'info, MinterConfig>,

    #[account(
        mut,
        seeds = [b"mint"],
        bump = config.mint_bump
    )]
    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        init_if_needed,
        payer = minter,
        associated_token::mint = mint,
        associated_token::authority = destination_owner,
        associated_token::token_program = token_program,
    )]
    pub destination: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: The owner of the destination token account
    pub destination_owner: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token2022>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct BurnTokens<'info> {
    pub owner: Signer<'info>,

    #[account(
        seeds = [b"config"],
        bump = config.bump
    )]
    pub config: Account<'info, Config>,

    #[account(
        mut,
        seeds = [b"mint"],
        bump = config.mint_bump
    )]
    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = owner,
        associated_token::token_program = token_program,
    )]
    pub token_account: InterfaceAccount<'info, TokenAccount>,

    pub token_program: Program<'info, Token2022>,
}

#[derive(Accounts)]
pub struct Pause<'info> {
    #[account(
        constraint = admin.key() == config.admin @ StablecoinError::Unauthorized
    )]
    pub admin: Signer<'info>,

    #[account(
        mut,
        seeds = [b"config"],
        bump = config.bump
    )]
    pub config: Account<'info, Config>,
}

#[derive(Accounts)]
pub struct Unpause<'info> {
    /// Only the admin can unpause
    #[account(
        constraint = admin.key() == config.admin @ StablecoinError::Unauthorized
    )]
    pub admin: Signer<'info>,

    #[account(
        mut,
        seeds = [b"config"],
        bump = config.bump
    )]
    pub config: Account<'info, Config>,
}

#[error_code]
pub enum StablecoinError {
    #[msg("You are not authorized to perform this action")]
    Unauthorized,
    #[msg("Minting is currently paused")]
    Paused,
    #[msg("Mint amount exceeds minter's remaining allowance")]
    ExceedsAllowance,
    #[msg("Account is not an authorized minter")]
    NotMinter,
    #[msg("Arithmetic overflow")]
    Overflow,
}
