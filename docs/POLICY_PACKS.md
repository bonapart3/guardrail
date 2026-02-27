# Policy Packs

Ready-to-use Rego bundles you can load into the policy engine via `/api/v1/policies`. Each file lives in `backend/policy-engine/policy-packs/`.

## Packs

- `withdrawal_tiers.rego` — Tiered withdrawal limits by KYC, new-address friction, 4/6-eyes escalation, kill switches for identities or addresses.
- `sanctions_blocklist.rego` — Deny confirmed sanctions hits, escalate potential matches, blocklisted destination addresses, travel-rule escalation.
- `agent_guardrails.rego` — AI/agent-specific rails: beneficiary change blocks, daily trade caps, human co-sign for withdrawals, strategy allow-list.
- `ai_flash_loan_guard.rego` — Flash-loan and multi-hop attack controls for agent-driven trading paths.
- `rwa_custody_flows.rego` — RWA custody sweep controls, approved custodian checks, and jurisdiction escalation.
- `agent_trust_score.rego` — DAO/reputation-driven trust score gates for AI agents.

## Load a pack (example)

```bash
# assumes POLICY_ENGINE_URL=http://localhost:4002 or through API Gateway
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
- For agent scenario testing, use `POST /api/v1/policies/:id/simulate-agents` with synthetic sub-agent behaviors and optional Solana RPC slot context.

## Quality Gates

- Unit tests live in `backend/policy-engine/policy-packs/tests/*_test.rego` and are paired one-to-one with each policy pack.
- Run local lint + formatting + tests with coverage thresholds:

```bash
bash scripts/security/run_rego_policy_checks.sh
```

- CI enforces the same checks in `.github/workflows/security.yml` using OPA + Regal with `COVERAGE_THRESHOLD=90`.
