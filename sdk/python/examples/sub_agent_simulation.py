"""
Sub-agent simulation demo.
Run with:
  GUARDRAIL_BASE_URL=http://localhost:3000 \
  GUARDRAIL_API_KEY=<key> \
  POLICY_ID=<uuid> \
  python sdk/python/examples/sub_agent_simulation.py
"""

import os
from guardrail_sdk import GuardRailClient, GuardRailError


def main() -> None:
    base_url = os.getenv("GUARDRAIL_BASE_URL", "http://localhost:3000")
    api_key = os.getenv("GUARDRAIL_API_KEY")
    policy_id = os.getenv("POLICY_ID")

    if not policy_id:
        raise RuntimeError("Set POLICY_ID to a policy UUID.")

    client = GuardRailClient(base_url=base_url, api_key=api_key)

    try:
        simulation = client.simulate_agents(
            policy_id=policy_id,
            steps_per_agent=6,
            freeze_deny_threshold=0.2,
            solana_rpc_url=os.getenv("SOLANA_RPC_URL"),
            agents=[
                {
                    "label": "flash-loan-prober",
                    "behavior": "FLASH_LOAN_ARBITRAGE",
                    "identity": {
                        "id": "agent-flash-01",
                        "type": "AGENT",
                        "metadata": {"desk": "alpha"},
                        "credentials": [{"type": "KYC_LEVEL", "value": {"kyc_level": 2}}],
                    },
                    "base_amount": 45000,
                    "asset": "USDC",
                },
                {
                    "label": "custody-sweeper",
                    "behavior": "RWA_CUSTODY_SWEEP",
                    "identity": {
                        "id": "agent-custody-01",
                        "identity_type": "AGENT",
                        "metadata": {"desk": "rwa"},
                        "credentials": [{"type": "KYC_LEVEL", "value": {"kyc_level": 3}}],
                    },
                    "base_amount": 60000,
                    "asset": "USDC",
                    "target_addresses": ["custody-vault-a", "custody-vault-b"],
                },
            ],
        )
    except GuardRailError as exc:
        print(f"GuardRail error: {exc}")
        return

    print(
        "Simulation totals:",
        {
            "allow": simulation.get("allow_count"),
            "require_approval": simulation.get("require_approval_count"),
            "deny": simulation.get("deny_count"),
            "freeze_recommended": simulation.get("freeze_recommended"),
            "solana_slot": simulation.get("solana_slot"),
        },
    )


if __name__ == "__main__":
    main()
