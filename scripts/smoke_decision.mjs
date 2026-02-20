#!/usr/bin/env node
// Smoke check: hit /api/v1/check and print decision details.
// Usage:
//   GUARDRAIL_BASE_URL=http://localhost:3000 \
//   GUARDRAIL_API_KEY=gr_dev_key \
//   IDENTITY_ID=<uuid> \
//   DESTINATION=0x... \
//   node scripts/smoke_decision.mjs

import process from 'node:process';

const baseUrl = process.env.GUARDRAIL_BASE_URL || 'http://localhost:3000';
const apiKey = process.env.GUARDRAIL_API_KEY || process.env.API_KEY;
const identityId = process.env.IDENTITY_ID || '00000000-0000-0000-0000-000000000000';
const amount = process.env.AMOUNT || '250000';
const asset = process.env.ASSET || 'USDC';
const destination = process.env.DESTINATION || '0x742d35Cc6634C0532925a3b844Bc9e7595f...';

if (!apiKey) {
  console.error('Missing GUARDRAIL_API_KEY');
  process.exit(1);
}

const controller = new AbortController();
const timeout = setTimeout(() => controller.abort(), 5000);

async function main() {
  const payload = {
    identity_id: identityId,
    action: {
      action_type: 'WITHDRAWAL',
      amount,
      asset,
      target_address: destination,
      metadata: {
        actor_type: 'AGENT',
        run_id: Date.now().toString(),
        target_address_is_new: true,
      },
    },
    context: {
      timestamp: new Date().toISOString(),
    },
  };

  const res = await fetch(`${baseUrl}/api/v1/check`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${apiKey}`,
    },
    body: JSON.stringify(payload),
    signal: controller.signal,
  });

  clearTimeout(timeout);

  if (!res.ok) {
    const text = await res.text();
    throw new Error(`HTTP ${res.status}: ${text}`);
  }

  const data = await res.json();
  if (!data.success) {
    console.error('Policy engine error:', data.error);
    process.exit(1);
  }

  const decision = data.data;
  console.log('Decision:', decision.decision);
  console.log('Decision ID:', decision.decision_id);
  console.log('Required Approvers:', decision.required_approvers);
  console.log('Reasons:', decision.reasons);
}

main().catch((err) => {
  console.error('Smoke check failed:', err.message || err);
  process.exit(1);
});
