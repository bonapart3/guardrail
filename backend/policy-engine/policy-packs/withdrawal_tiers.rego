# GuardRail Policy Pack: Withdrawal Tiers & Human-in-the-Loop
# - Tiered limits per KYC level
# - New beneficiary address friction
# - Human approvals for large moves
# - Kill switch per identity or wallet
#
# Usage: POST this file to /api/v1/policies with name "withdrawal-tiers".

package guardrail

import future.keywords.if
import future.keywords.in
import future.keywords.contains

default deny := []
default require_approval := []

# --- Kill switch / freeze ---------------------------------------------------
deny contains msg if {
    input.identity.id in kill_switch_identities
    msg := "Identity frozen by kill switch"
}

deny contains msg if {
    input.action.target_address in kill_switch_addresses
    msg := "Destination address frozen by kill switch"
}

# --- Hard safety rails ------------------------------------------------------
# Block AI agents from changing to a brand-new beneficiary
# (assumes caller tags metadata.target_address_is_new)
deny contains "AI agents cannot change beneficiary addresses" if {
    is_agent
    input.action.action_type == "WITHDRAWAL"
    input.action.metadata.target_address_is_new == true
}

# --- Tiered withdrawal limits (USD notional) --------------------------------
require_approval contains "risk_officer" if {
    input.action.action_type == "WITHDRAWAL"
    kyc := get_kyc_level
    amount := to_number(input.action.amount)
    amount > tier_limits[kyc].no_approval
}

deny contains "Amount exceeds maximum limit for tier" if {
    input.action.action_type == "WITHDRAWAL"
    kyc := get_kyc_level
    amount := to_number(input.action.amount)
    amount > tier_limits[kyc].hard_cap
}

# --- New address friction ---------------------------------------------------
require_approval contains "compliance" if {
    input.action.action_type == "WITHDRAWAL"
    input.action.metadata.target_address_is_new == true
}

# --- 4-eyes / 6-eyes escalation --------------------------------------------
require_approval contains "approver_level_2" if {
    input.action.action_type == "WITHDRAWAL"
    to_number(input.action.amount) > 100000
}

require_approval contains "approver_level_3" if {
    input.action.action_type == "WITHDRAWAL"
    to_number(input.action.amount) > 500000
}

# --- Helpers ----------------------------------------------------------------
get_kyc_level := level if {
    credential := input.identity.credentials[_]
    credential.type == "KYC_LEVEL"
    level := credential.value.level
} else := 0

# Tier table
# no_approval: allowed without human
# hard_cap: reject above this
# Tier 0 intentionally very low
#
tier_limits := {
    0: {"no_approval": 0, "hard_cap": 1000},
    1: {"no_approval": 10000, "hard_cap": 50000},
    2: {"no_approval": 50000, "hard_cap": 250000},
    3: {"no_approval": 250000, "hard_cap": 1000000},
}

# Kill switch collections (replace or inject from external data)
kill_switch_identities := input.context.kill_switch_identities if input.context.kill_switch_identities else []
kill_switch_addresses := input.context.kill_switch_addresses if input.context.kill_switch_addresses else []

is_agent if {
    input.identity.type == "AGENT"
}

is_agent if {
    input.identity.identity_type == "AGENT"
}
