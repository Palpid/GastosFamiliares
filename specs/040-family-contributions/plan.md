# Implementation Plan: Entidad familiar — aportaciones y atribución del gasto

**Branch**: `040-family-contributions` | **Date**: 2026-08-31 | **Spec**: [spec.md](./spec.md)

## Summary

Introduce un concepto de "aportación familiar" nuevo y explícito (`family_contributions`),
distinto del `contribution_splits` ya existente (que sigue significando lo que siempre ha
significado: el reparto de quién paga/recibe un ticket concreto, sin cambios). La aportación
nueva se alimenta de tres orígenes — transferencia a una cuenta marcada como familiar (FR-007),
pago directo de un gasto familiar desde una cuenta personal (FR-008, propuesto automáticamente,
confirmado por el usuario), y reintegro (FR-018, aportación negativa) — y nunca de un ingreso
personal sin más (FR-010). El informe evolucionado (US1) es un tipo de informe nuevo que lee de
esta tabla más `expense_splits`/`ticket_line_attributions` (US3), dejando el informe
`AportacionVsGasto` actual intacto (Principio VII — extender, no sustituir).

## Technical Context

**Storage**: `V14__family_contributions.sql`, puramente aditiva:

- `bank_accounts` gana `is_family_account` (`INTEGER NOT NULL DEFAULT 0`, FR-007/Clarifications
  Q1 — atributo explícito, no inferido de qué miembros comparten la cuenta).
- `family_contributions` (nueva): `member_id`, `amount` (puede ser negativo — reintegros,
  FR-018), `contribution_date`, `source_type` (`'Transfer' | 'DirectPayment' | 'Reintegro'`),
  `source_ref_type`/`source_ref_id` (opcional — a qué transferencia interna de `specs/039`, o a
  qué ticket de gasto, se debe esta aportación; nulo si se registró manualmente sin origen
  bancario), `status` (`'Proposed' | 'Confirmed'`, FR-008 — una propuesta automática nunca se
  aplica al informe hasta que el usuario la confirma), `created_at`.
- `ticket_line_attributions` (nueva): `ticket_line_id`, `member_id`, `proportion` (0-1, reparto
  dentro de esa línea si se atribuye a varios miembros a la vez — FR-013 partes iguales por
  defecto si no se especifica). Una línea puede tener varias filas (uno por miembro atribuido);
  una línea sin ninguna fila sigue usando el reparto porcentual general del ticket (FR-014, sin
  cambio de comportamiento).

**Cálculo de "gasto atribuido" con líneas parcialmente atribuidas** (US3): para un ticket con
alguna línea atribuida individualmente, el reparto porcentual general de `expense_splits` deja de
aplicarse sobre el total del ticket y pasa a aplicarse solo sobre el subtotal de las líneas SIN
atribución individual — evita contar dos veces el importe de una línea ya atribuida a alguien
concreto (FR-015, el 100% del ticket sigue cubierto).

**Informe nuevo**: se añade un tipo de informe (`domain::reports`) en vez de modificar
`aportacion_vs_gasto` existente — ese informe legacy ya calculaba un "Balance" (aportación −
gasto) por ticket usando `contribution_splits`, que para tickets de gasto con reparto igualitario
siempre es ≈0 (mismo reparto en ambas tablas) y no refleja el concepto nuevo de aportación
familiar (dinero realmente movido a la familia). Se deja intacto por compatibilidad (Principio
VII); el nuevo informe es la vía recomendada para lo que pide esta spec, sin el campo "Balance"
(FR-006 — nunca un saldo de compensación).

**Transporte**: mismo despacho RPC genérico. Nuevas rutas bajo `/api/family-contributions*`,
`/api/tickets/{id}/lines/{lineId}/attributions`, `/api/bankaccounts/{id}` gana `isFamilyAccount`,
y un nuevo `reportType` en el contrato ya existente de `/api/reports`.

**Testing**: `cargo test` (dominio: cálculo de % aportación/gasto/participación en ingresos,
FR-006 —ningún campo de saldo en la respuesta—, reintegro como aportación negativa sin tocar el
periodo original, reparto de línea atribuida a varios miembros, redistribución del reparto
general sobre el subtotal no atribuido) + test `dispatch()` de extremo a extremo por historia.

## Constitution Check

Sin violaciones. Todo el esquema es aditivo (tablas nuevas, columna nueva con default
compatible). No se modifica `contribution_splits`/`expense_splits` ni el informe
`AportacionVsGasto` existente — se extiende con un tipo de informe nuevo (Principio VII). Mismo
patrón de dominio + despacho RPC genérico que el resto del agente.

## Project Structure

```text
agent/
├── migrations/V14__family_contributions.sql
├── src/domain/
│   ├── banks.rs                    # + is_family_account
│   ├── family_contributions.rs     # nuevo: registrar/proponer/confirmar/listar aportaciones
│   ├── ticket_line_attributions.rs # nuevo: atribuir línea a miembro(s) (US3)
│   ├── bank_import.rs              # confirm_one (gasto pagado desde cuenta personal) dispara
│   │                                # la propuesta automática de FR-008 vía family_contributions
│   └── reports.rs                  # + tipo de informe nuevo (US1), reutiliza el patrón existente
└── src/rpc/dispatch.rs             # + rutas de family-contributions y ticket-line-attributions
```

## Complexity Tracking

Sin violaciones que justificar.
