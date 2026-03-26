use anchor_lang::prelude::*;
use anchor_spl::token::{self, Burn, MintTo, Token, TokenAccount, Transfer};

use crate::errors::PredictionError;
use crate::state::market_status;
use crate::state::Market;

/// Lock collateral in the market vault and mint a complete set: 1 YES + 1 NO per unit.
pub fn split(ctx: Context<Split>, amount: u64) -> Result<()> {
    require!(amount > 0, PredictionError::ZeroSize);
    require!(
        ctx.accounts.market.status == market_status::OPEN,
        PredictionError::MarketNotOpen
    );

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.user_collateral.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
    )?;

    let market_key = ctx.accounts.market.key();

    let ctf_seeds: &[&[u8]] = &[
        b"ctf",
        market_key.as_ref(),
        &[ctx.bumps.ctf_authority],
    ];
    let ctf_signer: &[&[&[u8]]] = &[ctf_seeds];

    token::mint_to(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            MintTo {
                mint: ctx.accounts.yes_mint.to_account_info(),
                to: ctx.accounts.user_yes.to_account_info(),
                authority: ctx.accounts.ctf_authority.to_account_info(),
            },
            ctf_signer,
        ),
        amount,
    )?;

    token::mint_to(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            MintTo {
                mint: ctx.accounts.no_mint.to_account_info(),
                to: ctx.accounts.user_no.to_account_info(),
                authority: ctx.accounts.ctf_authority.to_account_info(),
            },
            ctf_signer,
        ),
        amount,
    )?;

    Ok(())
}

/// Burn a complete set and withdraw collateral from the vault.
pub fn merge(ctx: Context<Merge>, amount: u64) -> Result<()> {
    require!(amount > 0, PredictionError::ZeroSize);
    require!(
        ctx.accounts.market.status == market_status::OPEN
            || ctx.accounts.market.status == market_status::INVALID,
        PredictionError::MergeNotAllowed
    );

    token::burn(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Burn {
                mint: ctx.accounts.yes_mint.to_account_info(),
                from: ctx.accounts.user_yes.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
    )?;

    token::burn(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Burn {
                mint: ctx.accounts.no_mint.to_account_info(),
                from: ctx.accounts.user_no.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
    )?;

    let bump = ctx.accounts.market.bump;
    let creator = ctx.accounts.market.creator;
    let market_id = ctx.accounts.market.market_id.to_le_bytes();
    let market_seeds: &[&[u8]] = &[
        b"market",
        creator.as_ref(),
        market_id.as_ref(),
        &[bump],
    ];
    let market_signer: &[&[&[u8]]] = &[market_seeds];

    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.vault.to_account_info(),
                to: ctx.accounts.user_collateral.to_account_info(),
                authority: ctx.accounts.market.to_account_info(),
            },
            market_signer,
        ),
        amount,
    )?;

    Ok(())
}

#[derive(Accounts)]
pub struct Split<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(
        mut,
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.status == market_status::OPEN @ PredictionError::MarketNotOpen
    )]
    pub market: Account<'info, Market>,
    #[account(mut, constraint = user_collateral.owner == user.key(), constraint = user_collateral.mint == market.collateral_mint)]
    pub user_collateral: Account<'info, TokenAccount>,
    #[account(mut, constraint = vault.key() == market.vault, constraint = vault.owner == market.key())]
    pub vault: Account<'info, TokenAccount>,
    #[account(mut, constraint = yes_mint.key() == market.yes_mint)]
    pub yes_mint: Account<'info, anchor_spl::token::Mint>,
    #[account(mut, constraint = no_mint.key() == market.no_mint)]
    pub no_mint: Account<'info, anchor_spl::token::Mint>,
    #[account(mut, constraint = user_yes.owner == user.key(), constraint = user_yes.mint == yes_mint.key())]
    pub user_yes: Account<'info, TokenAccount>,
    #[account(mut, constraint = user_no.owner == user.key(), constraint = user_no.mint == no_mint.key())]
    pub user_no: Account<'info, TokenAccount>,
    /// CHECK: CTF PDA (mint authority).
    #[account(seeds = [b"ctf", market.key().as_ref()], bump)]
    pub ctf_authority: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct Merge<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(
        mut,
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump
    )]
    pub market: Account<'info, Market>,
    #[account(mut, constraint = user_collateral.owner == user.key(), constraint = user_collateral.mint == market.collateral_mint)]
    pub user_collateral: Account<'info, TokenAccount>,
    #[account(mut, constraint = vault.key() == market.vault, constraint = vault.owner == market.key())]
    pub vault: Account<'info, TokenAccount>,
    #[account(mut, constraint = yes_mint.key() == market.yes_mint)]
    pub yes_mint: Account<'info, anchor_spl::token::Mint>,
    #[account(mut, constraint = no_mint.key() == market.no_mint)]
    pub no_mint: Account<'info, anchor_spl::token::Mint>,
    #[account(mut, constraint = user_yes.owner == user.key(), constraint = user_yes.mint == yes_mint.key())]
    pub user_yes: Account<'info, TokenAccount>,
    #[account(mut, constraint = user_no.owner == user.key(), constraint = user_no.mint == no_mint.key())]
    pub user_no: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}
