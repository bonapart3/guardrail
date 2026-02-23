import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { GuardrailAnchor } from "../target/types/guardrail_anchor";
import { expect } from "chai";
import { Keypair, PublicKey, SystemProgram } from "@solana/web3.js";

describe("guardrail", () => {
  // Configure the client to use the local cluster.
  anchor.setProvider(anchor.AnchorProvider.env());

  const program = anchor.workspace.GuardrailAnchor as Program<GuardrailAnchor>;
  const provider = anchor.getProvider();

  let statePda: PublicKey;
  let stateBump: number;

  before(async () => {
    [statePda, stateBump] = await PublicKey.findProgramAddress(
      [Buffer.from("state")],
      program.programId
    );
  });

  it("Is initialized!", async () => {
    const tx = await program.methods
      .initialize()
      .accounts({
        state: statePda,
        authority: provider.publicKey,
        systemProgram: SystemProgram.programId,
      })
      .rpc();
    
    const state = await program.account.programState.fetch(statePda);
    expect(state.authority.toBase58()).to.equal(provider.publicKey.toBase58());
    expect(state.paused).to.be.false;
  });

  it("Anchoress a batch!", async () => {
    const batchId = Array.from(Buffer.alloc(16, 1));
    const merkleRoot = Array.from(Buffer.alloc(32, 2));
    const eventCount = 100;

    const [batchPda] = await PublicKey.findProgramAddress(
      [Buffer.from("batch"), Buffer.from(batchId)],
      program.programId
    );

    await program.methods
      .storeBatch(batchId, merkleRoot, eventCount)
      .accounts({
        state: statePda,
        batch: batchPda,
        anchor: provider.publicKey,
        systemProgram: SystemProgram.programId,
        authorizedAnchor: null, 
      })
      .rpc();

    const batch = await program.account.batch.fetch(batchPda);
    expect(batch.eventCount).to.equal(eventCount);
    expect(Buffer.from(batch.merkleRoot)).to.deep.equal(Buffer.from(merkleRoot));
  });

  it("Rejects zero root", async () => {
    const batchId = Array.from(Buffer.alloc(16, 2));
    const merkleRoot = Array.from(Buffer.alloc(32, 0));
    const eventCount = 100;

    const [batchPda] = await PublicKey.findProgramAddress(
      [Buffer.from("batch"), Buffer.from(batchId)],
      program.programId
    );

    try {
      await program.methods
        .storeBatch(batchId, merkleRoot, eventCount)
        .accounts({
          state: statePda,
          batch: batchPda,
          anchor: provider.publicKey,
          systemProgram: SystemProgram.programId,
          authorizedAnchor: null,
        })
        .rpc();
      expect.fail("Should have failed with InvalidMerkleRoot");
    } catch (e) {
      expect(e.message).to.contain("Invalid Merkle root");
    }
  });

  it("Rejects oversized batch", async () => {
    const batchId = Array.from(Buffer.alloc(16, 3));
    const merkleRoot = Array.from(Buffer.alloc(32, 3));
    const eventCount = 1_000_001;

    const [batchPda] = await PublicKey.findProgramAddress(
      [Buffer.from("batch"), Buffer.from(batchId)],
      program.programId
    );

    try {
      await program.methods
        .storeBatch(batchId, merkleRoot, eventCount)
        .accounts({
          state: statePda,
          batch: batchPda,
          anchor: provider.publicKey,
          systemProgram: SystemProgram.programId,
          authorizedAnchor: null,
        })
        .rpc();
      expect.fail("Should have failed with InvalidEventCount");
    } catch (e) {
      expect(e.message).to.contain("Invalid event count");
    }
  });

  it("Blocks unauthorized anchor", async () => {
    const unauthorized = Keypair.generate();
    const batchId = Array.from(Buffer.alloc(16, 4));
    const merkleRoot = Array.from(Buffer.alloc(32, 4));
    const eventCount = 100;

    const [batchPda] = await PublicKey.findProgramAddress(
      [Buffer.from("batch"), Buffer.from(batchId)],
      program.programId
    );

    // Give some SOL to unauthorized
    const airtx = await provider.connection.requestAirdrop(unauthorized.publicKey, 1000000000);
    await provider.connection.confirmTransaction(airtx);

    try {
      await program.methods
        .storeBatch(batchId, merkleRoot, eventCount)
        .accounts({
          state: statePda,
          batch: batchPda,
          anchor: unauthorized.publicKey,
          systemProgram: SystemProgram.programId,
          authorizedAnchor: null,
        })
        .signers([unauthorized])
        .rpc();
      expect.fail("Should have failed with Unauthorized");
    } catch (e) {
      expect(e.message).to.contain("Unauthorized");
    }
  });
});
