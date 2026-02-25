# Security Policy

**Short version**:  
We take security very seriously — especially because this project interacts with wallets, Solana transactions, RPC nodes, browser APIs, and potentially private keys.

Please **do not** open public GitHub issues for security vulnerabilities.  
Use the channels below instead.

## Supported Versions

We actively maintain **security fixes** for the **latest released version** only.

| Version    | Supported          | Security Fixes Until     |
|------------|--------------------|---------------------------|
| latest     | ✅ Yes             | Until next major release |
| v0.x.y     | ⚠️ Only critical   | Best effort              |
| older tags | ❌ No              | —                         |

## Reporting a Vulnerability

**Preferred method** (private & encrypted):

1. Go to: **<https://github.com/bonapart3/guardrail/security/advisories/new>**
2. Fill in the advisory form
   - Choose severity (we’ll re-evaluate)
   - Provide clear reproduction steps
   - Include any PoC code / screenshots / transaction signatures (if relevant)
   - Mention whether the issue affects mainnet, devnet, testnet, or all
3. Submit → it will be private by default

Alternative methods (in order of preference):

- Email: <security@guardrail.dev> (PGP key available below)
- DM on X/Twitter: @bonapart3 (only for initial contact — please switch to encrypted channel after)
- Keybase / Signal / Telegram handle (only if listed on your profile)

**We do not currently offer a public bug bounty program**, but we are extremely grateful for responsible disclosures and will publicly credit you (unless you prefer to stay anonymous).

## What we consider security-relevant

**In scope (please report)**

- Private key / seed phrase leakage paths
- Maliciously crafted transaction / message that tricks users into signing harmful instructions
- Wallet connection / signature hijacking
- XSS / DOM clobbering / content script injection vulnerabilities
- Malicious dApp interaction vectors (malicious sites exploiting the extension)
- RPC / WebSocket endpoint poisoning / MITM vectors introduced by the extension
- Supply-chain attacks via dependencies (very high priority)
- Incorrect handling of Solana transaction versions / lookup tables / address lookup
- Leaking of sensitive browser storage / IndexedDB / localStorage
- CSP bypasses that affect the extension

**Out of scope / lower priority**

- Rate-limiting / DoS of public RPC endpoints (report to RPC provider)
- General phishing / social engineering attacks
- Theoretical issues without realistic exploit path
- Missing features / best-practice suggestions (please open normal issues)
- Vulnerabilities that require users to disable browser security features
- Issues affecting only very old browser versions (< 2 most recent major releases)

## PGP Public Key (if using email)
