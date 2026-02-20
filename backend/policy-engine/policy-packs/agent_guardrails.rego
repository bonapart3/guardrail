# GuardRail Policy Pack: Agent Guardrails
# - Distinguish AI/agents from humans
# - Require human co-sign for risky actions
# - Strategy and asset allow-lists
# - Daily limit for bots
#
# Usage: POST this file to /api/v1/policies with name "agent-guardrails".

package guardrail

import future.keywords.if
import future.keywords.in
import future.keywords.contains

default deny := []
default require_approval := []

# Agents cannot push funds without human sign-off above threshold
require_approval contains "human_signer" if {
    is_agent
    input.action.action_type == "WITHDRAWAL"
    to_number(input.action.amount) > 5000
}

# Hard block if agent tries to override beneficiaries
deny contains "Agents cannot change beneficiary addresses" if {
    is_agent
    input.action.action_type == "WITHDRAWAL"
    input.action.metadata.target_address_is_new == true
}

# Agent daily notional cap (fallback 100k)
deny contains msg if {
    is_agent
    input.action.action_type == "TRADE"
    cap := agent_daily_cap
    to_number(input.action.amount) > cap
    msg := sprintf("Agent daily trade cap exceeded (%v > %v)", [to_number(input.action.amount), cap])
}

# Allowed strategies for agents only
require_approval contains "trading_supervisor" if {
    is_agent
    input.action.action_type == "TRADE"
    not allowed_strategies[action_strategy]
}

action_strategy := input.action.metadata.strategy if input.action.metadata.strategy else "unspecified"

allowed_strategies := {"market_making": true, "arbitrage": true, "rebalance": true, "dca": true}

agent_daily_cap := input.identity.metadata.daily_limit if input.identity.metadata.daily_limit else 100000

is_agent if {
    input.identity.type == "AGENT"
}

is_agent if {
    input.identity.identity_type == "AGENT"
}
