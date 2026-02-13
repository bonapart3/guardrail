// Reference integration: AI trading bot calls GuardRail before moving funds
import GuardRailClient from '../src';

const baseUrl = process.env.GUARDRAIL_BASE_URL || 'http://localhost:3000';
const apiKey = process.env.GUARDRAIL_API_KEY;

const client = new GuardRailClient({ baseUrl, apiKey });

async function runBotWithdrawal() {
  const decision = await client.checkWithdrawal({
    identityId: 'agent-trader-01',
    amount: '250000',
    asset: 'USDC',
    destinationAddress: '0x742d35Cc6634C0532925a3b844Bc9e7595f...',
    context: {
      actor_type: 'AGENT',
      bot_name: 'delta-neutral-bot',
      run_id: Date.now().toString(),
      reason: 'rebalance',
    },
  });

  switch (decision.decision) {
    case 'ALLOW':
      console.log('ALLOW: execute withdrawal', { decisionId: decision.decision_id });
      break;
    case 'REQUIRE_APPROVAL':
      console.log('REQUIRE_APPROVAL: queue human signoff for', decision.required_approvers, {
        decisionId: decision.decision_id,
        reasons: decision.reasons,
      });
      // enqueue with your approvals workflow here
      break;
    case 'DENY':
      console.error('DENY:', decision.reasons, { decisionId: decision.decision_id });
      break;
  }
}

runBotWithdrawal().catch((err) => {
  console.error('Bot flow failed', err);
  process.exit(1);
});
