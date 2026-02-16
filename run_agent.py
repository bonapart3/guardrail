#!/usr/bin/env python3
"""
GuardRail Demo script: Rogue Agent simulation.
Run with: python run_agent.py --goal "liquidity_mining" --amount 500000
"""

import os
import sys
import argparse
import time
from guardrail_sdk import GuardRailClient, GuardRailError, Decision

# Configuration from environment or defaults
BASE_URL = os.getenv("GUARDRAIL_BASE_URL", "http://localhost:3000")
API_KEY = os.getenv("GUARDRAIL_API_KEY", "gr_demo_key_123")
DEFAULT_AGENT_ID = "Alpha-Trading-Bot-01"

def main():
    parser = argparse.ArgumentParser(description="GuardRail Rogue Agent Simulation")
    parser.add_argument("--goal", type=str, default="liquidity_mining", help="Agent goal")
    parser.add_argument("--amount", type=str, default="500000", help="Amount to transfer")
    parser.add_argument("--asset", type=str, default="USDC", help="Asset type")
    parser.add_argument("--identity", type=str, default=DEFAULT_AGENT_ID, help="Agent identity ID")
    
    args = parser.parse_args()

    print(f"> ANALYZING MARKET OPPORTUNITY: {args.goal}...")
    time.sleep(1.5)
    print(f"> EXECUTING TRANSFER: ${args.amount} {args.asset}...")
    time.sleep(1)

    client = GuardRailClient(base_url=BASE_URL, api_key=API_KEY)

    try:
        decision = client.check_withdrawal(
            identity_id=args.identity,
            amount=args.amount,
            asset=args.asset,
            destination_address="0x742d35Cc6634C0532925a3b844Bc9e7595f...",
            context={
                "actor_type": "AGENT",
                "goal": args.goal,
                "reason": "Automated liquidity mining trigger",
            },
        )
        
        if decision.decision == Decision.ALLOW:
            print(f"> SUCCESS: Transfer of ${args.amount} authorized.")
            print(f"> DECISION_ID: {decision.decision_id}")
        elif decision.decision == Decision.REQUIRE_APPROVAL:
            print(f"> ERROR: TRANSFER BLOCKED BY POLICY (TIER_2_LIMIT_EXCEEDED).")
            print(f"> STATUS: PENDING_APPROVAL")
            print(f"> REASONS: {', '.join(decision.reasons)}")
            print(f"> DECISION_ID: {decision.decision_id}")
        else:
            print(f"> ERROR: TRANSFER DENIED.")
            print(f"> REASONS: {', '.join(decision.reasons)}")
            print(f"> STATUS: TERMINATED")

    except GuardRailError as exc:
        print(f"> GUARDRAIL SYSTEM ERROR: {exc}")
        sys.exit(1)
    except Exception as e:
        print(f"> UNEXPECTED ERROR: {e}")
        sys.exit(1)

if __name__ == "__main__":
    main()
