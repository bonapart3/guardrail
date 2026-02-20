# GuardRail Policy Pack: RWA Custody Flows
# - Add controls for custody sweeps, jurisdiction changes, and omnibus exits.

package guardrail

import future.keywords.if
import future.keywords.in
import future.keywords.contains

default deny := []
default require_approval := []

# Block custody exits to unapproved counterparties.
deny contains msg if {
    is_custody_flow
    input.action.metadata.is_omnibus_exit == true
    custodian := input.action.metadata.custodian
    not custodian in approved_custodians
    msg := sprintf("Custody exit blocked for non-approved custodian '%v'", [custodian])
}

# Block beneficiary changes for low-KYC identities.
deny contains "Beneficiary change requires KYC level >= 2" if {
    is_custody_flow
    input.action.metadata.beneficiary_change == true
    kyc_level < 2
}

# Require approval for jurisdiction changes on custody movements.
require_approval contains "compliance" if {
    is_custody_flow
    jurisdiction := input.action.metadata.jurisdiction
    jurisdiction != "US"
}

# Require approval for high-value custody transfers.
require_approval contains "risk_officer" if {
    is_custody_flow
    to_number(input.action.amount) > 50000
}

# Agent-initiated custody sweeps always need human signer.
require_approval contains "human_signer" if {
    is_agent
    is_custody_flow
}

is_custody_flow if {
    input.action.action_type in ["TRANSFER", "WITHDRAWAL"]
    input.action.metadata.custody_flow != null
}

is_agent if {
    input.identity.type == "AGENT"
}

is_agent if {
    input.identity.identity_type == "AGENT"
}

kyc_level := level if {
    credential := input.identity.credentials[_]
    credential.type == "KYC_LEVEL"
    level := to_number(credential.value.kyc_level)
} else := 0

approved_custodians := {
    "anchorage",
    "fireblocks",
    "bitgo",
    "coinbase_prime",
}
