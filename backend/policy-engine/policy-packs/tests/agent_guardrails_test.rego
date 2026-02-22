package guardrail_test

import data.guardrail as policy
import future.keywords.in

test_agent_withdrawal_above_threshold_requires_human_signer if {
	input := {
		"identity": {
			"type": "AGENT",
			"metadata": {"daily_limit": 150000},
			"credentials": []
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "10000",
			"asset": "USDC",
			"metadata": {"target_address_is_new": false}
		},
		"context": {}
	}

	"human_signer" in policy.require_approval with input as input
}

test_agent_new_beneficiary_is_denied if {
	input := {
		"identity": {
			"type": "AGENT",
			"metadata": {"daily_limit": 150000},
			"credentials": []
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "500",
			"asset": "USDC",
			"metadata": {"target_address_is_new": true}
		},
		"context": {}
	}

	"Agents cannot change beneficiary addresses" in policy.deny with input as input
}

test_agent_trade_above_daily_cap_is_denied if {
	input := {
		"identity": {
			"type": "AGENT",
			"metadata": {"daily_limit": 100000},
			"credentials": []
		},
		"action": {
			"action_type": "TRADE",
			"amount": "120000",
			"asset": "USDC",
			"metadata": {"strategy": "market_making"}
		},
		"context": {}
	}

	some msg in policy.deny with input as input
	startswith(msg, "Agent daily trade cap exceeded")
}

test_non_allowlisted_strategy_escalates_supervisor_review if {
	input := {
		"identity": {
			"type": "AGENT",
			"metadata": {"daily_limit": 200000},
			"credentials": []
		},
		"action": {
			"action_type": "TRADE",
			"amount": "1000",
			"asset": "USDC",
			"metadata": {"strategy": "sandwich_attack"}
		},
		"context": {}
	}

	"trading_supervisor" in policy.require_approval with input as input
}

test_human_trade_does_not_trigger_agent_rules if {
	input := {
		"identity": {
			"type": "HUMAN",
			"metadata": {"daily_limit": 1000},
			"credentials": []
		},
		"action": {
			"action_type": "TRADE",
			"amount": "500000",
			"asset": "USDC",
			"metadata": {"strategy": "sandwich_attack"}
		},
		"context": {}
	}

	not policy.deny[_] with input as input
	not policy.require_approval[_] with input as input
}
