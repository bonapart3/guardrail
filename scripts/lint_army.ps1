Write-Host "Deploying Grammar and Lint Army..."
# Fix rust fluff
$env:SQLX_OFFLINE="true"
cargo clippy --workspace --fix --allow-dirty --allow-no-vcs

# Run markdown linters (auto-fix where possible)
npx --yes markdownlint-cli "docs/**/*.md" --fix

# Run spell checker
npx --yes cspell "docs/**/*.md"

Write-Host "Army finished its tour of duty."
