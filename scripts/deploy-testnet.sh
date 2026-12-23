#!/usr/bin/env bash
# Builds the contract, deploys it to Stellar testnet and prints the contract ID.
#
# Usage: scripts/deploy-testnet.sh <identity>
#
# <identity> is a key already saved in the Stellar CLI. To make one:
#   stellar keys generate tallypot-deployer --network testnet --fund
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "Usage: $0 <identity>" >&2
  exit 1
fi

cd "$(dirname "$0")/.."
out_dir=$(mktemp -d)
trap 'rm -rf "$out_dir"' EXIT

stellar contract build --locked --out-dir "$out_dir" >&2
stellar contract deploy \
  --wasm "$out_dir/tallypot.wasm" \
  --source-account "$1" \
  --network testnet
