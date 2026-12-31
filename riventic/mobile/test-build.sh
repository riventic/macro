#!/usr/bin/env bash
# Exercise the real build command without a native toolchain or signing assets.
set -euo pipefail
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
web="$work/apps/web"
caps=apps/web/tauri/src-tauri/capabilities
mkdir -p "$work/riventic/mobile" "$work/$caps" "$web/dist"
cp riventic/mobile/build.sh "$work/riventic/mobile/"
cp "$caps/default.json" "$work/$caps/"
export RIVENTIC_ORIGIN=https://workspace.example
printf '%s\n' "$RIVENTIC_ORIGIN" > "$web/dist/workspace-origin.txt"
for file in index.html bundle-manifest.json; do echo fixture > "$web/dist/$file"; done

# Capture the configuration passed to Tauri.
cat > "$work/cargo" <<'STUB'
#!/usr/bin/env bash
set -eu
while [[ "$1" != --config ]]; do shift; done
printf '%s\n' "$2"
STUB
chmod +x "$work/cargo"
for platform in android ios simulator; do
  PATH="$work:$PATH" "$work/riventic/mobile/build.sh" "$platform" |
    jq -e --arg origin "$RIVENTIC_ORIGIN" --slurpfile shared "$caps/default.json" '
      def without_scope: map(if type == "object" and .identifier == "http:default" then del(.allow) else . end);
      .app.security.capabilities[0].permissions as $actual |
      ($actual | index("websocket:default") != null) and
      ([$actual[] | objects | select(.identifier == "http:default") | .allow] == [[{url:$origin}]]) and
      (($actual | without_scope) == ($shared[0].permissions | without_scope))
    '
done
