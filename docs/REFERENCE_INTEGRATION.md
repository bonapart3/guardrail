# Reference Integration: AI Trading Bot + Human Approvals

This reference shows how to run a bot that never moves funds without GuardRail, and how to put humans in the loop when policies demand it.

## 1) Prereqs

- Stack running locally: `./scripts/start.sh --docker`
- API key with permission to call `/api/v1/check`
- Agent identity created for the bot (example below)

```bash
curl -X POST "$GUARDRAIL_BASE_URL/api/v1/identities" \
  -H "Authorization: Bearer $GUARDRAIL_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "identity_type": "AGENT",
    "display_name": "agent-trader-01",
    "external_id": "bot-01",
    "metadata": {"desk": "delta"}
  }'
```

## 2) Run the bot examples

- TypeScript: `npx tsx sdk/typescript/examples/ai-trading-bot.ts`
- Python: `python sdk/python/examples/ai_trading_bot.py`
- Sub-agent simulation (TS): `npx tsx sdk/typescript/examples/sub-agent-simulation.ts`
- Sub-agent simulation (Python): `python sdk/python/examples/sub_agent_simulation.py`
- Both read `GUARDRAIL_BASE_URL` (default `http://localhost:3000`) and `GUARDRAIL_API_KEY`.

## 3) Interpret decisions

- `ALLOW`: execute the withdrawal/trade.
- `REQUIRE_APPROVAL`: persist `decision_id`, notify the listed `required_approvers`, and wait for a human decision before releasing funds.
- `DENY`: stop the action; surface `reasons` to operators.

## 4) Minimal approval UI sketch

- Show a table of pending decisions (`decision_id`, `identity`, `amount`, `asset`, `required_approvers`, `reasons`).
- Approvers click Approve/Deny; your action handler should record the decision and either trigger execution or keep the block in place.
- Use the movement ledger hashes to display that every step is tamper-evident.

## 5) Kill switch / freeze

- Add a policy that returns `deny` for a specific `identity_id`, wallet, or asset to freeze activity instantly while investigations run.

## 6) Approvals API (for the UI hooks)

- List pending items: `GET /api/v1/approvals?status=PENDING`
- Approve: `POST /api/v1/approvals/:id/approve` with optional `{ "approved_by": "<uuid>", "comment": "ok" }`
- Reject: `POST /api/v1/approvals/:id/reject` with `{ "reason": "why" }`
- Responses include `decision_id`, `required_role`, `required_approvers` (from the action payload), and `reasons` for transparency.
- Decision proof lookup: `GET /api/v1/events/by-decision/:decision_id/proof`

## 7) Agent simulation API (for stress-testing policy packs)

- Run simulation: `POST /api/v1/policies/:id/simulate-agents`
- Request fields:
  - `agents[]` with `behavior` in `FLASH_LOAN_ARBITRAGE | RWA_CUSTODY_SWEEP | MARKET_MAKING`
  - `steps_per_agent` (1-50)
  - optional `solana_rpc_url` for live slot context
  - optional `freeze_deny_threshold` to trigger auto-freeze recommendation
- Response includes allow/approval/deny totals plus per-agent decision traces.

These steps give you an end-to-end path: bot → GuardRail decision → human approval → auditable execution.
