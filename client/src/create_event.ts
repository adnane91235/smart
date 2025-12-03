import * as anchor from '@project-serum/anchor';
import { Keypair, PublicKey, SystemProgram } from '@solana/web3.js';

async function createEvent() {
  const provider = anchor.AnchorProvider.local();
  anchor.setProvider(provider);
  const program = anchor.workspace['prediction_market'] as anchor.Program;

  const creator = provider.wallet.publicKey;

  // Replace with actual factory account pubkey after initialize_factory
  const factoryPubkey = new PublicKey('ReplaceFactoryPubkey111111111111111111111111');

  // Example: create a new event account keypair
  const eventKeypair = Keypair.generate();

  // Example resolver multisig account (must be initialized separately)
  const resolverMultisig = Keypair.generate();

  // Mints for yes/no: provide new Keypairs for mint accounts (program will initialize them)
  const yesMint = Keypair.generate();
  const noMint = Keypair.generate();

  // lmsr_b_scaled: b parameter scaled by 1e6. Example: b = 100 -> 100_000_000
  const lmsr_b_scaled = new anchor.BN(100 * 1_000_000);

  const tx = await program.rpc.createEvent(
    'Example event metadata',
    new anchor.BN(Math.floor(Date.now() / 1000) + 60 * 60 * 24), // resolution_time: 24h from now
    200, // fee_bps = 2.00%
    new anchor.BN(60 * 60 * 24), // dispute_period seconds (24h)
    new anchor.BN(100 * 1_000_000), // lmsr_b_scaled
    {
      accounts: {
        factory: factoryPubkey,
        event: eventKeypair.publicKey,
        creator: creator,
        resolverMultisig: resolverMultisig.publicKey,
        yesMint: yesMint.publicKey,
        noMint: noMint.publicKey,
        systemProgram: SystemProgram.programId,
        tokenProgram: anchor.utils.token.TOKEN_PROGRAM_ID,
        rent: anchor.web3.SYSVAR_RENT_PUBKEY,
      },
      signers: [eventKeypair, yesMint, noMint],
    }
  );

  console.log('createEvent tx:', tx);
}

createEvent().catch(console.error);
