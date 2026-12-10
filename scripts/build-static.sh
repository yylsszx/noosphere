#!/usr/bin/env bash
# Static export build for Cloudflare Pages.
# The copilot LLM endpoint is server-side, so for the static build we move
# the API route out; the UI detects its absence and uses local expert mode.
set -euo pipefail
cd "$(dirname "$0")/.."

API_SRC="src/app/api"
API_BAK=".api-backup"

if [ -d "$API_SRC" ]; then
  rm -rf "$API_BAK"
  mv "$API_SRC" "$API_BAK"
  trap 'rm -rf "$API_SRC"; mv "$API_BAK" "$API_SRC"' EXIT
fi

BUILD_MODE=static npx next build
echo "static build complete: out/"
