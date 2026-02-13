#![no_main]
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

fuzz_target!(|data: &[u8]| {
    // Fuzz VC verification logic
    
    if let Ok(credential) = serde_json::from_slice::<Value>(data) {
        // Test required fields
        let required_fields = ["@context", "type", "issuer", "credentialSubject"];
        
        for field in required_fields {
            let _ = credential.get(field);
        }
        
        // Test DID parsing
        if let Some(issuer) = credential.get("issuer").and_then(|v| v.as_str()) {
            // DIDs should start with "did:"
            if issuer.starts_with("did:") {
                let parts: Vec<&str> = issuer.split(':').collect();
                // Valid DID format: did:method:identifier
                assert!(parts.len() >= 3, "Invalid DID format");
            }
        }
        
        // Test credential subject ID
        if let Some(subject) = credential.get("credentialSubject") {
            if let Some(id) = subject.get("id").and_then(|v| v.as_str()) {
                if id.starts_with("did:") {
                    let parts: Vec<&str> = id.split(':').collect();
                    assert!(parts.len() >= 3, "Invalid subject DID format");
                }
            }
        }
    }
});
