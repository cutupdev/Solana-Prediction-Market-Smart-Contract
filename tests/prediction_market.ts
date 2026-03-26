import * as anchor from "@coral-xyz/anchor";
import { Program, BN } from "@coral-xyz/anchor";
import { PublicKey, SystemProgram, LAMPORTS_PER_SOL } from "@solana/web3.js";
import {
  TOKEN_PROGRAM_ID,
  ASSOCIATED_TOKEN_PROGRAM_ID,
  createMint,
  getAssociatedTokenAddressSync,
  getOrCreateAssociatedTokenAccount,
  mintTo,
  getAccount,
} from "@solana/spl-token";
import { expect } from "chai";

describe("prediction_market", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.PredictionMarket as Program;
  if (!program) {
    throw new Error(
      "anchor.workspace.PredictionMarket is missing. Run `anchor build` first so the workspace is populated."
    );
  }

  const wallet = provider.wallet as anchor.Wallet;
  const payer = wallet.payer;

  let collateralMint: PublicKey;
  const marketId = new BN(0);
  let marketPda: PublicKey;
  let ctfAuthority: PublicKey;
  let yesMint: PublicKey;
  let noMint: PublicKey;
  let vault: PublicKey;
  let creatorCollateral: PublicKey;
  let creatorYes: PublicKey;
  let creatorNo: PublicKey;

  const marketStatus = { yes: 1 as const };

  before(async () => {
    collateralMint = await createMint(
      provider.connection,
      payer,
      wallet.publicKey,
      null,
      6
    );

    [marketPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("market"),
        wallet.publicKey.toBuffer(),
        marketId.toArrayLike(Buffer, "le", 8),
      ],
      program.programId
    );

    [ctfAuthority] = PublicKey.findProgramAddressSync(
      [Buffer.from("ctf"), marketPda.toBuffer()],
      program.programId
    );

    yesMint = PublicKey.findProgramAddressSync(
      [Buffer.from("yes_mint"), marketPda.toBuffer()],
      program.programId
    )[0];
    noMint = PublicKey.findProgramAddressSync(
      [Buffer.from("no_mint"), marketPda.toBuffer()],
      program.programId
    )[0];

    vault = getAssociatedTokenAddressSync(collateralMint, marketPda, true);

    await program.methods
      .createMarket(marketId)
      .accounts({
        creator: wallet.publicKey,
        collateralMint,
        market: marketPda,
        ctfAuthority,
        yesMint,
        noMint,
        vault,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        rent: anchor.web3.SYSVAR_RENT_PUBKEY,
      })
      .rpc();

    const cAta = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      payer,
      collateralMint,
      wallet.publicKey
    );
    creatorCollateral = cAta.address;

    const yAta = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      payer,
      yesMint,
      wallet.publicKey
    );
    creatorYes = yAta.address;

    const nAta = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      payer,
      noMint,
      wallet.publicKey
    );
    creatorNo = nAta.address;
  });

  it("mints YES/NO pair on split", async () => {
    const amount = new BN(1_000_000);
    await mintTo(
      provider.connection,
      payer,
      collateralMint,
      creatorCollateral,
      wallet.publicKey,
      BigInt(amount.toString())
    );

    await program.methods
      .split(amount)
      .accounts({
        user: wallet.publicKey,
        market: marketPda,
        userCollateral: creatorCollateral,
        vault,
        yesMint,
        noMint,
        userYes: creatorYes,
        userNo: creatorNo,
        ctfAuthority,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();

    const y = await getAccount(provider.connection, creatorYes);
    const n = await getAccount(provider.connection, creatorNo);
    expect(Number(y.amount)).to.eq(amount.toNumber());
    expect(Number(n.amount)).to.eq(amount.toNumber());
  });

  it("merges complete set back to collateral", async () => {
    const half = new BN(500_000);
    await program.methods
      .merge(half)
      .accounts({
        user: wallet.publicKey,
        market: marketPda,
        userCollateral: creatorCollateral,
        vault,
        yesMint,
        noMint,
        userYes: creatorYes,
        userNo: creatorNo,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();

    const y = await getAccount(provider.connection, creatorYes);
    expect(Number(y.amount)).to.eq(500_000);
  });

  it("fills a YES sell order, resolves, and redeems", async () => {
    const taker = anchor.web3.Keypair.generate();
    const sig = await provider.connection.requestAirdrop(
      taker.publicKey,
      2 * LAMPORTS_PER_SOL
    );
    await provider.connection.confirmTransaction(sig, "confirmed");

    const takerCollateral = (
      await getOrCreateAssociatedTokenAccount(
        provider.connection,
        payer,
        collateralMint,
        taker.publicKey
      )
    ).address;
    const takerYes = (
      await getOrCreateAssociatedTokenAccount(
        provider.connection,
        payer,
        yesMint,
        taker.publicKey
      )
    ).address;

    await mintTo(
      provider.connection,
      payer,
      collateralMint,
      takerCollateral,
      wallet.publicKey,
      2_000_000n
    );

    const sellSize = new BN(200_000);
    const priceE6 = new BN(400_000);
    const orderId = new BN(0);

    const orderPda = PublicKey.findProgramAddressSync(
      [
        Buffer.from("order"),
        marketPda.toBuffer(),
        orderId.toArrayLike(Buffer, "le", 8),
      ],
      program.programId
    )[0];

    const orderYesEscrow = getAssociatedTokenAddressSync(
      yesMint,
      orderPda,
      true
    );

    await program.methods
      .placeSellOrder(orderId, priceE6, sellSize)
      .accounts({
        maker: wallet.publicKey,
        market: marketPda,
        order: orderPda,
        makerYes: creatorYes,
        orderYesEscrow,
        yesMint,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
      })
      .rpc();

    await program.methods
      .fillSellOrder(orderId, sellSize)
      .accounts({
        taker: taker.publicKey,
        market: marketPda,
        order: orderPda,
        makerCollateral: creatorCollateral,
        takerCollateral,
        orderYesEscrow,
        takerYes,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .signers([taker])
      .rpc();

    await program.methods
      .resolveMarket(marketStatus.yes)
      .accounts({
        authority: wallet.publicKey,
        market: marketPda,
      })
      .rpc();

    const redeemAmt = new BN(300_000);
    await program.methods
      .redeemWinning(redeemAmt)
      .accounts({
        user: wallet.publicKey,
        market: marketPda,
        vault,
        userCollateral: creatorCollateral,
        userYes: creatorYes,
        userNo: creatorNo,
        yesMint,
        noMint,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();

    const y = await getAccount(provider.connection, creatorYes);
    expect(Number(y.amount)).to.eq(0);
  });

  it("fills a YES buy order on a second market (separate market PDA)", async () => {
    const m1 = new BN(1);
    const [market1Pda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("market"),
        wallet.publicKey.toBuffer(),
        m1.toArrayLike(Buffer, "le", 8),
      ],
      program.programId
    );
    const [ctf1] = PublicKey.findProgramAddressSync(
      [Buffer.from("ctf"), market1Pda.toBuffer()],
      program.programId
    );
    const yes1 = PublicKey.findProgramAddressSync(
      [Buffer.from("yes_mint"), market1Pda.toBuffer()],
      program.programId
    )[0];
    const no1 = PublicKey.findProgramAddressSync(
      [Buffer.from("no_mint"), market1Pda.toBuffer()],
      program.programId
    )[0];
    const vault1 = getAssociatedTokenAddressSync(
      collateralMint,
      market1Pda,
      true
    );

    await program.methods
      .createMarket(m1)
      .accounts({
        creator: wallet.publicKey,
        collateralMint,
        market: market1Pda,
        ctfAuthority: ctf1,
        yesMint: yes1,
        noMint: no1,
        vault: vault1,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        rent: anchor.web3.SYSVAR_RENT_PUBKEY,
      })
      .rpc();

    const m1Collateral = (
      await getOrCreateAssociatedTokenAccount(
        provider.connection,
        payer,
        collateralMint,
        wallet.publicKey
      )
    ).address;
    const m1Yes = (
      await getOrCreateAssociatedTokenAccount(
        provider.connection,
        payer,
        yes1,
        wallet.publicKey
      )
    ).address;
    const m1No = (
      await getOrCreateAssociatedTokenAccount(
        provider.connection,
        payer,
        no1,
        wallet.publicKey
      )
    ).address;

    await mintTo(
      provider.connection,
      payer,
      collateralMint,
      m1Collateral,
      wallet.publicKey,
      BigInt(5_000_000)
    );

    const splitAmt = new BN(2_000_000);
    await program.methods
      .split(splitAmt)
      .accounts({
        user: wallet.publicKey,
        market: market1Pda,
        userCollateral: m1Collateral,
        vault: vault1,
        yesMint: yes1,
        noMint: no1,
        userYes: m1Yes,
        userNo: m1No,
        ctfAuthority: ctf1,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();

    const buyer = anchor.web3.Keypair.generate();
    const airdropSig = await provider.connection.requestAirdrop(
      buyer.publicKey,
      2 * LAMPORTS_PER_SOL
    );
    await provider.connection.confirmTransaction(airdropSig, "confirmed");

    const buyerCollateral = (
      await getOrCreateAssociatedTokenAccount(
        provider.connection,
        payer,
        collateralMint,
        buyer.publicKey
      )
    ).address;
    const buyerYes = (
      await getOrCreateAssociatedTokenAccount(
        provider.connection,
        payer,
        yes1,
        buyer.publicKey
      )
    ).address;

    await mintTo(
      provider.connection,
      payer,
      collateralMint,
      buyerCollateral,
      wallet.publicKey,
      BigInt(1_000_000)
    );

    const orderId = new BN(0);
    const orderPda = PublicKey.findProgramAddressSync(
      [
        Buffer.from("order"),
        market1Pda.toBuffer(),
        orderId.toArrayLike(Buffer, "le", 8),
      ],
      program.programId
    )[0];
    const orderCollateralEscrow = getAssociatedTokenAddressSync(
      collateralMint,
      orderPda,
      true
    );

    const buySize = new BN(100_000);
    const buyPriceE6 = new BN(500_000);

    await program.methods
      .placeBuyOrder(orderId, buyPriceE6, buySize)
      .accounts({
        maker: buyer.publicKey,
        market: market1Pda,
        order: orderPda,
        makerCollateral: buyerCollateral,
        orderCollateralEscrow,
        collateralMint,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
      })
      .signers([buyer])
      .rpc();

    await program.methods
      .fillBuyOrder(orderId, buySize)
      .accounts({
        taker: wallet.publicKey,
        market: market1Pda,
        order: orderPda,
        makerYes: buyerYes,
        takerYes: m1Yes,
        orderCollateralEscrow,
        takerCollateral: m1Collateral,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();

    const buyerYesAcct = await getAccount(provider.connection, buyerYes);
    expect(Number(buyerYesAcct.amount)).to.eq(buySize.toNumber());
  });
});
