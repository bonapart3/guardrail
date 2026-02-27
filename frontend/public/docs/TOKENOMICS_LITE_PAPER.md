# GuardRail Tokenomics & Utility 1-Pager

**Token Ticker:** `$GUARD`
**Max Supply:** 1,000,000,000 (1 Billion)
**Target Initial FDV:** $20M - $30M (Standard for infrastructure pre-seed/seed stage)

## 1. What is GuardRail?

GuardRail is a cross-chain (Solana + EVM) policy engine that orchestrates and secures AI agents dealing with real funds. It acts as an autonomous middleware layer, applying mathematically verifiable, trust-minimized on-chain constraints to prevent rogue agent behavior, out-of-bounds trading, and unauthorized logic execution.

## 2. Token Utility (Why hold $GUARD?)

The GuardRail network is secured and decentralized through the `$GUARD` token. It is not just a governance token; it is a core operational requirement for the network's trust model.

* **Node Staking (Guardian Nodes):** Decentralized operators running the external policy verification nodes (which generate the Merkle proofs bridging Solana state to EVM) must stake `$GUARD` to process transactions. Malicious proofs result in slashing.
* **Protocol Fees / Burn:** Protocols that integrate GuardRail to protect their AI agents pay a micro-fee per policy evaluation or cross-chain state anchor. A percentage of this fee is used to programmatically buy-back and burn `$GUARD`, while the rest yields to Stakers.
* **Governance (DAO):** `$GUARD` voters dictate the slashing parameters, emergency pause vectors, and whitelist approvals for new baseline policies pushed to the core repository.

## 3. Allocation Breakdown

A standard, auditor-friendly token distribution model designed for long-term alignment and ecosystem growth.

| Category | Allocation | Vesting Schedule | Purpose |
| :--- | :--- | :--- | :--- |
| **Community & Ecosystem** | 35% | 10% TGE, 48-month linear | Grants, Bounties, Liquidity Mining, and User Incentives. |
| **Core Team & Advisors** | 20% | 0% TGE, 6-mth cliff, 36-mth linear | Long-term alignment for founders, early contributors. |
| **Investors & Backers** | 15% | 0% TGE, 6-mth cliff, 24-mth linear | Seed/Private rounds. |
| **Foundation Treasury** | 20% | 5% TGE, 48-month linear | Protocol development, operational runway, legal structuring. |
| **Security & Audits Reserve** | 5% | **Custom Vesting (SAFTs)** | Dedicated pool strictly for Tier-1 Audits, Bug Bounties, and Whitehats. |
| **Public Sale / LBP** | 5% | 100% at TGE | Initial market liquidity and price discovery. |

## 4. The "Security Reserve" (Auditor Allotment)

5% of the total supply (50,000,000 `$GUARD`) is hard-locked into a multi-sig specifically reserved for the security of the protocol.

* When GuardRail engages an auditing firm (e.g., Trust Security, Spearbit), the firm receives an allotment from this specific tranche.
* This proves to auditors that the project takes security seriously enough to *budget token equity for it at genesis*, making the SAFT highly credible.
