# Riventic Macro

This fork builds nine OCI images, the Android APK and the iOS beta from a single revision. The first import uses macro-inc/macro at 2d86135ba261d804377744ce93f55b950b24a2a0 and riventic/macro-images at f2ac5fe plus the call changes at 91df585. The old image repository is archived. Build from this tree without applying patches. See [license](../LICENSE.txt) and [web copyright](../apps/web/LICENSE). Riventic changed the server integrations, routing, native identity and build process in December 2026.

## Integration

1. Merge an exact upstream revision into a review branch. Only collaborators can open a PR to fork main. Keep upstream workflow definitions in .github/upstream-workflows. Move new upstream workflows there before pushing. Resolve changes in the source files. Never regenerate active workflows from upstream tooling.
2. Check the service list, runtime packages, collaboration images, config, migrations, model integrations and native build requirements. Review source and dependency changes. Run actionlint, the mobile routing tests and the affected crate tests.
3. After merge, dispatch build.yml on main. Grant this repository Actions write access to the existing nine GHCR packages first. The image tag is riventic- followed by the full commit SHA. Retry missing images on that SHA. Fixes get a new commit. Compare image digests, OCI revisions and smoke tests before changing private deployment pins.
4. Keep production credentials and infrastructure outside this repository. Switch the deployment only after a backup and acceptance on an isolated stack. Retain the previous images and data backup. Record the fork commit, upstream base, image digests, mobile versions, APK digest and certificate fingerprint for each release.

## Self-hosted services

- Set SMTP_HOST to mailpit or loopback for local capture on port 1025. For authenticated delivery set SMTP_HOST, SMTP_USERNAME (sender address) and SMTP_PASSWORD together. Submission requires STARTTLS on port 587 or implicit TLS on port 465. SMTP_PORT overrides the port. With no SMTP settings the services use SES.
- The model router ignores empty keys and the reserved placeholder `unused`. A disabled agent mailbox key blocks vendor requests. A disabled webhook secret rejects deliveries.
- The services image includes whatsapp_session_service. Run it only on approved deployments with a persistent KMS key, direct database access, outbound connectivity and explicit account linking. Including the binary does not start it.

## Internal beta

Use a clean checkout. Use the root Bun version, Rust 1.94.0 with llvm-tools, Tauri CLI 2.11.3, just, jq, wasm-pack 0.15.1, wasm-bindgen-cli 0.2.126 and the repository's mj wrapper. Install the Rust targets for wasm and the native platform. See [Android prerequisites](../docs/development/android.md) for SDK requirements. For iOS use Xcode with the iPhoneOS SDK, CocoaPods and the team assigned to the app.

```sh
bun install --frozen-lockfile --ignore-scripts
export RIVENTIC_ORIGIN=https://workspace.example
riventic/mobile/build.sh web
# Run only the required native target.
riventic/mobile/build.sh android
(cd apps/web && just ios-prepare-tauri-api)
riventic/mobile/build.sh ios
```

Replace the example with the private HTTPS origin before building. Use the same origin for both steps. Verify login over the VPN before distributing. The self-hosted auth service must include the riventic-macro callback allowlist. Devices need network access to the workspace and identity provider. No APNs or Firebase setup is required for this beta.

- Android uses ai.riventic.macroapp, ARM64 and an ignored keystore.properties as documented in the Android guide. Use a protected release key. Increment versionCode before every update. Verify the signed APK with apksigner. Never distribute the CI build.
- iOS uses ai.riventic.macro, its .ShareExtension ID and group.ai.riventic.macro. The ios target builds unsigned. Provision both targets in the same team. Export with App Store Connect distribution and testFlightInternalTestingOnly enabled. Increment the bundle version for every upload. Use the private release workflow to sign and upload. Do not run upstream store publishing scripts.
- Mobile PR checks run read-only routing tests on branches in this repository. Run native checks manually on main after integration. They use an example origin and an ephemeral Android key. For distribution, pin the reviewed source commit in the private release repository and follow its release guide. Keep signing keys outside this fork.
- Test each build on real devices. Verify login, cancellation, session expiry, logout, a second user, live messages, document edits, uploads, downloads, sharing, VPN reconnection, absence of upstream traffic and a signed update. To withdraw a beta, expire the build and ship the previous source with a higher version code.

Provide recipients with the exact source revision and license notices. Preserve the upstream legal notices. Confirm distribution rights and the Apple agreement before external distribution.
