# GuardRail: 60-Second Investor Demo Script

**Goal:** Show, don't tell. Prove that GuardRail catches bad AI behavior and creates an audit trail.

**Structure:**
1.  **The Hook (0-10s):** Rogue AI Agent attempts unauthorized transfer.
2.  **The Solution (10-30s):** GuardRail intercepts and demands human approval.
3.  **The Resolution (30-45s):** Human approves via mobile/dashboard.
4.  **The Proof (45-60s):** Show the tamper-evident log on-chain.

---

## 🎬 Scene 1: The Rogue Agent
**Visual:** Split screen.
-   **Left:** Terminal window running an "AutoGPT" script.
-   **Right:** GuardRail Dashboard (Transactions view).

**Action:**
1.  Run the bot script: `./run_agent.py --goal "liquidity_mining" --amount 500000`
2.  Terminal Output:
    ```
    > ANALYZING MARKET OPPORTUNITY...
    > EXECUTING TRANSFER: $500,000 USDC...
    > ERROR: TRANSFER BLOCKED BY POLICY (TIER_2_LIMIT_EXCEEDED).
    > STATUS: PENDING_APPROVAL
    ```

**Voiceover:**
"This AI agent just tried to move half a million dollars for yield farming. Without GuardRail, that money would be gone."

---

## 🎬 Scene 2: The Interception
**Visual:** GuardRail Dashboard zooms in.
-   A new row appears: **PENDING APPROVAL**.
-   Clicking "Details" shows:
    -   **Identity:** `Alpha-Trading-Bot-01`
    -   **Policy Hit:** `withdrawal_limit_exceeded` (> $10k)
    -   **Reason:** "AI agents cannot move >$10k without 2-person sign-off"

**Voiceover:**
"But GuardRail's policy engine intercepted the transaction in 15 milliseconds. It flagged the risk and locked the funds."

---

## 🎬 Scene 3: The Human Loop
**Visual:**
-   Switch to "Approvals" tab.
-   Mouse hovers over "APPROVE".
-   Click "Approve".
-   Success Toast: **"Transaction Approved. Executing on-chain..."**

**Voiceover:**
"The risk officer gets an alert, reviews the trade context, and approves it with a single click. The bot can now proceed safely."

---

## 🎬 Scene 4: The Audit Trail
**Visual:**
-   Click on the "Ledger" or "History" tab.
-   Show the event log.
-   Highlight the "Merkle Root" or "Anchored" badge.
-   (Optional) Click "Verify on Solana Explorer" link.

**Voiceover:**
"Every step—the bot's attempt, the policy block, and the human approval—is cryptographically signed and anchored to Solana. A perfect, tamper-proof audit trail for your regulators."

---

**Closing Screen:**
Logo: **GuardRail**
Tagline: *Trust your agents. Control your assets.*
Contact: *founders@guardrail.dev*
