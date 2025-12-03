# Prediction Market (Solana, Anchor)

This repository is a scaffold for a Solana-based prediction market using Anchor.
It aims to implement a Polymarket-like platform with:

- Event factory and template system
- Binary/categorical/scalar events
- LMSR Automated Market Maker
- USDC (SPL) collateral
- Multisig & oracle resolution
- Reputation system and club governance

This scaffold contains initial program skeleton, client and tests. Next steps:

1. Implement LMSR math with fixed-point arithmetic on-chain (critical).
2. Implement outcome token mints and SPL token minting logic.
3. Add multisig resolution account and Lava oracle integration.
4. Add extensive tests and audits before mainnet deployment.

IMPORTANT: You requested mainnet deployment. Do NOT deploy to mainnet without audits, thorough tests and a funded safety review.

Build & test (local):

1. Install Anchor (follow Anchor docs): https://book.anchor-lang.com/
2. Build program:

```bash
anchor build
```

3. Run tests (configure cluster in `Anchor.toml`):

```bash
anchor test --skip-deploy
```

Deployment to mainnet (outline):

1. Ensure security audit completed.
2. Fund the deployer wallet and set `Anchor.toml` provider wallet.
3. `anchor deploy --provider.cluster mainnet`

