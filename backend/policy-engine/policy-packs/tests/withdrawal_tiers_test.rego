package guardrail_test

import data.guardrail as policy
import future.keywords.in

test_kill_switch_identity_denied if {
	input := {
		"identity": {
			"id": "id-frozen",
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"level": 2}}],
			"metadata": {}
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "1000",
			"target_address": "0xabc",
			"metadata": {"target_address_is_new": false}
		},
		"context": {
			"kill_switch_identities": ["id-frozen"],
			"kill_switch_addresses": []
		}
	}

	"Identity frozen by kill switch" in policy.deny with input as input
}

test_kill_switch_address_denied if {
	input := {
		"identity": {
			"id": "id-1",
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"level": 2}}],
			"metadata": {}
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "1000",
			"target_address": "0xdead",
			"metadata": {"target_address_is_new": false}
		},
		"context": {
			"kill_switch_identities": [],
			"kill_switch_addresses": ["0xdead"]
		}
	}

	"Destination address frozen by kill switch" in policy.deny with input as input
}

test_agent_new_beneficiary_is_denied if {
	input := {
		"identity": {
			"id": "agent-1",
			"type": "AGENT",
			"credentials": [{"type": "KYC_LEVEL", "value": {"level": 3}}],
			"metadata": {}
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "500",
			"target_address": "0xnew",
			"metadata": {"target_address_is_new": true}
		},
		"context": {
			"kill_switch_identities": [],
			"kill_switch_addresses": []
		}
	}

	"AI agents cannot change beneficiary addresses" in policy.deny with input as input
}

test_tier_1_above_no_approval_threshold_requires_risk_officer if {
	input := {
		"identity": {
			"id": "id-2",
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"level": 1}}],
			"metadata": {}
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "20000",
			"target_address": "0xknown",
			"metadata": {"target_address_is_new": false}
		},
		"context": {
			"kill_switch_identities": [],
			"kill_switch_addresses": []
		}
	}

	"risk_officer" in policy.require_approval with input as input
	not policy.deny[_] with input as input
}

test_tier_hard_cap_is_denied if {
	input := {
		"identity": {
			"id": "id-3",
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"level": 2}}],
			"metadata": {}
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "300000",
			"target_address": "0xknown",
			"metadata": {"target_address_is_new": false}
		},
		"context": {
			"kill_switch_identities": [],
			"kill_switch_addresses": []
		}
	}

	"Amount exceeds maximum limit for tier" in policy.deny with input as input
}

test_new_address_requires_compliance_approval if {
	input := {
		"identity": {
			"id": "id-4",
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"level": 2}}],
			"metadata": {}
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "2500",
			"target_address": "0xnew",
			"metadata": {"target_address_is_new": true}
		},
		"context": {
			"kill_switch_identities": [],
			"kill_switch_addresses": []
		}
	}

	"compliance" in policy.require_approval with input as input
}

test_high_value_withdrawal_triggers_multi_level_approval if {
	input := {
		"identity": {
			"id": "id-5",
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"level": 3}}],
			"metadata": {}
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "600000",
			"target_address": "0xknown",
			"metadata": {"target_address_is_new": false}
		},
		"context": {
			"kill_switch_identities": [],
			"kill_switch_addresses": []
		}
	}

	"risk_officer" in policy.require_approval with input as input
	"approver_level_2" in policy.require_approval with input as input
	"approver_level_3" in policy.require_approval with input as input
	not policy.deny[_] with input as input
}

test_small_withdrawal_with_no_flags_passes if {
	input := {
		"identity": {
			"id": "id-6",
			"type": "HUMAN",
			"credentials": [{"type": "KYC_LEVEL", "value": {"level": 2}}],
			"metadata": {}
		},
		"action": {
			"action_type": "WITHDRAWAL",
			"amount": "1000",
			"target_address": "0xknown",
			"metadata": {"target_address_is_new": false}
		},
		"context": {
			"kill_switch_identities": [],
			"kill_switch_addresses": []
		}
	}

	not policy.deny[_] with input as input
	not policy.require_approval[_] with input as input
}
