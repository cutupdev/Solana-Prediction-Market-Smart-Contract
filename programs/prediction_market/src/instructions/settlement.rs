use anchor_lang::prelude::*;
use anchor_spl::token::{self, Burn, Token, TokenAccount, Transfer};

use crate::errors::PredictionError;
use crate::state::{market_status, Market};

pub fn set_market_authority(ctx: Context<SetMarketAuthority>, new_authority: Pubkey) -> Result<()> {
    ctx.accounts.market.authority = new_authority;
    Ok(())
}

pub fn resolve_market(ctx: Context<ResolveMarket>, outcome: u8) -> Result<()> {
    require!(
        outcome == market_status::YES
            || outcome == market_status::NO
            || outcome == market_status::INVALID,
        PredictionError::InvalidResolution
    );
    let m = &mut ctx.accounts.market;
    require!(m.status == market_status::OPEN, PredictionError::MarketNotOpen);
    require!(
        ctx.accounts.authority.key() == m.authority,
        PredictionError::Unauthorized
    );
    m.status = outcome;
    Ok(())
}

pub fn redeem_winning(ctx: Context<RedeemWinning>, amount: u64) -> Result<()> {
    require!(amount > 0, PredictionError::ZeroSize);
    let status = ctx.accounts.market.status;
    require!(
        status == market_status::YES || status == market_status::NO,
        PredictionError::InvalidRedeemStatus
    );

    if status == market_status::YES {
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
    } else {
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
    }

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
pub struct SetMarketAuthority<'info> {
    pub current_authority: Signer<'info>,
    #[account(
        mut,
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.authority == current_authority.key() @ PredictionError::Unauthorized
    )]
    pub market: Account<'info, Market>,
}

#[derive(Accounts)]
pub struct ResolveMarket<'info> {
    pub authority: Signer<'info>,
    #[account(
        mut,
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.authority == authority.key() @ PredictionError::Unauthorized
    )]
    pub market: Account<'info, Market>,
}

#[derive(Accounts)]
pub struct RedeemWinning<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(
        mut,
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump
    )]
    pub market: Account<'info, Market>,
    #[account(mut, constraint = vault.key() == market.vault)]
    pub vault: Account<'info, TokenAccount>,
    #[account(mut, constraint = user_collateral.owner == user.key(), constraint = user_collateral.mint == market.collateral_mint)]
    pub user_collateral: Account<'info, TokenAccount>,
    #[account(mut, constraint = user_yes.owner == user.key(), constraint = user_yes.mint == market.yes_mint)]
    pub user_yes: Account<'info, TokenAccount>,
    #[account(mut, constraint = user_no.owner == user.key(), constraint = user_no.mint == market.no_mint)]
    pub user_no: Account<'info, TokenAccount>,
    #[account(mut, constraint = yes_mint.key() == market.yes_mint)]
    pub yes_mint: Account<'info, anchor_spl::token::Mint>,
    #[account(mut, constraint = no_mint.key() == market.no_mint)]
    pub no_mint: Account<'info, anchor_spl::token::Mint>,
    pub token_program: Program<'info, Token>,
}
