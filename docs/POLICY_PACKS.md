# Policy Packs

Ready-to-use Rego bundles you can load into the policy engine via `/api/v1/policies`. Each file lives in `backend/policy-engine/policy-packs/`.

## Packs

- `withdrawal_tiers.rego` — Tiered withdrawal limits by KYC, new-address friction, 4/6-eyes escalation, kill switches for identities or addresses.
- `sanctions_blocklist.rego` — Deny confirmed sanctions hits, escalate potential matches, blocklisted destination addresses, travel-rule escalation.
- `agent_guardrails.rego` — AI/agent-specific rails: beneficiary change blocks, daily trade caps, human co-sign for withdrawals, strategy allow-list.

## Load a pack (example)
```bash
# Policy engine default port 3002; or use API gateway (3000)
# Example: POLICY_ENGINE_URL=http://localhost:3002
curl -X POST "$POLICY_ENGINE_URL/api/v1/policies" \
  -H "Content-Type: application/json" \
  -d @<(cat <<'JSON'
{
  "name": "withdrawal-tiers",
  "description": "Tiered withdrawal limits + kill switch",
  "rego_source": "$(cat backend/policy-engine/policy-packs/withdrawal_tiers.rego)"
}
JSON
)

# activate (if policy was created inactive)
curl -X POST "$POLICY_ENGINE_URL/api/v1/policies/<policy_id>/activate"
```

## Tips

- Keep package `guardrail` so `data.guardrail` continues to resolve.
- To inject blocklists or kill-switch data dynamically, pass arrays on `context`: `kill_switch_identities`, `kill_switch_addresses`, `blocklisted_addresses`.
- Combine packs by creating multiple policies; the engine merges results across policies (deny beats approval, approval beats allow).
