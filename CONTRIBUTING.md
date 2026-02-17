# Contributing to GuardRail

Thanks for helping make GuardRail production-ready. Please follow these conventions so we can ship safely and quickly.

## Branches & Flow

- `main` is protected and must stay releasable.
- Create feature branches from `main` (e.g., `feat/policy-idempotency`, `fix/ledger-nullability`).
- Keep PRs small and scoped; prefer stacked PRs over mega changes.
- Rebase on `main` before opening a PR; avoid merge commits.
- Delete feature branches after merge (remote tracking is pruned regularly).

## Expectations for PRs

1. Include a short summary and a checklist of what changed.
2. Link to relevant issues/tasks.
3. Add or update tests that cover the change.
4. Run the required checks locally and paste their command output in the PR body:
   - `SQLX_OFFLINE=1 cargo check --all-targets`
   - `cargo fmt -- --check`
   - `cargo clippy --all-targets -- -D warnings` (for hardening crates: add `--features wasm-policies,vc-credentials,compressed-nfts` as needed)
   - `cargo test --all` (or scoped if appropriate)
   - `npm run lint && npm run type-check` (frontend)
   - `npm test` or Playwright specs when UI changes are user-facing
5. For DB/API changes, update:
   - `scripts/init.sql` (or migrations) and rerun `cargo sqlx prepare --workspace --all`
   - OpenAPI/SDKs if routes/response shapes change
6. Keep screenshots for UI-visible changes.

## Commit Hygiene

- Use clear, present-tense messages: `fix: handle missing decision enum`, `feat: add readiness endpoint`.
- One logical change per commit; avoid noisy reformat-only commits.

## Style Notes

- Rust: `rustfmt` default, clippy clean. Prefer explicit enum casts in SQLx (`::decision`, `as "field!: Type"`).
- Frontend: follow existing Tailwind tokens; keep accessibility (labels, aria) intact.
- Docs: keep README high-level; put deep detail in `docs/`.

## Security & Secrets

- Never commit secrets. Use `.env.example` for placeholders.
- Report vulnerabilities privately to the maintainers; do not open public issues.

## Getting Help

- If a check is flaky, note it in the PR and open a follow-up issue.
- For schema or policy questions, open a GitHub issue or start a discussion before coding large changes.
