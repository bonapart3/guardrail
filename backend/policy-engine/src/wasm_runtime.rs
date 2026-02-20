//! In-process eWASM policy evaluation via Wasmtime.
//!
//! Load pre-compiled Rego→WASM (e.g. `opa build --target wasm`) and evaluate
//! in-process with strict sandbox (no syscalls, fuel metering). Fallback to
//! regorus when no WASM module is loaded.
//!
//! Security: zero host functions (no network/FS), fuel cap → Deny on timeout,
//! input/output region zeroed after eval to reduce memory scraping.

/// Hard fuel cap; out-of-fuel → policy timeout → Deny (DoS resistance).
#[cfg(feature = "wasm-policies")]
const WASM_FUEL_CAP: u64 = 5_000_000;

use guardrail_shared::{GuardRailError, Result};
#[cfg(feature = "wasm-policies")]
use wasmtime::{Engine, Linker, Module, Store};

use serde::{Deserialize, Serialize};

/// Result of WASM policy evaluation (matches PolicyEvalResult shape).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WasmEvalResult {
    pub decision: guardrail_shared::Decision,
    pub reasons: Vec<String>,
    pub required_approvers: Vec<String>,
}

#[cfg(feature = "wasm-policies")]
pub struct WasmPolicyEngine {
    engine: Engine,
    module: Module,
}

#[cfg(feature = "wasm-policies")]
impl WasmPolicyEngine {
    /// Create engine with strict limits: no threads/SIMD, fuel metering.
    pub fn new(wasm_bytes: &[u8]) -> Result<Self> {
        let mut config = wasmtime::Config::new();
        config.wasm_multi_memory(false);
        config.wasm_threads(false);
        config.wasm_simd(false);
        config.consume_fuel(true);
        let engine =
            Engine::new(&config).map_err(|e| GuardRailError::PolicyEvaluation(e.to_string()))?;
        let module = Module::new(&engine, wasm_bytes)
            .map_err(|e| GuardRailError::PolicyEvaluation(format!("WASM compile: {}", e)))?;
        Ok(Self { engine, module })
    }

    /// Evaluate input JSON against the loaded WASM policy. Uses shared memory:
    /// write input at offset 0, call eval, then map return code to decision.
    /// Zero host functions (Linker with no func_wraps); out-of-fuel → Deny.
    pub fn evaluate(&self, input: &serde_json::Value) -> Result<WasmEvalResult> {
        let input_bytes = serde_json::to_vec(input)
            .map_err(|e| GuardRailError::PolicyEvaluation(e.to_string()))?;
        let mut store = Store::new(&self.engine, ());
        store
            .set_fuel(WASM_FUEL_CAP)
            .map_err(|e| GuardRailError::PolicyEvaluation(e.to_string()))?;

        let linker = Linker::new(&self.engine);
        let instance = linker
            .instantiate(&mut store, &self.module)
            .map_err(|e| GuardRailError::PolicyEvaluation(format!("instantiate: {}", e)))?;
        let memory = instance.get_memory(&mut store, "memory").ok_or_else(|| {
            GuardRailError::PolicyEvaluation("WASM module has no 'memory' export".into())
        })?;

        let base = 0usize;
        let len = input_bytes.len();
        if len > memory.data_size(&store) {
            return Err(GuardRailError::PolicyEvaluation(
                "Input exceeds WASM memory".into(),
            ));
        }
        memory
            .write(&mut store, base, &input_bytes)
            .map_err(|e| GuardRailError::PolicyEvaluation(e.to_string()))?;

        let eval_fn = instance
            .get_typed_func::<(i32, i32), i32>(&mut store, "eval")
            .or_else(|_| instance.get_typed_func::<(i32, i32), i32>(&mut store, "opa_eval"));
        let code = match eval_fn
            .map_err(|_| {
                GuardRailError::PolicyEvaluation("WASM missing eval/opa_eval export".into())
            })?
            .call(&mut store, (base as i32, len as i32))
        {
            Ok(c) => c,
            Err(e) => {
                let msg = e.to_string();
                return Err(GuardRailError::PolicyEvaluation(
                    if msg.contains("out of fuel") || msg.contains("consumed all fuel") {
                        "policy timeout (out of fuel)".into()
                    } else {
                        format!("eval: {}", msg)
                    },
                ));
            }
        };

        let data = memory.data_mut(&mut store);
        if base + len <= data.len() {
            data[base..base + len].fill(0);
        }

        let decision = match code {
            0 => guardrail_shared::Decision::Allow,
            1 => guardrail_shared::Decision::Deny,
            2 => guardrail_shared::Decision::RequireApproval,
            _ => guardrail_shared::Decision::Deny,
        };
        Ok(WasmEvalResult {
            decision,
            reasons: vec![],
            required_approvers: vec![],
        })
    }
}

#[cfg(not(feature = "wasm-policies"))]
pub struct WasmPolicyEngine;

#[cfg(not(feature = "wasm-policies"))]
impl WasmPolicyEngine {
    pub fn new(_wasm_bytes: &[u8]) -> Result<Self> {
        Err(GuardRailError::PolicyEvaluation(
            "wasm-policies feature not enabled".into(),
        ))
    }
    pub fn evaluate(&self, _input: &serde_json::Value) -> Result<WasmEvalResult> {
        Err(GuardRailError::PolicyEvaluation(
            "wasm-policies feature not enabled".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wasm_eval_result_serialization() {
        let r = WasmEvalResult {
            decision: guardrail_shared::Decision::Allow,
            reasons: vec![],
            required_approvers: vec![],
        };
        let _ = serde_json::to_string(&r).unwrap();
    }
}
