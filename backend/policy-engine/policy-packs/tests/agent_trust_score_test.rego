package guardrail_test

import data.guardrail as policy
import future.keywords.in

test_low_trust_agent_is_denied if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {"action_type": "TRADE", "amount": "1000", "metadata": {}},
		"context": {"metadata": {"agent_trust_score": 20, "trust_source": "DAO_VALIDATOR_POOL"}}
	}

	some msg in policy.deny with input as input
	startswith(msg, "Agent trust score below hard floor")
}

test_medium_trust_agent_requires_risk_officer if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {"action_type": "TRADE", "amount": "1000", "metadata": {}},
		"context": {"metadata": {"agent_trust_score": 55, "trust_source": "MODEL"}} 
	}

	"risk_officer" in policy.require_approval with input as input
}

test_dao_source_below_75_requires_dao_delegate if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {"action_type": "TRADE", "amount": "1000", "metadata": {}},
		"context": {"metadata": {"agent_trust_score": 70, "trust_source": "DAO_VALIDATOR_POOL"}}
	}

	"dao_delegate" in policy.require_approval with input as input
	not policy.deny[_] with input as input
}

test_high_trust_agent_has_no_trust_score_gate if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {"action_type": "TRADE", "amount": "1000", "metadata": {}},
		"context": {"metadata": {"agent_trust_score": 90, "trust_source": "DAO_VALIDATOR_POOL"}}
	}

	not policy.deny[_] with input as input
	not policy.require_approval[_] with input as input
}
