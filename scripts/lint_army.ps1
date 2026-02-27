i Write-Host "Deploying Grammar and Lint"
# 
$env:SQLX_OFFLINE="true"
cargo clippy --workspace --fix --allow-dirty --allow-no-vcs

# Run markdown linters 
npx --yes markdownlint-cli "docs/**/*.md" --fix

# Run spell checker
npx --yes cspell "docs/**/*.md"

Write-Host "Army finished its tour of duty."
