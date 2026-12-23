# 064 — Remove licensing (EntitlementHub) for open-source release

Branch: `feat/064-remove-licensing` (from `develop`). Marker tag: `pre-opensource` @ 35281d0.

## Objective
Remove every licensing/entitlement integration so the project can be published as open source.

## Scope (authorized by user: "quitar todo lo referente a licenciamiento")
Licensing here = the EntitlementHub integration only (account linking, plan/seats panel, relay envelope, MCP tool, UI, docs, config).

## Out of scope / must keep
- Local OAuth2.1 MCP server (oauth_*, mcp_route, oauth-local-storage).
- `mcp_enabled` per-member toggle, `GET /api/mcp/status`, 503-when-off behavior (user setting, not a licence).
- V11 `member_keycloak_links`, McpLinkPage, generic Keycloak PKCE code.
- `agent-channel` and the `control-plane-relay` crate (only the entitlement arm goes).
- Historical odd/tasks 047/048/049/051/052/061/062/063 and specs/017 stay as history.
- Choosing/adding an OSS LICENSE file: pending user decision (MIT / Apache-2.0 / AGPL).

## Tasks
- [x] T01 Agent: delete `domain/entitlement_account.rs`, drop mod, remove RPC routes + tests in `rpc/dispatch.rs`, envelope variants, main.rs plumbing, wiremock dev-dep. Route: delegated writer (2+ non-trivial files).
- [x] T02 Gateway: delete `entitlement-hub-client` crate; remove relay envelope variants, `ws.rs` arm/handlers/tests, `lib.rs`/`main.rs` config, `tools.rs` tool (count 106→105), test fixtures, Cargo manifests, docker-compose and CI env vars.
- [x] T03 Frontend: delete link page; remove route, API client types, Settings tab, `getEntitlementHubKeycloakConfig`.
- [x] T04 Docs/README: delete Docs/07 and the bug doc, edit Docs/08, Docs/Acceso-Admin-VPS.md, README "Licencia" section, stale comments.

## Acceptance
- `rg -i entitlement` finds only historical odd/specs files.
- `cargo test` (agent + mcp-gateway workspace) and frontend typecheck/build pass.

## Verification
- `rg -il entitlement` (excluding historical odd/specs, build dirs): no matches.
- `agent`: `cargo test` -> 392 passed, 0 failed.
- `mcp-gateway`: `cargo check --workspace --tests` clean (no warnings); tests run per target (single full-workspace link thrashed swap on this machine): mcp-server lib 44 passed (tool count 105), oauth_security_flow 9 passed, fused_control_plane_routes 1 passed, control-plane-relay 26 passed, other crates ok.
- `frontend`: `npx tsc --noEmit` -> no errors.
- Docs/08 rewritten as a neutral feature catalogue (monetisation/plan notes removed); README "Licencia" section removed (no licence added).

## Notes
- `.env.worker` unread (deny rule); owner should check for ENTITLEMENT_HUB_* secrets and rotate before publishing.
- Owner must delete GitHub secrets/vars ENTITLEMENT_HUB_*.
- Two leftover meta rows (`entitlement_hub_account_id`, `entitlement_hub_linked_sub`) are harmless; no migration.
