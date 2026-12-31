#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../apps/web"
: "${RIVENTIC_ORIGIN:?Set the HTTPS origin of the workspace}"
[[ "$RIVENTIC_ORIGIN" =~ ^https://[a-z0-9]+([.-][a-z0-9]+)+$ ]] || exit 2

export VITE_RIVENTIC_ORIGIN="$RIVENTIC_ORIGIN" VITE_FEATURE_FLAGS_SOURCE=flagpig
export VITE_AI_EDITING_WORKER_URL="$RIVENTIC_ORIGIN/ai-editing"
case "$1" in
  web)
    export VITE_RIVENTIC_REVISION
    VITE_RIVENTIC_REVISION=$(git rev-parse HEAD)
    unset VITE_OTEL_EXPORTER_URL VITE_POSTHOG_API_KEY VITE_SEGMENT_WRITE_KEY VITE_ENABLE_BROWSER_OTEL
    just build-tauri
    printf '%s\n' "$RIVENTIC_ORIGIN" > dist/workspace-origin.txt
    exit ;;
  ios|simulator|android) ;;
  *) exit 2 ;;
esac
if [[ "$(cat dist/workspace-origin.txt)" != "$RIVENTIC_ORIGIN" ]]; then
  echo "Build the web bundle for this workspace first." >&2
  exit 1
fi
test -s dist/index.html
test -s dist/bundle-manifest.json
cd tauri/src-tauri
config=$(jq -cn --arg origin "$RIVENTIC_ORIGIN" --arg platform "$1" --slurpfile shared capabilities/default.json '
  ($shared[0] | .identifier = "cloud" | del(."$schema") |
    .permissions |= map(if type == "object" and .identifier == "http:default" then .allow = [{url:$origin}] else . end)) as $cloud |
  {build:{beforeBuildCommand:"",frontendDist:"../../dist"},
   app:{security:{capabilities:[$cloud,"mobile-capability",
     (if $platform=="android" then "android-capability" else "ios-capability" end)]}}}')
case "$1" in
  android) cargo tauri android build --target aarch64 --apk --ci --config "$config" -- --no-default-features ;;
  ios|simulator)
    target=aarch64
    if [[ "$1" == simulator ]]; then target=aarch64-sim; fi
    if [[ "$OSTYPE" == darwin* ]]; then
      export TMPDIR
      TMPDIR="$(/usr/bin/getconf DARWIN_USER_TEMP_DIR)"
    fi
    cargo tauri ios build --target "$target" --ci --no-sign --config "$config" -- --no-default-features ;;
esac
