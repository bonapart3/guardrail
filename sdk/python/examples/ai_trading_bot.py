"""
Reference integration: AI trading bot calls GuardRail before moving funds.
Run with: GUARDRAIL_BASE_URL=http://localhost:3000 python sdk/python/examples/ai_trading_bot.py
"""

import os
from guardrail_sdk import GuardRailClient, GuardRailError, Decision

BASE_URL = os.getenv("GUARDRAIL_BASE_URL", "http://localhost:3000")
API_KEY = os.getenv("GUARDRAIL_API_KEY")

def main():
    client = GuardRailClient(base_url=BASE_URL, api_key=API_KEY)

    try:
        decision = client.check_withdrawal(
            identity_id="agent-trader-01",
            amount="250000",
            asset="USDC",
            destination_address="0x742d35Cc6634C0532925a3b844Bc9e7595f...",
            context={
                "actor_type": "AGENT",
                "bot_name": "delta-neutral-bot",
                "run_id": os.getenv("RUN_ID", "2026-02-11-001"),
                "reason": "rebalance",
            },
        )
    except GuardRailError as exc:  # network or policy engine errors
        print(f"GuardRail error: {exc}")
        return

    if decision.decision == Decision.ALLOW:
        print("ALLOW: execute withdrawal", {"decision_id": decision.decision_id})
    elif decision.decision == Decision.REQUIRE_APPROVAL:
        print(
            "REQUIRE_APPROVAL: queue human signoff for",
            decision.required_approvers,
            {"decision_id": decision.decision_id, "reasons": decision.reasons},
        )
        # enqueue with your approvals workflow here
    else:
        print("DENY:", decision.reasons, {"decision_id": decision.decision_id})

if __name__ == "__main__":
    main()
