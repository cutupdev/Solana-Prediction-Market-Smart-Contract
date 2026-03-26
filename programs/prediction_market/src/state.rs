use anchor_lang::prelude::*;

/// Micro-USDC (or collateral base units) per 1.0 outcome token (1e6 base units).
/// Example: `price_e6 = 650_000` → $0.65 per YES token if collateral has 6 decimals.
pub const PRICE_E6_DENOM: u128 = 1_000_000;

#[account]
pub struct Market {
    pub creator: Pubkey,
    pub authority: Pubkey,
    pub market_id: u64,
    pub collateral_mint: Pubkey,
    pub yes_mint: Pubkey,
    pub no_mint: Pubkey,
    pub vault: Pubkey,
    /// 0 = Open, 1 = Yes, 2 = No, 3 = Invalid
    pub status: u8,
    pub next_order_id: u64,
    pub bump: u8,
}

impl Market {
    pub const LEN: usize = 32 + 32 + 8 + 32 * 4 + 1 + 8 + 1;
}

pub mod market_status {
    pub const OPEN: u8 = 0;
    pub const YES: u8 = 1;
    pub const NO: u8 = 2;
    pub const INVALID: u8 = 3;
}

#[account]
pub struct Order {
    pub market: Pubkey,
    pub maker: Pubkey,
    pub order_id: u64,
    /// 0 = sell YES, 1 = buy YES
    pub side: u8,
    pub price_e6: u64,
    pub size_remaining: u64,
    /// Buy YES only: collateral (atomic) reserved for the remaining size.
    pub quote_remaining: u64,
    pub bump: u8,
}

impl Order {
    pub const LEN: usize = 32 + 32 + 8 + 1 + 8 + 8 + 8 + 1;
}

pub mod order_side {
    pub const SELL_YES: u8 = 0;
    pub const BUY_YES: u8 = 1;
}
