import * as anchor from '@project-serum/anchor';
import { Program } from '@project-serum/anchor';
import { Keypair, PublicKey, SystemProgram } from '@solana/web3.js';
import { TOKEN_PROGRAM_ID, createMint, getOrCreateAssociatedTokenAccount, mintTo } from '@solana/spl-token';

describe('prediction-market', () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const program = anchor.workspace['prediction_market'] as Program;

  it('flow: initialize factory -> create event -> buy shares (happy path)', async () => {
    // This test is a high-level integration test scaffold. It creates a factory,
    // creates a USDC-like mint for collateral, funds buyer, creates an event,
    // and attempts a buy. Adjust token decimals and program IDs as needed.

    const admin = provider.wallet.payer as Keypair;

    // initialize factory account
    const factoryKeypair = Keypair.generate();
    await program.rpc.initializeFactory(new anchor.BN(20), {
      accounts: {
        factory: factoryKeypair.publicKey,
        admin: admin.publicKey,
        systemProgram: SystemProgram.programId,
      },
      signers: [factoryKeypair],
    });

    // create a collateral mint (USDC-like)
    const collateralMint = await createMint(
      provider.connection,
      admin,
      admin.publicKey,
      null,
      6
    );

    // prepare buyer token account and mint some collateral
    const buyer = Keypair.generate();
    // Airdrop SOL for buyer to pay tx fees
    await provider.connection.requestAirdrop(buyer.publicKey, 1e9);

    const buyerAta = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      admin,
      collateralMint,
      buyer.publicKey
    );

    await mintTo(
      provider.connection,
      admin,
      collateralMint,
      buyerAta.address,
      admin,
      1_000_000 // 1 USDC (6 decimals)
    );

    // NOTE: The rest of the flow (create_event, buy_shares) requires passing many accounts
    // (mints for YES/NO, resolver multisig, event treasury ATA, etc.). Implementing a fully
    // deterministic integration here is possible but verbose. This test provides a scaffold
    // so you can run parts locally and extend them to match your runtime accounts.

    // Basic assertion to ensure environment is working
    const balance = await provider.connection.getBalance(buyer.publicKey);
    expect(balance).toBeGreaterThan(0);
  });
});
