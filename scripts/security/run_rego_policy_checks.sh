#!/usr/bin/env bash
set -euo pipefail

POLICY_DIR="${1:-backend/policy-engine/policy-packs}"
TEST_DIR="${2:-${POLICY_DIR}/tests}"
COVERAGE_THRESHOLD="${COVERAGE_THRESHOLD:-90}"

if ! command -v opa >/dev/null 2>&1; then
	echo "ERROR: opa is required. Install from https://www.openpolicyagent.org/docs/latest/#running-opa"
	exit 1
fi

if ! command -v regal >/dev/null 2>&1; then
	echo "ERROR: regal is required. Install from https://docs.styra.com/regal"
	exit 1
fi

if [[ ! -d "${POLICY_DIR}" ]]; then
	echo "ERROR: policy directory not found: ${POLICY_DIR}"
	exit 1
fi

if [[ ! -d "${TEST_DIR}" ]]; then
	echo "ERROR: test directory not found: ${TEST_DIR}"
	exit 1
fi

echo "==> Rego lint"
regal lint "${POLICY_DIR}" "${TEST_DIR}"

mapfile -t policy_files < <(find "${POLICY_DIR}" -maxdepth 1 -type f -name "*.rego" | sort)
if [[ "${#policy_files[@]}" -eq 0 ]]; then
	echo "ERROR: no policy packs found in ${POLICY_DIR}"
	exit 1
fi

for policy_file in "${policy_files[@]}"; do
	policy_name="$(basename "${policy_file}" .rego)"
	test_file="${TEST_DIR}/${policy_name}_test.rego"

	if [[ ! -f "${test_file}" ]]; then
		echo "ERROR: missing test file for ${policy_name}: ${test_file}"
		exit 1
	fi

	echo "==> Formatting check: ${policy_name}"
	opa fmt --fail "${policy_file}" "${test_file}"

	echo "==> Unit + coverage check (${COVERAGE_THRESHOLD}%): ${policy_name}"
	opa test "${policy_file}" "${test_file}" --coverage --threshold "${COVERAGE_THRESHOLD}" --format pretty
done

echo "Rego policy checks completed."
