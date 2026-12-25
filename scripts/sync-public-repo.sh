#!/usr/bin/env bash
set -euo pipefail

# Export a clean, standalone copy of apps/cli/ suitable for mirroring to
# the public github.com/reframe-cx/cli repository without leaking internal
# monorepo files, secrets, or build outputs.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CLI_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
DEST_DIR="${1:-}"

if [[ -z "${DEST_DIR}" ]]; then
  echo "Usage: $0 <destination-directory>" >&2
  exit 1
fi

mkdir -p "${DEST_DIR}"

rsync -a --delete \
  --exclude '.git' \
  --exclude 'target' \
  --exclude 'dist' \
  --exclude 'node_modules' \
  --exclude '.DS_Store' \
  "${CLI_DIR}/" "${DEST_DIR}/"

echo "Exported clean public CLI tree to ${DEST_DIR}"
