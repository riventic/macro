---
pr: 2
title: "fix(sync): preserve mobile permissions and refresh document grants"
date: 2026-12-31
area: "sync"
crates:
  - "sync_service"
  - "document_storage_service"
paths:
  - ".github/workflows/mobile.yml"
  - "riventic/mobile/build.sh"
  - "riventic/mobile/test-build.sh"
  - "services/document_storage_service/src/api/documents/get_document_access_level.rs"
  - "services/document_storage_service/src/api/internal.rs"
  - "services/sync_service/README.md"
  - "services/sync_service/src/domain/permissions.rs"
  - "services/sync_service/src/inbound/durable_object.rs"
  - "services/sync_service/src/inbound/durable_object/callbacks.rs"
  - "services/sync_service/src/inbound/durable_object/document_access.rs"
  - "services/sync_service/src/inbound/durable_object/document_api.rs"
  - "services/sync_service/src/inbound/durable_object/surface_api.rs"
  - "services/sync_service/src/outbound/dss_internal.rs"
  - "services/sync_service/src/socket/protocol.rs"
  - "services/sync_service/tests/activity.test.ts"
  - "services/sync_service/tests/surface_isolation.test.ts"
  - "services/sync_service/tests/utils.ts"
severity: user-facing
source: written
---

# fix(sync): preserve mobile permissions and refresh document grants

[#2](https://github.com/riventic/macro/pull/2).

## Symptom

Mobile clients could not load document content. Open document sessions did not reflect changes to sharing.

## Root cause

The build applied an object lookup to string permissions and discarded them. The worker kept the original document grant after the sharing policy changed.

## Fix

Limit the HTTP rewrite to objects. Check current access at handshake and delivery. Keep the signed grant as the upper bound.

## How it was found

An isolated cross-client test compared browser and native sessions.

## Prevention

Check the generated native configuration on all three targets. Exercise changes to viewing and editing access, reconnects and service failures in local worker tests.

## Prior art

- [#3131](https://github.com/macro-inc/macro/pull/3131) requires a capability for each native command.
- [#5109](https://github.com/macro-inc/macro/pull/5109) checks document scope at connect.
- [#7853](https://github.com/macro-inc/macro/pull/7853) restricts updates by grant.
