use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{self, CloseAccount, Token, TokenAccount, Transfer},
};

use crate::errors::PredictionError;
use crate::state::{market_status, order_side, Order, Market, PRICE_E6_DENOM};

fn quote_floor(fill_amount: u64, price_e6: u64) -> Result<u64> {
    let n = (fill_amount as u128)
        .checked_mul(price_e6 as u128)
        .ok_or(PredictionError::MathOverflow)?;
    Ok((n / PRICE_E6_DENOM) as u64)
}

fn quote_ceil_for_size(size: u64, price_e6: u64) -> Result<u64> {
    let n = (size as u128)
        .checked_mul(price_e6 as u128)
        .ok_or(PredictionError::MathOverflow)?;
    Ok(((n + PRICE_E6_DENOM - 1) / PRICE_E6_DENOM) as u64)
}

pub fn place_sell_order(
    ctx: Context<PlaceSellOrder>,
    order_id: u64,
    price_e6: u64,
    size: u64,
) -> Result<()> {
    require!(
        order_id == ctx.accounts.market.next_order_id,
        PredictionError::InvalidOrderId
    );
    require!(size > 0, PredictionError::ZeroSize);
    require!(
        price_e6 > 0 && price_e6 <= 1_000_000,
        PredictionError::InvalidPrice
    );
    require!(
        ctx.accounts.market.status == market_status::OPEN,
        PredictionError::MarketNotOpen
    );

    let order = &mut ctx.accounts.order;
    order.market = ctx.accounts.market.key();
    order.maker = ctx.accounts.maker.key();
    order.order_id = order_id;
    order.side = order_side::SELL_YES;
    order.price_e6 = price_e6;
    order.size_remaining = size;
    order.quote_remaining = 0;
    order.bump = ctx.bumps.order;

    ctx.accounts.market.next_order_id = ctx
        .accounts
        .market
        .next_order_id
        .checked_add(1)
        .ok_or(PredictionError::MathOverflow)?;

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.maker_yes.to_account_info(),
                to: ctx.accounts.order_yes_escrow.to_account_info(),
                authority: ctx.accounts.maker.to_account_info(),
            },
        ),
        size,
    )?;

    Ok(())
}

pub fn place_buy_order(
    ctx: Context<PlaceBuyOrder>,
    order_id: u64,
    price_e6: u64,
    size: u64,
) -> Result<()> {
    require!(
        order_id == ctx.accounts.market.next_order_id,
        PredictionError::InvalidOrderId
    );
    require!(size > 0, PredictionError::ZeroSize);
    require!(
        price_e6 > 0 && price_e6 <= 1_000_000,
        PredictionError::InvalidPrice
    );
    require!(
        ctx.accounts.market.status == market_status::OPEN,
        PredictionError::MarketNotOpen
    );

    let quote = quote_ceil_for_size(size, price_e6)?;

    let order = &mut ctx.accounts.order;
    order.market = ctx.accounts.market.key();
    order.maker = ctx.accounts.maker.key();
    order.order_id = order_id;
    order.side = order_side::BUY_YES;
    order.price_e6 = price_e6;
    order.size_remaining = size;
    order.quote_remaining = quote;
    order.bump = ctx.bumps.order;

    ctx.accounts.market.next_order_id = ctx
        .accounts
        .market
        .next_order_id
        .checked_add(1)
        .ok_or(PredictionError::MathOverflow)?;

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.maker_collateral.to_account_info(),
                to: ctx.accounts.order_collateral_escrow.to_account_info(),
                authority: ctx.accounts.maker.to_account_info(),
            },
        ),
        quote,
    )?;

    Ok(())
}

#[allow(unused_variables)]
pub fn fill_sell_order(ctx: Context<FillSellOrder>, order_id: u64, fill_amount: u64) -> Result<()> {
    require!(fill_amount > 0, PredictionError::ZeroSize);
    require!(
        ctx.accounts.market.status == market_status::OPEN,
        PredictionError::MarketNotOpen
    );
    let order = &ctx.accounts.order;
    require!(
        order.side == order_side::SELL_YES,
        PredictionError::InvalidOrderSide
    );
    require!(
        fill_amount <= order.size_remaining,
        PredictionError::Overfill
    );

    let payment = quote_floor(fill_amount, order.price_e6)?;
    require!(
        ctx.accounts.order_yes_escrow.amount >= fill_amount,
        PredictionError::InsufficientEscrow
    );

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.taker_collateral.to_account_info(),
                to: ctx.accounts.maker_collateral.to_account_info(),
                authority: ctx.accounts.taker.to_account_info(),
            },
        ),
        payment,
    )?;

    let market_key = ctx.accounts.market.key();
    let order_id = order.order_id.to_le_bytes();
    let order_seeds: &[&[u8]] = &[
        b"order",
        market_key.as_ref(),
        order_id.as_ref(),
        &[order.bump],
    ];
    let signer: &[&[&[u8]]] = &[order_seeds];

    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.order_yes_escrow.to_account_info(),
                to: ctx.accounts.taker_yes.to_account_info(),
                authority: ctx.accounts.order.to_account_info(),
            },
            signer,
        ),
        fill_amount,
    )?;

    let ord = &mut ctx.accounts.order;
    ord.size_remaining = ord
        .size_remaining
        .checked_sub(fill_amount)
        .ok_or(PredictionError::MathOverflow)?;
    Ok(())
}

#[allow(unused_variables)]
pub fn fill_buy_order(ctx: Context<FillBuyOrder>, order_id: u64, fill_amount: u64) -> Result<()> {
    require!(fill_amount > 0, PredictionError::ZeroSize);
    require!(
        ctx.accounts.market.status == market_status::OPEN,
        PredictionError::MarketNotOpen
    );
    let order = &ctx.accounts.order;
    require!(
        order.side == order_side::BUY_YES,
        PredictionError::InvalidOrderSide
    );
    require!(
        fill_amount <= order.size_remaining,
        PredictionError::Overfill
    );

    let payment = quote_floor(fill_amount, order.price_e6)?;
    require!(
        order.quote_remaining >= payment,
        PredictionError::InsufficientEscrow
    );
    require!(
        ctx.accounts.order_collateral_escrow.amount >= payment,
        PredictionError::InsufficientEscrow
    );

    let market_key = ctx.accounts.market.key();
    let order_id = order.order_id.to_le_bytes();
    let order_seeds: &[&[u8]] = &[
        b"order",
        market_key.as_ref(),
        order_id.as_ref(),
        &[order.bump],
    ];
    let signer: &[&[&[u8]]] = &[order_seeds];

    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.order_collateral_escrow.to_account_info(),
                to: ctx.accounts.taker_collateral.to_account_info(),
                authority: ctx.accounts.order.to_account_info(),
            },
            signer,
        ),
        payment,
    )?;

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.taker_yes.to_account_info(),
                to: ctx.accounts.maker_yes.to_account_info(),
                authority: ctx.accounts.taker.to_account_info(),
            },
        ),
        fill_amount,
    )?;

    let ord = &mut ctx.accounts.order;
    ord.size_remaining = ord
        .size_remaining
        .checked_sub(fill_amount)
        .ok_or(PredictionError::MathOverflow)?;
    ord.quote_remaining = ord
        .quote_remaining
        .checked_sub(payment)
        .ok_or(PredictionError::MathOverflow)?;
    Ok(())
}

#[allow(unused_variables)]
pub fn cancel_sell_order(ctx: Context<CancelSellOrder>, order_id: u64) -> Result<()> {
    require!(
        ctx.accounts.order.maker == ctx.accounts.maker.key(),
        PredictionError::Unauthorized
    );
    require!(
        ctx.accounts.order.side == order_side::SELL_YES,
        PredictionError::InvalidOrderSide
    );

    let market_key = ctx.accounts.market.key();
    let order_id = ctx.accounts.order.order_id.to_le_bytes();
    let bump = ctx.accounts.order.bump;
    let order_seeds: &[&[u8]] = &[
        b"order",
        market_key.as_ref(),
        order_id.as_ref(),
        &[bump],
    ];
    let signer: &[&[&[u8]]] = &[order_seeds];

    let escrow_amt = ctx.accounts.order_yes_escrow.amount;
    if escrow_amt > 0 {
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.order_yes_escrow.to_account_info(),
                    to: ctx.accounts.maker_yes.to_account_info(),
                    authority: ctx.accounts.order.to_account_info(),
                },
                signer,
            ),
            escrow_amt,
        )?;
    }

    token::close_account(CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        CloseAccount {
            account: ctx.accounts.order_yes_escrow.to_account_info(),
            destination: ctx.accounts.maker.to_account_info(),
            authority: ctx.accounts.order.to_account_info(),
        },
        signer,
    ))?;

    Ok(())
}

#[allow(unused_variables)]
pub fn cancel_buy_order(ctx: Context<CancelBuyOrder>, order_id: u64) -> Result<()> {
    require!(
        ctx.accounts.order.maker == ctx.accounts.maker.key(),
        PredictionError::Unauthorized
    );
    require!(
        ctx.accounts.order.side == order_side::BUY_YES,
        PredictionError::InvalidOrderSide
    );

    let market_key = ctx.accounts.market.key();
    let order_id = ctx.accounts.order.order_id.to_le_bytes();
    let bump = ctx.accounts.order.bump;
    let order_seeds: &[&[u8]] = &[
        b"order",
        market_key.as_ref(),
        order_id.as_ref(),
        &[bump],
    ];
    let signer: &[&[&[u8]]] = &[order_seeds];

    let escrow_amt = ctx.accounts.order_collateral_escrow.amount;
    if escrow_amt > 0 {
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.order_collateral_escrow.to_account_info(),
                    to: ctx.accounts.maker_collateral.to_account_info(),
                    authority: ctx.accounts.order.to_account_info(),
                },
                signer,
            ),
            escrow_amt,
        )?;
    }

    token::close_account(CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        CloseAccount {
            account: ctx.accounts.order_collateral_escrow.to_account_info(),
            destination: ctx.accounts.maker.to_account_info(),
            authority: ctx.accounts.order.to_account_info(),
        },
        signer,
    ))?;

    Ok(())
}

#[derive(Accounts)]
#[instruction(order_id: u64, price_e6: u64, size: u64)]
pub struct PlaceSellOrder<'info> {
    #[account(mut)]
    pub maker: Signer<'info>,
    #[account(
        mut,
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.status == market_status::OPEN @ PredictionError::MarketNotOpen
    )]
    pub market: Account<'info, Market>,
    #[account(
        init,
        payer = maker,
        space = 8 + Order::LEN,
        seeds = [b"order", market.key().as_ref(), &order_id.to_le_bytes()],
        bump
    )]
    pub order: Account<'info, Order>,
    #[account(mut, constraint = maker_yes.owner == maker.key(), constraint = maker_yes.mint == yes_mint.key())]
    pub maker_yes: Account<'info, TokenAccount>,
    #[account(
        init,
        payer = maker,
        associated_token::mint = yes_mint,
        associated_token::authority = order,
    )]
    pub order_yes_escrow: Account<'info, TokenAccount>,
    #[account(address = market.yes_mint)]
    pub yes_mint: Account<'info, anchor_spl::token::Mint>,
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
}

#[derive(Accounts)]
#[instruction(order_id: u64, price_e6: u64, size: u64)]
pub struct PlaceBuyOrder<'info> {
    #[account(mut)]
    pub maker: Signer<'info>,
    #[account(
        mut,
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.status == market_status::OPEN @ PredictionError::MarketNotOpen
    )]
    pub market: Account<'info, Market>,
    #[account(
        init,
        payer = maker,
        space = 8 + Order::LEN,
        seeds = [b"order", market.key().as_ref(), &order_id.to_le_bytes()],
        bump
    )]
    pub order: Account<'info, Order>,
    #[account(
        mut,
        constraint = maker_collateral.owner == maker.key(),
        constraint = maker_collateral.mint == collateral_mint.key()
    )]
    pub maker_collateral: Account<'info, TokenAccount>,
    #[account(
        init,
        payer = maker,
        associated_token::mint = collateral_mint,
        associated_token::authority = order,
    )]
    pub order_collateral_escrow: Account<'info, TokenAccount>,
    #[account(address = market.collateral_mint)]
    pub collateral_mint: Account<'info, anchor_spl::token::Mint>,
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
}

#[derive(Accounts)]
#[instruction(order_id: u64, fill_amount: u64)]
pub struct FillSellOrder<'info> {
    #[account(mut)]
    pub taker: Signer<'info>,
    #[account(
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.status == market_status::OPEN @ PredictionError::MarketNotOpen
    )]
    pub market: Account<'info, Market>,
    #[account(
        mut,
        seeds = [b"order", market.key().as_ref(), &order_id.to_le_bytes()],
        bump,
        constraint = order.market == market.key() @ PredictionError::Unauthorized,
        constraint = order.order_id == order_id @ PredictionError::InvalidOrderId
    )]
    pub order: Account<'info, Order>,
    #[account(mut, constraint = maker_collateral.owner == order.maker, constraint = maker_collateral.mint == market.collateral_mint)]
    pub maker_collateral: Account<'info, TokenAccount>,
    #[account(mut, constraint = taker_collateral.owner == taker.key(), constraint = taker_collateral.mint == market.collateral_mint)]
    pub taker_collateral: Account<'info, TokenAccount>,
    #[account(
        mut,
        constraint = order_yes_escrow.owner == order.key(),
        constraint = order_yes_escrow.mint == market.yes_mint
    )]
    pub order_yes_escrow: Account<'info, TokenAccount>,
    #[account(mut, constraint = taker_yes.owner == taker.key(), constraint = taker_yes.mint == market.yes_mint)]
    pub taker_yes: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
#[instruction(order_id: u64, fill_amount: u64)]
pub struct FillBuyOrder<'info> {
    #[account(mut)]
    pub taker: Signer<'info>,
    #[account(
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump,
        constraint = market.status == market_status::OPEN @ PredictionError::MarketNotOpen
    )]
    pub market: Account<'info, Market>,
    #[account(
        mut,
        seeds = [b"order", market.key().as_ref(), &order_id.to_le_bytes()],
        bump,
        constraint = order.market == market.key() @ PredictionError::Unauthorized,
        constraint = order.order_id == order_id @ PredictionError::InvalidOrderId
    )]
    pub order: Account<'info, Order>,
    #[account(mut, constraint = maker_yes.owner == order.maker, constraint = maker_yes.mint == market.yes_mint)]
    pub maker_yes: Account<'info, TokenAccount>,
    #[account(mut, constraint = taker_yes.owner == taker.key(), constraint = taker_yes.mint == market.yes_mint)]
    pub taker_yes: Account<'info, TokenAccount>,
    #[account(
        mut,
        constraint = order_collateral_escrow.owner == order.key(),
        constraint = order_collateral_escrow.mint == market.collateral_mint
    )]
    pub order_collateral_escrow: Account<'info, TokenAccount>,
    #[account(mut, constraint = taker_collateral.owner == taker.key(), constraint = taker_collateral.mint == market.collateral_mint)]
    pub taker_collateral: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
#[instruction(order_id: u64)]
pub struct CancelSellOrder<'info> {
    #[account(mut)]
    pub maker: Signer<'info>,
    #[account(
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump
    )]
    pub market: Account<'info, Market>,
    #[account(
        mut,
        seeds = [b"order", market.key().as_ref(), &order_id.to_le_bytes()],
        bump,
        close = maker,
        constraint = order.market == market.key() @ PredictionError::Unauthorized,
        constraint = order.order_id == order_id @ PredictionError::InvalidOrderId
    )]
    pub order: Account<'info, Order>,
    #[account(
        mut,
        constraint = order_yes_escrow.owner == order.key(),
        constraint = order_yes_escrow.mint == market.yes_mint
    )]
    pub order_yes_escrow: Account<'info, TokenAccount>,
    #[account(mut, constraint = maker_yes.owner == maker.key(), constraint = maker_yes.mint == market.yes_mint)]
    pub maker_yes: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
#[instruction(order_id: u64)]
pub struct CancelBuyOrder<'info> {
    #[account(mut)]
    pub maker: Signer<'info>,
    #[account(
        seeds = [b"market", market.creator.as_ref(), &market.market_id.to_le_bytes()],
        bump = market.bump
    )]
    pub market: Account<'info, Market>,
    #[account(
        mut,
        seeds = [b"order", market.key().as_ref(), &order_id.to_le_bytes()],
        bump,
        close = maker,
        constraint = order.market == market.key() @ PredictionError::Unauthorized,
        constraint = order.order_id == order_id @ PredictionError::InvalidOrderId
    )]
    pub order: Account<'info, Order>,
    #[account(
        mut,
        constraint = order_collateral_escrow.owner == order.key(),
        constraint = order_collateral_escrow.mint == market.collateral_mint
    )]
    pub order_collateral_escrow: Account<'info, TokenAccount>,
    #[account(
        mut,
        constraint = maker_collateral.owner == maker.key(),
        constraint = maker_collateral.mint == market.collateral_mint
    )]
    pub maker_collateral: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}
