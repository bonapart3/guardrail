# GuardRail Demo Report

## Status

- **Backend**: `guardraild` is running on **port 3005**.
- **Frontend**: Static Dashboard is available at `http://localhost:3005`.
- **Functionality**:
    - Policy Deployment (Mocked via API)
    - Action Checking (Mocked via API)
    - Event Ledger (In-memory Mock)

## Video Recording
Automated video recording failed due to environment restrictions (missing `$HOME`).
Please follow `VIDEO_INSTRUCTIONS.md` to record the demo manually using the running instance.

## Technical Notes

- Due to dependency conflicts with `solana-sdk` and `ethers`, the demo is running in a "Mock Mode" (`guardraild` implementation).
- The original architecture is preserved in `backend/` but requires resolving `k256`/`zeroize` conflicts for a full production build.
