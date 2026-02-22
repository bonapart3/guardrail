#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${ROOT_DIR}"

FAILURES=0

run_step() {
	local label="$1"
	shift
	echo
	echo "==> ${label}"
	if "$@"; then
		echo "PASS: ${label}"
	else
		echo "FAIL: ${label}"
		FAILURES=$((FAILURES + 1))
	fi
}

run_optional_step() {
	local label="$1"
	local cmd="$2"
	echo
	echo "==> ${label}"
	if command -v "${cmd}" >/dev/null 2>&1; then
		shift 2
		if "$@"; then
			echo "PASS: ${label}"
		else
			echo "FAIL: ${label}"
			FAILURES=$((FAILURES + 1))
		fi
	else
		echo "SKIP: ${label} (${cmd} not installed)"
	fi
}

run_step "Rust fmt" cargo fmt --all -- --check
run_step "SQLx cache present (root workspace)" test -d .sqlx
run_step "SQLx cache present (backend workspace)" test -d backend/.sqlx
run_step "SQLx cache parity (root vs backend)" diff -qr .sqlx backend/.sqlx
run_step "Rust clippy (-D warnings, SQLX offline)" bash -lc "SQLX_OFFLINE=true cargo clippy --workspace --all-targets -- -D warnings"
run_step "Rust tests (SQLX offline)" bash -lc "SQLX_OFFLINE=true cargo test --workspace"

if [[ "${RUN_SQLX_PREPARE_CHECK:-0}" == "1" ]]; then
	echo
	echo "==> SQLx prepare --check (online mode)"
	if [[ -z "${DATABASE_URL:-}" ]]; then
		echo "SKIP: SQLx prepare --check (DATABASE_URL not set)"
	elif command -v cargo-sqlx >/dev/null 2>&1; then
		run_step "SQLx prepare --check (root workspace)" bash -lc "unset SQLX_OFFLINE && cargo sqlx prepare --workspace --check -- --all-targets"
		run_step "SQLx prepare --check (backend workspace)" bash -lc "cd backend && unset SQLX_OFFLINE && cargo sqlx prepare --workspace --check -- --all-targets"
	else
		echo "SKIP: SQLx prepare --check (cargo-sqlx not installed)"
	fi
fi

if [[ "${CARGO_NET_OFFLINE:-false}" == "true" ]]; then
	echo
	echo "SKIP: cargo audit (CARGO_NET_OFFLINE=true)"
else
	run_optional_step "cargo audit" cargo-audit cargo audit
fi

run_optional_step "cargo deny (advisories + bans + sources)" cargo-deny cargo deny -L error check advisories bans sources
run_optional_step "cargo geiger (unsafe inventory)" cargo-geiger cargo geiger --workspace --all-features

if command -v opa >/dev/null 2>&1 && command -v regal >/dev/null 2>&1; then
	run_step "OPA/Rego lint + tests (>=90% each pack)" bash scripts/security/run_rego_policy_checks.sh
else
	echo
	echo "SKIP: OPA/Rego lint + tests (requires both opa and regal)"
fi

if command -v anchor >/dev/null 2>&1; then
	run_step "Anchor tests" bash -lc "cd contracts/solana && anchor test"
else
	echo
	echo "SKIP: Anchor tests (anchor CLI not installed)"
fi

if [[ "${RUN_FUZZ:-0}" == "1" ]]; then
	run_optional_step "cargo fuzz policy_eval" cargo-fuzz bash -lc "cd backend/fuzz && cargo fuzz run policy_eval -- -max_total_time=${FUZZ_SECONDS:-300}"
	run_optional_step "cargo fuzz solana_anchor" cargo-fuzz bash -lc "cd backend/fuzz && cargo fuzz run solana_anchor -- -max_total_time=${FUZZ_SECONDS:-300}"
	run_optional_step "cargo fuzz vc_verification" cargo-fuzz bash -lc "cd backend/fuzz && cargo fuzz run vc_verification -- -max_total_time=${FUZZ_SECONDS:-300}"
fi

echo
if [[ "${FAILURES}" -eq 0 ]]; then
	echo "Self-audit completed with no failed checks."
	exit 0
fi

echo "Self-audit completed with ${FAILURES} failed checks."
exit 1
