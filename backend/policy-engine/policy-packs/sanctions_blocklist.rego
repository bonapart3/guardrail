# GuardRail Policy Pack: Sanctions & Blocklists
# - Deny confirmed sanctions hits
# - Escalate possible matches for human review
# - Allow external blocklists via context
#
# Usage: POST this file to /api/v1/policies with name "sanctions-blocklist".

package guardrail

import future.keywords.if
import future.keywords.in
import future.keywords.contains

default deny := []
default require_approval := []

# Deny if sanctions flag present on identity credential
# Example credential value: {"flagged": true, "source": "ofsac"}
deny contains msg if {
    c := input.identity.credentials[_]
    c.type == "SANCTIONS_STATUS"
    c.value.flagged == true
    msg := sprintf("Sanctions match (%v)", [c.value.source])
}

# Escalate if potential match (score above threshold but not confirmed)
require_approval contains "compliance" if {
    c := input.identity.credentials[_]
    c.type == "SANCTIONS_STATUS"
    c.value.potential_match == true
}

# Deny if destination address is on blocklist provided in context
# Context example: {"blocklisted_addresses": ["0xabc...", ...]}
deny contains "Destination address blocklisted" if {
    input.action.target_address != ""
    input.action.target_address in blocklisted_addresses
}

# Escalate if travel-rule data missing for cross-border transfers (example)
require_approval contains "travel_rule" if {
    input.action.action_type == "TRANSFER"
    input.context.geo_location == "CROSS_BORDER"
    not input.action.metadata.travel_rule_attached
}

blocklisted_addresses := input.context.blocklisted_addresses if input.context.blocklisted_addresses else []
