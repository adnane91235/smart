import * as anchor from '@project-serum/anchor';
import { Connection, Keypair, PublicKey } from '@solana/web3.js';

async function main() {
  const provider = anchor.AnchorProvider.local();
  anchor.setProvider(provider);
  console.log('Anchor provider set.');
}

main();
