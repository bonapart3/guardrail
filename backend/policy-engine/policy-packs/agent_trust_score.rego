# GuardRail Policy Pack: Agent Trust Score
# - Intended for DAO/governance style reputation inputs.
# - Blocks or escalates actions from low-trust agents.

package guardrail

import future.keywords.if
import future.keywords.contains

default deny := []
default require_approval := []

deny contains msg if {
    is_agent
    score := trust_score
    score < 35
    msg := sprintf("Agent trust score below hard floor (%v < 35)", [score])
}

require_approval contains "risk_officer" if {
    is_agent
    score := trust_score
    score >= 35
    score < 60
}

require_approval contains "dao_delegate" if {
    is_agent
    trust_source == "DAO_VALIDATOR_POOL"
    trust_score < 75
}

is_agent if {
    input.identity.type == "AGENT"
}

is_agent if {
    input.identity.identity_type == "AGENT"
}

trust_score := score if {
    score := to_number(input.context.metadata.agent_trust_score)
} else := 0

trust_source := source if {
    source := input.context.metadata.trust_source
} else := "UNKNOWN"
