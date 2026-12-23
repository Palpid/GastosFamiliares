# Research: Importación de extractos bancarios a través del agente remoto

## R1 — Parseo CSV simplificado en vez del motor genérico `FileHelpers`

**Decisión**: el parseo asume un CSV con cabecera y columnas fijas
`fecha,descripcion,importe[,saldo]` (delimitador `,`, fecha `YYYY-MM-DD`), en vez de leer
`bank.fileHelpersConfig` (JSON de columnas/delimitador/líneas a saltar aprendido por IA en .NET).

**Rationale**: `fileHelpersConfig` solo tiene contenido real cuando se ha aprendido vía IA
(`specs/015`, no portada). Construir un motor de parseo genérico dirigido por una configuración que
hoy nunca existe de verdad sería especulativo y no testeable con datos reales — mismo criterio que
"no implementar contra un contrato que aún no tiene productor real" aplicado en rondas anteriores
(p. ej. R3 de `specs/018` para la imagen del ticket). Cuando `specs/015` porte el aprendizaje de
formato, esta ronda se revisita para consumir la configuración real en vez del formato fijo.

**Alternatives considered**: replicar el motor `FileHelpers` completo (delimitador/columnas/skip
configurables) sin la IA que lo alimenta, exponiendo la configuración como parámetro manual —
rechazado por ser trabajo especulativo (nadie va a teclear a mano un JSON de configuración de
columnas) para una capacidad que ya tiene su propia ronda futura natural.

## R2 — Hash de importación propio

**Decisión**: `import_hash = format!("{transaction_date}|{description}|{amount:.2}")` — una cadena
compuesta simple, no un digest criptográfico.

**Rationale**: FR-003 solo exige que dos registros con los mismos datos de operación se detecten
como iguales dentro de la propia base del agente — no hay ningún requisito de que el hash
coincida con el que calcula el backend .NET (bases de datos completamente independientes, sin
deduplicación cruzada entre sistemas). Una cadena compuesta es suficiente y más simple que añadir
una dependencia de hashing (`sha2` ya está en `Cargo.toml` por HKDF, pero no aporta nada aquí sobre
comparar la cadena directamente, que SQLite ya indexa/compara de forma eficiente).

## R3 — Reparto igualitario con remanente en el último miembro

**Decisión**: replica exactamente `BuildEqualSplits` del backend .NET: `basePct = round(100/n, 2)`,
`baseAmt = round(total/n, 2)` para los primeros `n-1` miembros; el último recibe
`100 - suma_acumulada` y `total - suma_acumulada`, garantizando que porcentajes sumen exactamente
100 e importes sumen exactamente el total sin depender del redondeo bancario de cada parte.

**Rationale**: mismo comportamiento ya CONFIRMED — no hay razón de negocio para cambiarlo, y
cambiarlo introduciría una divergencia entre self-hosted y remoto para el mismo dato de entrada.
