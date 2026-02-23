#!/bin/bash
set -e

echo "========================================================="
echo "        GUARDRAIL DUAL-CHAIN SIMULATION SUITE            "
echo "========================================================="

echo "\n[1/4] Starting Local Dual-Chain Simulators (Anvil + Solana)..."
cd ../../infrastructure/testing
docker-compose -f docker-compose.dual-chain.yml up -d

# Wait for RPCs to become responsive
echo "\nWaiting for RPC endpoints to initialize..."
while ! curl -s http://localhost:8545 > /dev/null; do sleep 1; done
while ! curl -s http://localhost:8899 > /dev/null; do sleep 1; done

echo "\n[2/4] Deploying Local Ethereum Anchor Contract..."
# Assuming foundry is installed
# forge create ...

echo "\n[3/4] Initializing Solana Anchor State..."
# Create a local keypair, airdrop SOL, initialize program
# solana airdrop 100 ...

echo "\n[4/4] Executing Dual-Chain Integration Vectors..."
cd ../../backend/chain-anchor
cargo test --test dual_chain_verifier -- --ignored

echo "\n[Teardown] Shutting down simulation suite..."
cd ../../infrastructure/testing
docker-compose -f docker-compose.dual-chain.yml down
echo "Done!"
