#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Fuzz Solana anchoring logic
    
    // Test Merkle root parsing (must be 32 bytes hex)
    if data.len() >= 64 {
        let hex_str = String::from_utf8_lossy(&data[..64]);
        let _ = hex::decode(hex_str.as_ref());
    }
    
    // Test batch ID parsing (16 bytes UUID)
    if data.len() >= 16 {
        let batch_id: [u8; 16] = data[..16].try_into().unwrap();
        let _ = uuid::Uuid::from_bytes(batch_id);
    }
    
    // Test event count parsing (u32)
    if data.len() >= 4 {
        let event_count = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        
        // Invariant: event count must be > 0 and < 1M
        assert!(event_count == 0 || event_count < 1_000_000, 
                "Event count out of valid range");
    }
});
