#![allow(unexpected_cfgs)]

use anchor_lang::prelude::*;

pub mod errors;
pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("DaNk3ALndVvtZJT6Nv2KQEnhdToTqtnGHypucEEW8dxn");

#[program]
pub mod prediction_market {
    use super::*;

    pub fn create_market(ctx: Context<CreateMarket>, market_id: u64) -> Result<()> {
        instructions::create_market::handler(ctx, market_id)
    }

    pub fn split(ctx: Context<Split>, amount: u64) -> Result<()> {
        instructions::ctf::split(ctx, amount)
    }

    pub fn merge(ctx: Context<Merge>, amount: u64) -> Result<()> {
        instructions::ctf::merge(ctx, amount)
    }

    pub fn place_sell_order(
        ctx: Context<PlaceSellOrder>,
        order_id: u64,
        price_e6: u64,
        size: u64,
    ) -> Result<()> {
        instructions::orderbook::place_sell_order(ctx, order_id, price_e6, size)
    }

    pub fn place_buy_order(
        ctx: Context<PlaceBuyOrder>,
        order_id: u64,
        price_e6: u64,
        size: u64,
    ) -> Result<()> {
        instructions::orderbook::place_buy_order(ctx, order_id, price_e6, size)
    }

    pub fn fill_sell_order(
        ctx: Context<FillSellOrder>,
        order_id: u64,
        fill_amount: u64,
    ) -> Result<()> {
        instructions::orderbook::fill_sell_order(ctx, order_id, fill_amount)
    }

    pub fn fill_buy_order(
        ctx: Context<FillBuyOrder>,
        order_id: u64,
        fill_amount: u64,
    ) -> Result<()> {
        instructions::orderbook::fill_buy_order(ctx, order_id, fill_amount)
    }

    pub fn cancel_sell_order(ctx: Context<CancelSellOrder>, order_id: u64) -> Result<()> {
        instructions::orderbook::cancel_sell_order(ctx, order_id)
    }

    pub fn cancel_buy_order(ctx: Context<CancelBuyOrder>, order_id: u64) -> Result<()> {
        instructions::orderbook::cancel_buy_order(ctx, order_id)
    }

    pub fn set_market_authority(
        ctx: Context<SetMarketAuthority>,
        new_authority: Pubkey,
    ) -> Result<()> {
        instructions::settlement::set_market_authority(ctx, new_authority)
    }

    pub fn resolve_market(ctx: Context<ResolveMarket>, outcome: u8) -> Result<()> {
        instructions::settlement::resolve_market(ctx, outcome)
    }

    pub fn redeem_winning(ctx: Context<RedeemWinning>, amount: u64) -> Result<()> {
        instructions::settlement::redeem_winning(ctx, amount)
    }
}
