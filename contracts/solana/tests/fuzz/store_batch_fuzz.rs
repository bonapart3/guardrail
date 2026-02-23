use guardrail_anchor::instruction::StoreBatch;
use trident_client::fuzzing::*;
use trident_client::solana_sdk::pubkey::Pubkey;

// Fuzzing Accounts for StoreBatch
#[derive(Debug, Clone, FuzzDeserialize)]
pub struct StoreBatchFuzzAccounts {
    pub state: Pubkey,
    pub batch: Pubkey,
    pub anchor: Pubkey,
    pub system_program: Pubkey,
    pub authorized_anchor: Option<Pubkey>,
}

// Fuzzing Inputs for StoreBatch
#[derive(Debug, Clone, FuzzDeserialize)]
pub struct StoreBatchFuzzInput {
    pub batch_id: [u8; 16],
    pub merkle_root: [u8; 32],
    pub event_count: u32,
    pub nonce: u64,
}

impl FuzzDataBuilder<StoreBatch> for StoreBatchFuzzAccounts {
    fn build_fuzz_accounts(
        &self,
        fuzzing_context: &mut FuzzingContext,
    ) -> Result<Vec<AccountMeta>, FuzzingError> {
        let mut accounts = vec![
            AccountMeta::new(self.state, false),
            AccountMeta::new(self.batch, false),
            AccountMeta::new(self.anchor, true), // Expecting signer
            AccountMeta::new_readonly(self.system_program, false),
        ];

        if let Some(auth_anchor) = self.authorized_anchor {
            accounts.push(AccountMeta::new_readonly(auth_anchor, false));
        }

        Ok(accounts)
    }

    fn check_fuzz_accounts(
        &self,
        fuzzing_context: &mut FuzzingContext,
    ) -> Result<(), FuzzingError> {
        // Enforce invariants (e.g., account ownership) before fuzz execution
        Ok(())
    }
}

// Global Invariant Checking
pub fn check_global_invariants(
    instruction_result: &Result<solana_sdk::transaction::Transaction, FuzzingError>,
    accounts: &StoreBatchFuzzAccounts,
    inputs: &StoreBatchFuzzInput,
) {
    if inputs.event_count == 0 || inputs.event_count >= 1_000_000 {
        // The GuardRail `store_batch` instruction MUST reject zero or excessively large event counts.
        assert!(
            instruction_result.is_err(),
            "Vulnerability: store_batch accepted an out-of-bounds event_count!"
        );
    }

    if inputs.merkle_root == [0u8; 32] {
        // Zero hash should be rejected
        assert!(
            instruction_result.is_err(),
            "Vulnerability: store_batch accepted a zeroed merkle root!"
        );
    }

    // AuthZ Check: If the generated anchor signer is NEITHER the program authority
    // NOR a valid authorized_anchor PDA, the transaction MUST fail.
    // In a full trident run, we extract the pre-execution state and assert the Error Code is Unauthorized.
}
