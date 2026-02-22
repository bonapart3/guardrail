-- Track the full set of policies evaluated for each policy decision.
CREATE TABLE IF NOT EXISTS policy_decision_evaluations (
    decision_id UUID NOT NULL REFERENCES policy_decisions(id) ON DELETE CASCADE,
    policy_id UUID NOT NULL REFERENCES policies(id),
    policy_version VARCHAR(20) NOT NULL,
    evaluation_order INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ DEFAULT NOW(),

    PRIMARY KEY (decision_id, policy_id, policy_version)
);

CREATE INDEX IF NOT EXISTS idx_decision_evals_policy
    ON policy_decision_evaluations(policy_id);
CREATE INDEX IF NOT EXISTS idx_decision_evals_decision
    ON policy_decision_evaluations(decision_id);
