# GuardRail Policy Pack: AI Flash Loan Guard
# - Detect and block flash-loan-like multi-hop attacks driven by agents.
# - Escalate high-volatility execution to human oversight.

package guardrail

import future.keywords.if
import future.keywords.in
import future.keywords.contains

default deny := []
default require_approval := []

# Hard block known flash-loan execution fingerprints.
deny contains "Flash-loan execution fingerprint detected" if {
    is_trading_action
    input.action.metadata.flash_loan_detected == true
}

# Hard block aggressive multi-hop routes.
deny contains msg if {
    is_trading_action
    hops := hop_count
    hops >= 5
    msg := sprintf("Excessive routing hops in single decision (%v >= 5)", [hops])
}

# Require human approval for high-volatility or cyclic loan routes.
require_approval contains "risk_officer" if {
    is_trading_action
    input.action.metadata.volatility_regime == "HIGH"
}

require_approval contains "trading_supervisor" if {
    is_trading_action
    cycles := loan_cycles
    cycles > 1
}

# Agents executing large notional trades require 4-eyes review.
require_approval contains "human_signer" if {
    is_agent
    is_trading_action
    to_number(input.action.amount) > 25000
}

is_trading_action if {
    input.action.action_type in ["TRADE", "SWAP", "WITHDRAWAL"]
}

is_agent if {
    input.identity.type == "AGENT"
}

is_agent if {
    input.identity.identity_type == "AGENT"
}

hop_count := c if {
    c := to_number(input.action.metadata.hop_count)
} else := 0

loan_cycles := c if {
    c := to_number(input.action.metadata.loan_cycles)
} else := 0
