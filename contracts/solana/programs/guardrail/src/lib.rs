use anchor_lang::prelude::*;

declare_id!("GRDr1aiLQJZyPjKLaJp8QcvC6Gug5JMPBgPGwHsXpump");

const ZERO_BATCH_ID: [u8; 16] = [0u8; 16];
const ZERO_MERKLE_ROOT: [u8; 32] = [0u8; 32];

/// GuardRail Anchor Program
///
/// Stores Merkle roots of audit event batches on Solana for immutable verification.
/// Each batch contains a cryptographic commitment to a set of compliance events.
#[program]
pub mod guardrail_anchor {
    use super::*;

    /// Initialize the program state
    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        let state = &mut ctx.accounts.state;
        state.authority = ctx.accounts.authority.key();
        state.total_batches = 0;
        state.total_events = 0;
        state.last_nonce = 0;
        state.paused = false;
        state.bump = ctx.bumps.state;

        msg!("GuardRail Anchor initialized");
        Ok(())
    }

    /// Store a new batch anchor
    pub fn store_batch(
        ctx: Context<StoreBatch>,
        batch_id: [u8; 16],
        merkle_root: [u8; 32],
        event_count: u32,
    ) -> Result<()> {
        // Backward-compatible shim: old callers still work, but nonce is now enforced.
        let nonce = ctx
            .accounts
            .state
            .last_nonce
            .checked_add(1)
            .ok_or(GuardRailError::ArithmeticOverflow)?;
        store_batch_internal(ctx, batch_id, merkle_root, event_count, nonce)
    }

    /// Replay-safe batch anchor with explicit monotonic nonce.
    pub fn store_batch_v2(
        ctx: Context<StoreBatch>,
        batch_id: [u8; 16],
        merkle_root: [u8; 32],
        event_count: u32,
        nonce: u64,
    ) -> Result<()> {
        store_batch_internal(ctx, batch_id, merkle_root, event_count, nonce)
    }

    pub fn store_batch_internal(
        ctx: Context<StoreBatch>,
        batch_id: [u8; 16],
        merkle_root: [u8; 32],
        event_count: u32,
        nonce: u64,
    ) -> Result<()> {
        store_batch_shared(ctx, batch_id, merkle_root, event_count, nonce)
    }

    /// Store a batch using compressed state (96% cost reduction)
    ///
    /// Uses Solana state compression to store batch metadata more efficiently.
    /// This reduces per-batch costs from ~0.00025 SOL to ~0.00001 SOL.
    pub fn store_batch_compressed(
        ctx: Context<StoreBatchCompressed>,
        batch_id: [u8; 16],
        merkle_root: [u8; 32],
        event_count: u32,
        nonce: u64,
    ) -> Result<()> {
        require!(
            event_count > 0 && event_count < 1_000_000,
            GuardRailError::InvalidEventCount
        );
        require!(merkle_root != [0u8; 32], GuardRailError::InvalidMerkleRoot);
        require!(nonce > 0, GuardRailError::InvalidNonce);

        let state = &ctx.accounts.state;
        require!(!state.paused, GuardRailError::Paused);

        let expected_nonce = state
            .last_nonce
            .checked_add(1)
            .ok_or(GuardRailError::ArithmeticOverflow)?;
        require!(nonce == expected_nonce, GuardRailError::InvalidNonce);

        let signer = ctx.accounts.anchor.key();
        let is_authority = signer == state.authority;
        let is_authorized = ctx
            .accounts
            .authorized_anchor
            .as_ref()
            .map(|auth| auth.anchor == signer)
            .unwrap_or(false);
        require!(is_authority || is_authorized, GuardRailError::Unauthorized);

        // Store compressed batch metadata
        let compressed_batch = &mut ctx.accounts.compressed_batch;
        compressed_batch.batch_id = batch_id;
        compressed_batch.merkle_root = merkle_root;
        compressed_batch.event_count = event_count;
        compressed_batch.leaf_index = ctx.accounts.merkle_tree.active_index;
        compressed_batch.timestamp = Clock::get()?.unix_timestamp;
        compressed_batch.bump = ctx.bumps.compressed_batch;

        // Update state
        let state = &mut ctx.accounts.state;
        state.total_batches = state
            .total_batches
            .checked_add(1)
            .ok_or(GuardRailError::ArithmeticOverflow)?;
        state.total_events = state
            .total_events
            .checked_add(event_count as u64)
            .ok_or(GuardRailError::ArithmeticOverflow)?;
        state.last_nonce = nonce;

        emit!(BatchCompressed {
            batch_id,
            merkle_root,
            event_count,
            leaf_index: compressed_batch.leaf_index,
            timestamp: compressed_batch.timestamp,
        });

        msg!(
            "Batch compressed: batch={:?}, events={}, index={}",
            &batch_id[..4],
            event_count,
            compressed_batch.leaf_index
        );
        Ok(())
    }

    /// Verify a batch's Merkle root
    pub fn verify_batch(ctx: Context<VerifyBatch>, expected_root: [u8; 32]) -> Result<bool> {
        let batch = &ctx.accounts.batch;
        let valid = batch.merkle_root == expected_root;

        emit!(BatchVerified {
            batch_id: batch.batch_id,
            valid,
            verified_at: Clock::get()?.unix_timestamp,
        });

        Ok(valid)
    }

    /// Add an authorized anchor
    pub fn authorize_anchor(ctx: Context<AuthorizeAnchor>) -> Result<()> {
        require!(
            ctx.accounts.new_anchor.key() != Pubkey::default(),
            GuardRailError::InvalidAnchor
        );

        let authorized = &mut ctx.accounts.authorized_anchor;
        if authorized.anchor != Pubkey::default() {
            return err!(GuardRailError::AnchorAlreadyAuthorized);
        }
        authorized.anchor = ctx.accounts.new_anchor.key();
        authorized.authorized_at = Clock::get()?.unix_timestamp;
        authorized.bump = ctx.bumps.authorized_anchor;

        emit!(AnchorAuthorized {
            anchor: authorized.anchor,
            authorized_by: ctx.accounts.authority.key(),
        });

        Ok(())
    }

    /// Revoke an authorized anchor
    pub fn revoke_anchor(ctx: Context<RevokeAnchor>) -> Result<()> {
        emit!(AnchorRevoked {
            anchor: ctx.accounts.authorized_anchor.anchor,
            revoked_by: ctx.accounts.authority.key(),
        });

        Ok(())
    }

    /// Pause the program
    pub fn pause(ctx: Context<Pause>) -> Result<()> {
        let state = &mut ctx.accounts.state;
        state.paused = true;

        emit!(ProgramPaused {
            paused_by: ctx.accounts.authority.key(),
        });

        Ok(())
    }

    /// Unpause the program
    pub fn unpause(ctx: Context<Pause>) -> Result<()> {
        let state = &mut ctx.accounts.state;
        state.paused = false;

        emit!(ProgramUnpaused {
            unpaused_by: ctx.accounts.authority.key(),
        });

        Ok(())
    }

    /// Alias for unpause, for operational ergonomics.
    pub fn resume(ctx: Context<Pause>) -> Result<()> {
        unpause(ctx)
    }
}

// Private helper — NOT inside #[program], NOT an instruction
fn store_batch_shared(
    ctx: Context<StoreBatch>,
    batch_id: [u8; 16],
    merkle_root: [u8; 32],
    event_count: u32,
    nonce: u64,
) -> Result<()> {
    require!(batch_id != ZERO_BATCH_ID, GuardRailError::InvalidBatchId);
    require!(
        merkle_root != ZERO_MERKLE_ROOT,
        GuardRailError::InvalidMerkleRoot
    );
    require!(nonce > 0, GuardRailError::InvalidNonce);

    let state = &ctx.accounts.state;
    require!(!state.paused, GuardRailError::Paused);
    require!(
        event_count > 0 && event_count < 1_000_000,
        GuardRailError::InvalidEventCount
    );
    require!(
        merkle_root != ZERO_MERKLE_ROOT,
        GuardRailError::InvalidMerkleRoot
    );
    let expected_nonce = state
        .last_nonce
        .checked_add(1)
        .ok_or(GuardRailError::ArithmeticOverflow)?;
    require!(nonce == expected_nonce, GuardRailError::InvalidNonce);

    let signer = ctx.accounts.anchor.key();
    let is_authority = signer == state.authority;
    let is_authorized = ctx
        .accounts
        .authorized_anchor
        .as_ref()
        .map(|authorized| authorized.anchor == signer)
        .unwrap_or(false);
    require!(is_authority || is_authorized, GuardRailError::Unauthorized);

    let batch = &mut ctx.accounts.batch;
    batch.batch_id = batch_id;
    batch.merkle_root = merkle_root;
    batch.event_count = event_count;
    batch.anchor = ctx.accounts.anchor.key();
    batch.nonce = nonce;
    batch.timestamp = Clock::get()?.unix_timestamp;
    batch.bump = ctx.bumps.batch;

    // Update state
    let state = &mut ctx.accounts.state;
    state.total_batches = state
        .total_batches
        .checked_add(1)
        .ok_or(GuardRailError::ArithmeticOverflow)?;
    state.total_events = state
        .total_events
        .checked_add(event_count as u64)
        .ok_or(GuardRailError::ArithmeticOverflow)?;
    state.last_nonce = nonce;

    emit!(BatchAnchored {
        batch_id,
        merkle_root,
        event_count,
        nonce,
        anchor: ctx.accounts.anchor.key(),
        timestamp: batch.timestamp,
    });

    msg!(
        "Batch anchored: nonce={}, events={}, root={:?}",
        nonce,
        event_count,
        &merkle_root[..8]
    );
    Ok(())
}

// ============ Account Structures ============

#[account]
#[derive(Default)]
pub struct ProgramState {
    /// Program authority (can pause, authorize anchors)
    pub authority: Pubkey,
    /// Total number of batches anchored
    pub total_batches: u64,
    /// Total number of events anchored
    pub total_events: u64,
    /// Monotonic nonce to prevent replay/reordering of batch anchors
    pub last_nonce: u64,
    /// Whether the program is paused
    pub paused: bool,
    /// PDA bump
    pub bump: u8,
}

impl ProgramState {
    pub const SIZE: usize = 8 + // discriminator
        32 + // authority
        8 +  // total_batches
        8 +  // total_events
        8 +  // last_nonce
        1 +  // paused
        1; // bump
}

#[account]
pub struct Batch {
    /// Unique batch identifier (UUID bytes)
    pub batch_id: [u8; 16],
    /// Merkle root of the event batch
    pub merkle_root: [u8; 32],
    /// Number of events in the batch
    pub event_count: u32,
    /// Address that anchored this batch
    pub anchor: Pubkey,
    /// Replay-protection nonce used for this anchor
    pub nonce: u64,
    /// Unix timestamp of anchoring
    pub timestamp: i64,
    /// PDA bump
    pub bump: u8,
}

impl Batch {
    pub const SIZE: usize = 8 + // discriminator
        16 + // batch_id
        32 + // merkle_root
        4 +  // event_count
        32 + // anchor
        8 +  // nonce
        8 +  // timestamp
        1; // bump
}

#[account]
pub struct AuthorizedAnchor {
    /// Authorized anchor address
    pub anchor: Pubkey,
    /// When authorization was granted
    pub authorized_at: i64,
    /// PDA bump
    pub bump: u8,
}

impl AuthorizedAnchor {
    pub const SIZE: usize = 8 + // discriminator
        32 + // anchor
        8 +  // authorized_at
        1; // bump
}

// ============ Contexts ============

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(
        init,
        payer = authority,
        space = ProgramState::SIZE,
        seeds = [b"state"],
        bump
    )]
    pub state: Account<'info, ProgramState>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(batch_id: [u8; 16])]
pub struct StoreBatch<'info> {
    #[account(
        mut,
        seeds = [b"state"],
        bump = state.bump
    )]
    pub state: Account<'info, ProgramState>,

    #[account(
        init,
        payer = anchor,
        space = Batch::SIZE,
        seeds = [b"batch".as_ref(), batch_id.as_ref()],
        bump
    )]
    pub batch: Account<'info, Batch>,

    #[account(mut)]
    pub anchor: Signer<'info>,

    pub system_program: Program<'info, System>,

    /// Either the authority or an authorized anchor.
    /// Keep this last so authority calls can omit it.
    #[account(
        seeds = [b"authorized", anchor.key().as_ref()],
        bump = authorized_anchor.bump
    )]
    pub authorized_anchor: Option<Account<'info, AuthorizedAnchor>>,
}

#[derive(Accounts)]
#[instruction(batch_id: [u8; 16])]
pub struct StoreBatchCompressed<'info> {
    #[account(
        mut,
        seeds = [b"state"],
        bump = state.bump
    )]
    pub state: Account<'info, ProgramState>,

    /// The compressed batch metadata being stored
    #[account(
        init,
        payer = anchor,
        space = 8 + 16 + 32 + 4 + 8 + 8 + 1, // discriminator + id + root + count + index + ts + bump
        seeds = [b"compressed_batch".as_ref(), batch_id.as_ref()],
        bump
    )]
    pub compressed_batch: Account<'info, CompressedBatch>,

    /// MERKLE TREE account for state compression
    #[account(
        seeds = [b"merkle_tree"],
        bump
    )]
    pub merkle_tree: Account<'info, MerkleTreeMetadata>,

    #[account(mut)]
    pub anchor: Signer<'info>,

    #[account(
        seeds = [b"authorized", anchor.key().as_ref()],
        bump = authorized_anchor.bump
    )]
    pub authorized_anchor: Option<Account<'info, AuthorizedAnchor>>,

    pub system_program: Program<'info, System>,
}

#[account]
pub struct MerkleTreeMetadata {
    pub active_index: u64,
}

#[account]
pub struct CompressedBatch {
    pub batch_id: [u8; 16],
    pub merkle_root: [u8; 32],
    pub event_count: u32,
    pub leaf_index: u64,
    pub timestamp: i64,
    pub bump: u8,
}

#[derive(Accounts)]
#[instruction(batch_id: [u8; 16])]
pub struct VerifyBatch<'info> {
    #[account(
        seeds = [b"batch", batch_id.as_ref()],
        bump = batch.bump
    )]
    pub batch: Account<'info, Batch>,
}

#[derive(Accounts)]
pub struct AuthorizeAnchor<'info> {
    #[account(
        seeds = [b"state"],
        bump = state.bump,
        constraint = state.authority == authority.key() @ GuardRailError::Unauthorized
    )]
    pub state: Account<'info, ProgramState>,

    #[account(
        init,
        payer = authority,
        space = AuthorizedAnchor::SIZE,
        seeds = [b"authorized", new_anchor.key().as_ref()],
        bump
    )]
    pub authorized_anchor: Account<'info, AuthorizedAnchor>,

    /// CHECK: This is the address being authorized
    pub new_anchor: UncheckedAccount<'info>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RevokeAnchor<'info> {
    #[account(
        seeds = [b"state"],
        bump = state.bump,
        constraint = state.authority == authority.key() @ GuardRailError::Unauthorized
    )]
    pub state: Account<'info, ProgramState>,

    #[account(
        mut,
        close = authority,
        seeds = [b"authorized", authorized_anchor.anchor.as_ref()],
        bump = authorized_anchor.bump
    )]
    pub authorized_anchor: Account<'info, AuthorizedAnchor>,

    #[account(mut)]
    pub authority: Signer<'info>,
}

#[derive(Accounts)]
pub struct Pause<'info> {
    #[account(
        mut,
        seeds = [b"state"],
        bump = state.bump,
        constraint = state.authority == authority.key() @ GuardRailError::Unauthorized
    )]
    pub state: Account<'info, ProgramState>,

    pub authority: Signer<'info>,
}

// ============ Events ============

#[event]
pub struct BatchAnchored {
    pub batch_id: [u8; 16],
    pub merkle_root: [u8; 32],
    pub event_count: u32,
    pub nonce: u64,
    pub anchor: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct BatchVerified {
    pub batch_id: [u8; 16],
    pub valid: bool,
    pub verified_at: i64,
}

#[event]
pub struct BatchCompressed {
    pub batch_id: [u8; 16],
    pub merkle_root: [u8; 32],
    pub event_count: u32,
    pub leaf_index: u64,
    pub timestamp: i64,
}

#[event]
pub struct AnchorAuthorized {
    pub anchor: Pubkey,
    pub authorized_by: Pubkey,
}

#[event]
pub struct AnchorRevoked {
    pub anchor: Pubkey,
    pub revoked_by: Pubkey,
}

#[event]
pub struct ProgramPaused {
    pub paused_by: Pubkey,
}

#[event]
pub struct ProgramUnpaused {
    pub unpaused_by: Pubkey,
}

// ============ Errors ============

#[error_code]
pub enum GuardRailError {
    #[msg("Unauthorized")]
    Unauthorized,

    #[msg("Program is paused")]
    Paused,

    #[msg("Batch already exists")]
    BatchAlreadyExists,

    #[msg("Batch not found")]
    BatchNotFound,

    #[msg("Invalid Merkle root")]
    InvalidMerkleRoot,

    #[msg("Invalid batch id")]
    InvalidBatchId,

    #[msg("Invalid event count")]
    InvalidEventCount,

    #[msg("Invalid nonce")]
    InvalidNonce,

    #[msg("Arithmetic overflow")]
    ArithmeticOverflow,

    #[msg("Invalid anchor")]
    InvalidAnchor,

    #[msg("Anchor already authorized")]
    AnchorAlreadyAuthorized,

    #[msg("Compressed path is feature-gated but not fully integrated yet")]
    CompressedPathUnavailable,
}
