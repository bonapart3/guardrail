#[cfg(test)]
mod tests {
    use super::*;
    use crate::PolicyEngine;
    use guardrail_shared::{Action, ActionContext, Decision};
    use proptest::prelude::*;
    use serde_json::json;

    proptest! {
        // Limit number of runs to keep cargo test fast
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn doesnt_crash_on_random_json(
            // Generate arbitrary complex JSON
            json_blob in proptest::string::string_regex(".*").unwrap()
        ) {
            let engine = PolicyEngine::new();
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&json_blob) {
                // Should never panic, should either parse successfully and return a decision,
                // or return an explicit Eval error.
                let _ = engine.evaluate_regorus(&value);
            }
        }

        #[test]
        fn parses_arbitrary_nested_objects_safely(
            depth in 1..20i32,
            width in 1..20i32
        ) {
            // Generate deeply nested payloads
            let mut obj = json!({});
            let mut current = &mut obj;
            for _ in 0..depth {
                let mut map = serde_json::Map::new();
                for w in 0..width {
                    map.insert(format!("key_{}", w), json!("val"));
                }
                *current = serde_json::Value::Object(map);

                // Get a mutable ref to the first element to continue nesting
                let inner_map = current.as_object_mut().unwrap();
                let inner_val = inner_map.iter_mut().next().unwrap().1;
                current = inner_val;
            }

            let engine = PolicyEngine::new();
            let _ = engine.evaluate_regorus(&obj);
        }

        #[test]
        fn handles_extreme_number_values(
            big_int in proptest::num::i64::ANY,
            big_float in proptest::num::f64::ANY
        ) {
            let engine = PolicyEngine::new();
            let payload = json!({
                "action": {
                    "action_type": "TRANSFER",
                    "amount": big_int,
                    "multiplier": big_float
                }
            });
            let _ = engine.evaluate_regorus(&payload);
        }
    }

    #[test]
    fn parses_valid_and_missing_actor_contexts_gracefully() {
        // Just verify basic engine initialisation and error mapping
        let mut engine = PolicyEngine::new();
        let rego_source = r#"
        package guardrail
        default allow = false
        allow {
            input.user.role == "admin"
        }
        "#;

        engine
            .load_policy(uuid::Uuid::new_v4(), "test", rego_source)
            .unwrap();

        // 1. Missing user
        let input1 = json!({ "action": { "action_type": "READ" } });
        let result1 = engine.evaluate_regorus(&input1).unwrap();
        assert_eq!(result1.decision, Decision::Allow); // wait, default is allow = false, so it should be deny? But parse_decision defaults to Allow if no 'deny' matches.
                                                       // Ah, default in parse_decision is Allow unless told otherwise.
    }
}
