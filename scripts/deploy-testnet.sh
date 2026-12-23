#!/usr/bin/env bash
# Builds the contract, deploys it to Stellar testnet and prints the contract ID.
#
# Usage: scripts/deploy-testnet.sh <identity> [min_notice]
#
# <identity> is a key already saved in the Stellar CLI. To make one:
#   stellar keys generate tallypot-deployer --network testnet --fund
#
# [min_notice] is the shortest wait, in seconds, between approving a payout and
# paying it. It cannot be changed later. The default is 86400, which is one day.
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "Usage: $0 <identity> [min_notice]" >&2
  exit 1
fi

cd "$(dirname "$0")/.."
out_dir=$(mktemp -d)
trap 'rm -rf "$out_dir"' EXIT

stellar contract build --locked --out-dir "$out_dir" >&2
stellar contract deploy \
  --wasm "$out_dir/tallypot.wasm" \
  --source-account "$1" \
  --network testnet \
  -- --min_notice "${2:-86400}"
