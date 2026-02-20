import GuardRailClient from '../src';

const baseUrl = process.env.GUARDRAIL_BASE_URL || 'http://localhost:3000';
const apiKey = process.env.GUARDRAIL_API_KEY;
const policyId = process.env.POLICY_ID;

if (!policyId) {
  throw new Error('Set POLICY_ID to a policy UUID before running this example.');
}

const client = new GuardRailClient({ baseUrl, apiKey });

async function main() {
  const simulation = await client.simulateAgents(policyId, {
    steps_per_agent: 6,
    freeze_deny_threshold: 0.2,
    solana_rpc_url: process.env.SOLANA_RPC_URL,
    agents: [
      {
        label: 'flash-loan-prober',
        behavior: 'FLASH_LOAN_ARBITRAGE',
        identity: {
          id: 'agent-flash-01',
          type: 'AGENT',
          metadata: { desk: 'alpha' },
          credentials: [{ type: 'KYC_LEVEL', value: { kyc_level: 2 } }],
        },
        base_amount: 45000,
        asset: 'USDC',
      },
      {
        label: 'custody-sweeper',
        behavior: 'RWA_CUSTODY_SWEEP',
        identity: {
          id: 'agent-custody-01',
          identity_type: 'AGENT',
          metadata: { desk: 'rwa' },
          credentials: [{ type: 'KYC_LEVEL', value: { kyc_level: 3 } }],
        },
        base_amount: 60000,
        asset: 'USDC',
        target_addresses: ['custody-vault-a', 'custody-vault-b'],
      },
    ],
  });

  console.log('Simulation totals:', {
    allow: simulation.allow_count,
    requireApproval: simulation.require_approval_count,
    deny: simulation.deny_count,
    freezeRecommended: simulation.freeze_recommended,
    solanaSlot: simulation.solana_slot,
  });
}

main().catch((err) => {
  console.error('Simulation failed', err);
  process.exit(1);
});
