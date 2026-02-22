package guardrail_test

import data.guardrail as policy
import future.keywords.in

test_flash_loan_fingerprint_is_denied if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {
			"action_type": "TRADE",
			"amount": "1000",
			"metadata": {
				"flash_loan_detected": true,
				"hop_count": 2,
				"loan_cycles": 1,
				"volatility_regime": "NORMAL"
			}
		},
		"context": {}
	}

	"Flash-loan execution fingerprint detected" in policy.deny with input as input
}

test_excessive_hops_is_denied if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {
			"action_type": "SWAP",
			"amount": "1000",
			"metadata": {
				"flash_loan_detected": false,
				"hop_count": 6,
				"loan_cycles": 1,
				"volatility_regime": "NORMAL"
			}
		},
		"context": {}
	}

	some msg in policy.deny with input as input
	startswith(msg, "Excessive routing hops in single decision")
}

test_high_volatility_requires_risk_officer if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {
			"action_type": "TRADE",
			"amount": "1000",
			"metadata": {
				"flash_loan_detected": false,
				"hop_count": 2,
				"loan_cycles": 1,
				"volatility_regime": "HIGH"
			}
		},
		"context": {}
	}

	"risk_officer" in policy.require_approval with input as input
}

test_multiple_loan_cycles_requires_supervisor if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {
			"action_type": "TRADE",
			"amount": "1000",
			"metadata": {
				"flash_loan_detected": false,
				"hop_count": 2,
				"loan_cycles": 3,
				"volatility_regime": "NORMAL"
			}
		},
		"context": {}
	}

	"trading_supervisor" in policy.require_approval with input as input
}

test_large_agent_trade_requires_human_signer if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {
			"action_type": "TRADE",
			"amount": "50000",
			"metadata": {
				"flash_loan_detected": false,
				"hop_count": 2,
				"loan_cycles": 1,
				"volatility_regime": "NORMAL"
			}
		},
		"context": {}
	}

	"human_signer" in policy.require_approval with input as input
	not policy.deny[_] with input as input
}

test_normal_trade_has_no_enforcement if {
	input := {
		"identity": {"type": "AGENT"},
		"action": {
			"action_type": "TRADE",
			"amount": "1000",
			"metadata": {
				"flash_loan_detected": false,
				"hop_count": 2,
				"loan_cycles": 1,
				"volatility_regime": "NORMAL"
			}
		},
		"context": {}
	}

	not policy.deny[_] with input as input
	not policy.require_approval[_] with input as input
}
