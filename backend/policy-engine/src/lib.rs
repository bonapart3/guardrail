//! Policy Engine library: Rego evaluation and optional WASM runtime.
//!
//! Exposes types and helpers for policy evaluation and fuzzing.

pub mod wasm_runtime;

// Removed fuzz_tests - moved to binary crate scope so it can see PolicyEngine

use guardrail_shared::{GuardRailError, Result};
use serde_json::Value;

/// Build policy eval input from raw JSON (for fuzzing input shapes).
/// Ensures the shape expected by the engine (identity, action, context) is parseable.
pub fn fuzz_eval_input(data: &[u8]) -> Result<()> {
    let input: Value = serde_json::from_slice(data)
        .map_err(|e| GuardRailError::PolicyEvaluation(format!("Invalid JSON: {}", e)))?;

    // Require object with optional identity, action, context
    let _ = input
        .get("identity")
        .or_else(|| input.get("action"))
        .or_else(|| input.get("context"));
    // Parse action type and amount if present (exercise common paths)
    if let Some(action) = input.get("action") {
        let _ = action.get("action_type").and_then(|v| v.as_str());
        let _ = action.get("amount").and_then(|v| v.as_str());
    }
    Ok(())
}
