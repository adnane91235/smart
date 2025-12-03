import * as anchor from '@project-serum/anchor';
import { Keypair, PublicKey } from '@solana/web3.js';

async function buyShares() {
  const provider = anchor.AnchorProvider.local();
  anchor.setProvider(provider);
  const program = anchor.workspace['prediction_market'] as anchor.Program;

  const buyer = provider.wallet.publicKey;

  // Replace these with actual accounts
  const eventPubkey = new PublicKey('ReplaceEventPubkey1111111111111111111111111');
  const factoryPubkey = new PublicKey('ReplaceFactoryPubkey111111111111111111111111');
  const buyerTokenAccount = new PublicKey('ReplaceBuyerTokenAccount1111111111111111111');
  const eventTreasury = new PublicKey('ReplaceEventTreasury111111111111111111111111');
  const yesMint = new PublicKey('ReplaceYesMint11111111111111111111111111111111');
  const noMint = new PublicKey('ReplaceNoMint1111111111111111111111111111111111');
  const eventAuthority = new PublicKey('ReplaceEventAuthority11111111111111111111');
  const buyerYesTokenAccount = new PublicKey('ReplaceBuyerYesTokenAcc111111111111111111');
  const buyerNoTokenAccount = new PublicKey('ReplaceBuyerNoTokenAcc11111111111111111111');

  const amount = new anchor.BN(1000000); // 1 USDC (6 decimals)

  const tx = await program.rpc.buyShares(amount, {
    accounts: {
      event: eventPubkey,
      factory: factoryPubkey,
      buyer: buyer,
      buyerTokenAccount: buyerTokenAccount,
      eventTreasury: eventTreasury,
      yesMint: yesMint,
      noMint: noMint,
      eventAuthority: eventAuthority,
      buyerYesTokenAccount: buyerYesTokenAccount,
      buyerNoTokenAccount: buyerNoTokenAccount,
      position: anchor.web3.Keypair.generate().publicKey, // PDA will be init if needed by program
      tokenProgram: anchor.utils.token.TOKEN_PROGRAM_ID,
      systemProgram: anchor.web3.SystemProgram.programId,
      rent: anchor.web3.SYSVAR_RENT_PUBKEY,
    },
    signers: [],
  });

  console.log('buyShares tx:', tx);
}

buyShares().catch(console.error);
