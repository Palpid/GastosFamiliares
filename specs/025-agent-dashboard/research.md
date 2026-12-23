# Research: Dashboard analítico a través del agente remoto

## R1 — Traducción de `ValidationStatus` entero (.NET) a texto (agente)

**Decisión**: el backend .NET filtra por `ValidationStatus = 1` (gasto total, solo `Valid`) o
`ValidationStatus IN (0, 1)` (`Pending` o `Valid`, en el resto de agregaciones). El agente ya
almacena `validation_status` como texto (`specs/018`) — se traduce a
`validation_status = 'Valid'` y `validation_status IN ('Pending', 'Valid')` respectivamente.
Mismo comportamiento, distinta representación de almacenamiento (ya divergente desde `specs/018`,
no una decisión nueva de esta ronda).

## R2 — Periodo anterior de igual longitud

**Decisión**: replica exactamente `GetPreviousPeriodTotalAsync`: `días = toDate - fromDate + 1`;
`prevToDate = fromDate - 1 día`; `prevFromDate = prevToDate - días + 1` — mismo cálculo, con
`time::Date` (ya en `Cargo.toml`, usado en `specs/023`).
