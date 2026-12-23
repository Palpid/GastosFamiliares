# 065 — Selectable seeds (base / demo) and database reset

Branch: `feat/065-seed-options` (stacked on `feat/064-remove-licensing`).

## Objective
Ease first-time setup and let people evaluate the app without loading real data:
1. BASE seed (categories, generic articles, equivalences, MCP prompts): loads automatically on first boot and can be loaded on demand.
2. DEMO seed (family members, banks + accounts, providers + locations, sample tickets with lines and splits, optionally bank movements): on demand only.
3. Reset database: wipe all data except the `admin` member, with automatic backup and typed confirmation.

## Decisions
- Providers and locations move from the base seed to the demo seed (user decision).
- Reset wipes ALL data tables (including categories, articles, equivalences, mcp_prompts) so the base seed can be reloaded. It KEEPS: admin member (+ its member_keycloak_links), `settings`, `agent_meta` (except the `demo_loaded` key), `schema_migrations`.
- Demo loading is guarded by `agent_meta` key `demo_loaded`; second load returns 409. Reset clears the key.
- All three actions are Admin-only (no route enforces the role today: add the check and a 403 mapping).
- Reset creates a backup first with `domain::backups::create_backup`.

## RPC contract
- `GET  /api/seed/status` -> `{"baseLoaded":bool,"demoLoaded":bool}`
- `POST /api/seed/base`   -> 200 `{"inserted":{"<table>":n,...}}` (idempotent)
- `POST /api/seed/demo`   -> 200 `{"inserted":{...}}`; 409 if already loaded
- `POST /api/seed/reset`  body `{"confirm":"REINICIAR"}` -> 200 `{"backup":"<filename>"}`; 400 if confirm differs
- Non-admin session -> 403.

## Reset DELETE order (single transaction, foreign_keys=ON, no ON DELETE CASCADE)
credit_card_settlement_items, credit_card_settlements, reconciliation_group_items, reconciliation_groups, internal_transfers, bank_reconciliations, ticket_line_attributions, ticket_lines, expense_splits, contribution_splits, tickets, family_contributions, bank_statement_records, bank_statement_imports, bank_account_members, bank_accounts, banks, locations, providers, provider_types, periodic_expense_expense_splits, periodic_expense_contribution_splits, periodic_expenses, article_equivalences, generic_articles, categories, mcp_prompts, member_keycloak_links (non-admin), members (non-admin). Then reset sqlite_sequence for wiped tables.

## Tasks
- [x] T01 Backend: split `seed_data_if_empty` into `seed_base_if_empty` (kept at first boot in `main.rs`) and `seed_demo`; add `reset_keep_admin`; admin-only RPC routes + 403 mapping; tests. Route: delegated writer.
- [x] T02 Frontend: `seed` API client, new Settings tab "Datos de ejemplo" with load-base, load-demo and reset (typed confirmation), status display. Route: delegated writer.
- [x] T03 Docs: README seeding section rewritten (base / demo / reset). `Docs/08_catalogo_funcionalidades.md` is untracked and left to the owner.

## Acceptance
- First boot still seeds admin + base data; no providers/locations/members/tickets appear until demo is loaded.
- Demo load twice -> 409, no duplicates. Reset leaves exactly the admin member and empty data tables; base seed reloads after reset.
- Non-admin cannot call any of the four routes.
- `cargo test` (agent) and frontend `tsc --noEmit` pass.

## Verification
T01 (backend):
- RED: new seed tests written first; `cargo test --offline -j2 seed` failed to compile (missing `seed_base_if_empty`, `seed_demo`, `reset_keep_admin`, `DEMO_TICKETS`, `RESET_TABLES`, `DemoAlreadyLoaded`).
- `cd agent && cargo test --offline -j2 seed`: 18 passed, 0 failed.
- `cd agent && cargo test --offline -j2`: 406 passed, 0 failed.
- `cd agent && cargo clippy --offline -j2 --all-targets`: no issues found.
- `cargo fmt --check`: clean.
- Note: the cargo registry cache was empty, so `cargo fetch` was run once (network) before the offline runs.
- Reset keeps every member with `role = 'Admin'` (not only username `admin`) to avoid lockout.
- Test `reset_tables_cubre_todas_las_tablas_de_datos` guards RESET_TABLES against future migrations adding tables.

T02 (frontend):
- No frontend test runner (no `test` script, no *.test.* files): test-first not applicable; verified by typecheck and lint.
- `cd frontend && npx tsc --noEmit`: exit 0, no errors.
- `cd frontend && npx eslint src/pages/SettingsPage.tsx src/api/client.ts src/api/types.ts`: 0 errors, 9 warnings (react-hooks/set-state-in-effect, same fetch-in-effect pattern as existing tabs, incl. the new SeedTab).
- No role exposed in frontend (sidebar shows hardcoded "Admin"): tab visible to everyone; 403 is mapped to the toast "Solo el administrador puede hacer esto".

## Notes
- Public repo `Palpid/GastosFamiliares` is derived from this private repo; port this feature there separately after review.
- Out of scope: images on disk (`tickets.image_path`) are not deleted by reset (documented limitation).
