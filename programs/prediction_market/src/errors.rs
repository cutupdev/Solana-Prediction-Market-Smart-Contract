use anchor_lang::prelude::*;

#[error_code]
pub enum PredictionError {
    #[msg("Market is not open for this action")]
    MarketNotOpen,
    #[msg("Merge only allowed when market is open or invalid")]
    MergeNotAllowed,
    #[msg("Invalid market status for redemption")]
    InvalidRedeemStatus,
    #[msg("Order id does not match market cursor")]
    InvalidOrderId,
    #[msg("Order side is invalid")]
    InvalidOrderSide,
    #[msg("Price must be in (0, 1_000_000] micro collateral per 1.0 YES")]
    InvalidPrice,
    #[msg("Size must be non-zero")]
    ZeroSize,
    #[msg("Fill amount exceeds remaining size")]
    Overfill,
    #[msg("Insufficient escrow for this fill")]
    InsufficientEscrow,
    #[msg("Unauthorized")]
    Unauthorized,
    #[msg("Math overflow")]
    MathOverflow,
    #[msg("Invalid resolution outcome")]
    InvalidResolution,
}
