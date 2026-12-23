# Data Model: Informes y exportación CSV a través del agente remoto

Sin tablas nuevas. `ReportResponse` (respuesta, no persistida):

```
reportType, fromDate, toDate,
chartData: [{ name, points: [{ label, value }] }],
tableData: [ { <columna>: <valor>, ... } ]  -- orden de columnas preservado (research.md R1)
```

Mismos nombres que `frontend/src/api/types.ts`.
