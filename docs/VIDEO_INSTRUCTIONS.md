# How to Record the GuardRail Demo Video

The `guardraild` monolithic binary is currently running and serving the demo dashboard.

## Prerequisites

- The backend is running on **http://localhost:3005**.
- You need a screen recording tool (e.g., OBS, QuickTime, or Loom).

## Recording Steps

1.  **Open Browser:** Navigate to [http://localhost:3005](http://localhost:3005).
2.  **Verify Health:** Check the top right corner for "SYSTEM ONLINE".
3.  **Start Recording:** Begin your screen capture.
4.  **Scene 1: Policy Deployment**
    -   Click the **"Deploy Strict Policy"** button.
    -   *Narration:* "First, we deploy a strict policy to the Rust engine, limiting transfers to $1,000."
    -   Wait for the success log.
5.  **Scene 2: The Attack**
    -   Click the **"Execute Unauthorized Transfer"** button (Red).
    -   *Narration:* "Next, an unauthorized AI agent attempts to move $50,000. GuardRail intercepts this in milliseconds."
    -   Point out the red "Deny" decision in the log.
6.  **Scene 3: The Audit**
    -   Click the **"Refresh Ledger"** button.
    -   *Narration:* "Finally, we verify that this attempt and its rejection are cryptographically anchored for audit."
    -   Scroll to show the event hash.
7.  **Stop Recording.**

## Troubleshooting
If the backend stops, restart it with:
```bash
$env:PORT=3005; cargo run -p guardraild
```
