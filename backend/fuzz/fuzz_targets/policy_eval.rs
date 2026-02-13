#![no_main]
use libfuzzer_sys::fuzz_target;
use policy_engine::fuzz_eval_input;

fuzz_target!(|data: &[u8]| {
    // Fuzz policy engine input shapes (identity, action, context).
    let _ = fuzz_eval_input(data);
});
