package guardrail_test

import data.guardrail as policy
import future.keywords.in

test_unapproved_omnibus_exit_is_denied if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"kyc_level": 3}}]
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "10000",
			"metadata": {
				"custody_flow": "omnibus_to_external",
				"is_omnibus_exit": true,
				"custodian": "unknown_custodian",
				"beneficiary_change": false,
				"jurisdiction": "US"
			}
		},
		"context": {}
	}

	some msg in policy.deny with input as input
	startswith(msg, "Custody exit blocked for non-approved custodian")
}

test_beneficiary_change_requires_kyc_2_or_higher if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"kyc_level": 1}}]
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "5000",
			"metadata": {
				"custody_flow": "subcustody_rebalance",
				"is_omnibus_exit": false,
				"custodian": "anchorage",
				"beneficiary_change": true,
				"jurisdiction": "US"
			}
		},
		"context": {}
	}

	"Beneficiary change requires KYC level >= 2" in policy.deny with input as input
}

test_non_us_custody_flow_requires_compliance if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"kyc_level": 3}}]
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "5000",
			"metadata": {
				"custody_flow": "subcustody_rebalance",
				"is_omnibus_exit": false,
				"custodian": "anchorage",
				"beneficiary_change": false,
				"jurisdiction": "SG"
			}
		},
		"context": {}
	}

	"compliance" in policy.require_approval with input as input
}

test_high_value_custody_transfer_requires_risk_officer if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"kyc_level": 3}}]
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "90000",
			"metadata": {
				"custody_flow": "subcustody_rebalance",
				"is_omnibus_exit": false,
				"custodian": "anchorage",
				"beneficiary_change": false,
				"jurisdiction": "US"
			}
		},
		"context": {}
	}

	"risk_officer" in policy.require_approval with input as input
}

test_agent_custody_flow_requires_human_signer if {
	input := {
		"identity": {
			"type": "AGENT",
			"credentials": [{"type": "KYC_LEVEL", "value": {"kyc_level": 3}}]
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "1000",
			"metadata": {
				"custody_flow": "subcustody_rebalance",
				"is_omnibus_exit": false,
				"custodian": "anchorage",
				"beneficiary_change": false,
				"jurisdiction": "US"
			}
		},
		"context": {}
	}

	"human_signer" in policy.require_approval with input as input
}

test_approved_us_custody_flow_is_allowed if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"kyc_level": 3}}]
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "1000",
			"metadata": {
				"custody_flow": "subcustody_rebalance",
				"is_omnibus_exit": false,
				"custodian": "anchorage",
				"beneficiary_change": false,
				"jurisdiction": "US"
			}
		},
		"context": {}
	}

	not policy.deny[_] with input as input
	not policy.require_approval[_] with input as input
}
