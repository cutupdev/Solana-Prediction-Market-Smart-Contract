# Solana prediction market (Polymarket-style)

Anchor program that implements a **binary prediction market** with:

- **Conditional token pair (CTF)** — deposit collateral to **split** into 1 YES + 1 NO per atomic unit; **merge** burns a pair and returns collateral from the market vault.
- **Collateral vault** — backs splits and winner **redeem** payouts.
- **Limit orderbook (YES-only book)** — **sell YES** orders escrow outcome tokens; **buy YES** orders escrow collateral. Anyone can **fill** against resting liquidity (similar to an operator-submitted match in a CLOB).
- **Settlement** — `authority` resolves to **Yes**, **No**, or **Invalid**; winners **redeem** 1 collateral unit per winning outcome token. **Invalid** is intended to be exited via **merge** (both sides), not via this redeem path.

This is an **educational / protocol skeleton**, not a production Polymarket clone: there is no off-chain indexer, no unified USDC bridge, no neg-risk / multi-outcome routing, and no automatic cancellation of open orders at resolution.

## Tooling

- [Anchor](https://www.anchor-lang.com/) `0.30.1`
- Rust + Solana CLI + Node 18+ (for tests)

## Quick start

```bash
# Install deps (from repo root)
npm install

# Build program + IDL (requires Solana/Anchor toolchain)
anchor build

# Run local validator + tests
anchor test
```

### Program keypair / program id

The repo includes `target/deploy/prediction_market-keypair.json` aligned with `declare_id!` in `programs/prediction_market/src/lib.rs` and `[programs.localnet]` in `Anchor.toml`. For your own deployment, generate a fresh keypair and run:

```bash
anchor keys sync
```

## Environment variables

See [`.env.example`](./.env.example). Anchor normally reads `Anchor.toml` and `ANCHOR_WALLET`; the `.env` file is optional for custom scripts.

## Instructions (high level)

| Instruction          | Role |
|---------------------|------|
| `create_market`     | Create market vault + YES/NO mints (mint authority = CTF PDA). `authority` (resolver) is set to the creator. |
| `set_market_authority` | Current `authority` signer rotates the resolver/oracle pubkey (e.g. hand off to a multisig). |
| `split` / `merge`   | Mint or burn complete sets against the vault. |
| `place_sell_order`  | Escrow YES into an order PDA ATA. |
| `place_buy_order`   | Escrow collateral (ceiling-priced) for the bid. |
| `fill_sell_order`   | Taker pays collateral (floor at price) to maker; YES moves from order escrow to taker. |
| `fill_buy_order`    | Taker sells YES; collateral flows from order escrow to taker. |
| `cancel_sell_order` / `cancel_buy_order` | Maker reclaims remainder and closes the order + escrow ATA. |
| `resolve_market`    | `authority` sets outcome (Yes / No / Invalid). |
| `redeem_winning`    | After Yes/No resolution, burn winning tokens for 1:1 collateral from the vault. |

### Pricing

`price_e6` is **micro-collateral per 1.0 YES token** (1e6 base units), capped at `1_000_000` ($1.00 per full token when collateral has 6 decimals). Fills use **floor** payout math; buy placement uses **ceiling** collateral reservation to avoid under-collateralization.

## Project layout

```
programs/prediction_market/src/
  lib.rs                 # #[program] entrypoints
  state.rs               # Market, Order, constants
  errors.rs
  instructions/
    create_market.rs
    ctf.rs               # split, merge
    orderbook.rs         # place / fill / cancel
    settlement.rs        # resolve, redeem
tests/
  prediction_market.ts   # Mocha + Anchor client tests
```

## Security / limitations

- **Trusted resolver** — `authority` can resolve arbitrarily; use multisig / timelock / oracle bridge in production.
- **Open orders after resolve** — the program does not auto-cancel or slash resting orders; integrate a keeper or freeze trading at resolution in a future version.
- **Rounding / dust** — CLOB math uses integer floors/ceilings; monitor dust and fee policy for production.
- **NO book** — only YES is quoted; complementary NO exposure is still obtained via split/merge and portfolio logic off-chain.
- **Key hygiene** — never commit real wallets or mainnet program keys; rotate any credential that was ever pasted into a config file.

## References

- Polymarket / CTF-style complete sets and binary markets.
- [Anchor](https://www.anchor-lang.com/), [Solana Cookbook](https://solanacookbook.com/).

## Contact Information
- Telegram: https://t.me/DevCutup
- Twitter: https://x.com/devcutup
