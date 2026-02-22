package guardrail_test

import data.guardrail as policy
import future.keywords.in

test_confirmed_sanctions_match_denies if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [{
				"type": "SANCTIONS_STATUS",
				"value": {"flagged": true, "source": "OFAC"}
			}],
			"metadata": {}
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "1000",
			"target_address": "0xok",
			"metadata": {"travel_rule_attached": true}
		},
		"context": {"blocklisted_addresses": [], "geo_location": "US"}
	}

	some msg in policy.deny with input as input
	startswith(msg, "Sanctions match")
}

test_potential_match_requires_compliance if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [{
				"type": "SANCTIONS_STATUS",
				"value": {"potential_match": true, "flagged": false}
			}],
			"metadata": {}
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "1000",
			"target_address": "0xok",
			"metadata": {"travel_rule_attached": true}
		},
		"context": {"blocklisted_addresses": [], "geo_location": "US"}
	}

	"compliance" in policy.require_approval with input as input
}

test_blocklisted_destination_is_denied if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [],
			"metadata": {}
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "1000",
			"target_address": "0xblocked",
			"metadata": {"travel_rule_attached": true}
		},
		"context": {"blocklisted_addresses": ["0xblocked"], "geo_location": "US"}
	}

	"Destination address blocklisted" in policy.deny with input as input
}

test_cross_border_transfer_without_travel_rule_escalates if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [],
			"metadata": {}
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "1000",
			"target_address": "0xok",
			"metadata": {"travel_rule_attached": false}
		},
		"context": {"blocklisted_addresses": [], "geo_location": "CROSS_BORDER"}
	}

	"travel_rule" in policy.require_approval with input as input
}

test_clean_transfer_has_no_sanctions_decision if {
	input := {
		"identity": {
			"type": "HUMAN",
			"credentials": [{
				"type": "SANCTIONS_STATUS",
				"value": {"flagged": false, "potential_match": false}
			}],
			"metadata": {}
		},
		"action": {
			"action_type": "TRANSFER",
			"amount": "1000",
			"target_address": "0xok",
			"metadata": {"travel_rule_attached": true}
		},
		"context": {"blocklisted_addresses": [], "geo_location": "US"}
	}

	not policy.deny[_] with input as input
	not policy.require_approval[_] with input as input
}
