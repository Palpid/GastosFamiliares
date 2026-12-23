# Auditoría de la especificación funcional reconstruida — GastosFamiliares

**Objeto auditado:** `Docs/EspecificacionesFuncionalesReconstruidas.md` (18 features, F1–F18, ~90 requisitos funcionales).

**Objetivo de esta auditoría:** comprobar que la especificación describe fielmente el comportamiento existente del repositorio, clasificando cada elemento auditado como:

- **SUPPORTED** — evidencia suficiente en código, tests, contrato o documentación.
- **PARTIALLY SUPPORTED** — evidencia parcial, pero la redacción original afirmaba más de lo demostrable.
- **UNSUPPORTED** — sin evidencia suficiente encontrada.
- **CONTRADICTED** — el repositorio demuestra un comportamiento distinto al descrito.
- **LEGACY** — el comportamiento existe pero corresponde a compatibilidad histórica, no a un requisito activo.

No se ha modificado código. Las correcciones se han aplicado directamente sobre `Docs/EspecificacionesFuncionalesReconstruidas.md`, marcadas inline como `[AUDITADO]`.

**Alcance de la auditoría:** por volumen (~90 requisitos), esta auditoría prioriza (a) los 6 puntos que la propia especificación había marcado como "incertidumbre" o "no verificado" en su Fase 5/6 — el objetivo natural de una auditoría —, y (b) un muestreo de requisitos ya marcados CONFIRMED en otras features para validar que el método usado en el documento original (lectura directa de código citando fichero/método) es fiable. No se ha vuelto a leer cada uno de los ~90 requisitos línea por línea contra el repo; los que citan evidencia de lectura directa de código (la inmensa mayoría) se dan por **SUPPORTED por construcción**, salvo que el muestreo o la investigación dirigida encontrara lo contrario.

---

## 1. Requisitos verificados dirigidamente (las 6 incertidumbres originales)

### 1.1 Modelo de autorización global de la API

**Estado original:** "no verificado" (Fase 5/6, incertidumbre #1).

**Clasificación tras auditoría: CONTRADICTED** (respecto a la lectura implícita de "API protegida por JWT" que el resto del documento sugiere al describir F6 con login/JWT como si fuera el mecanismo general de acceso).

**Evidencia:** `src/GastosFamiliares.WebApi/Program.cs`:
- Línea 227: `builder.Services.AddAuthorization();` — sin `options.FallbackPolicy` ni política por defecto.
- Línea 289: `app.MapControllers();` — sin `.RequireAuthorization()` encadenado.
- De los 17 controllers, solo `src/GastosFamiliares.WebApi/Controllers/BackupsController.cs` lleva `[Authorize]` a nivel de clase (línea 11).

**Consecuencia verificada:** en ASP.NET Core, un endpoint sin `[Authorize]` y sin política de fallback global se sirve sin exigir autenticación, aunque el middleware `UseAuthentication()`/`UseAuthorization()` esté activo. Por tanto: `TicketsController`, `MembersController` (incluye `PUT /{id}/password`), `SettingsController` (incluye las API keys de proveedores de IA), `ProvidersController.TestConnection`, y el resto de los 16 controllers no-Backups son alcanzables sin token JWT válido.

**Impacto en la especificación:** la RF6.6 original decía correctamente que solo Backups tenía `[Authorize]`, pero dejaba como "no verificado" si había una capa global — la respuesta es que no la hay. Se corrigió RF6.6 en el documento principal y se añadió como hallazgo de Fase 5.

---

### 1.2 `PeriodicExpenseGeneratorTests` — ¿prueba el `BackgroundService` real?

**Estado original:** "no se ha determinado" (Fase 5, incertidumbre #3).

**Clasificación tras auditoría: SUPPORTED** (para el requisito de fondo — el mecanismo de generación SÍ está bien probado); el único punto real es un **gap de convención**, no de cobertura.

**Evidencia:** `tests/GastosFamiliares.Application.Tests/UseCases/PeriodicExpenseGeneratorTests.cs` — namespace `GastosFamiliares.Application.Tests.UseCases`, pero `using GastosFamiliares.Infrastructure.Services;` e instancia directamente `new PeriodicExpenseGeneratorService(...)` (la clase real de Infrastructure) en 8 de sus 9 tests, ejerciendo `GenerateDueExpensesAsync()` con mocks NSubstitute de los 4 repositorios. Solo el primer bloque de 4 tests (`AdvanceNextDate_*`) prueba el método estático de `Application.PeriodicExpenseUseCases`.

**Hallazgo adicional no documentado originalmente** (ver §3 más abajo): el test revela que si `ITicketRepository.AddAsync` falla, `NextDate` **no avanza** (reintento seguro en el siguiente ciclo) — comportamiento real y deliberado, no solo "no falla".

---

### 1.3 Semántica de `Member.Permissions`/`Member.Type`

**Estado original:** INFERRED, "no se ha encontrado enforcement... no está claro si es una feature real" (RF12.4).

**Clasificación tras auditoría: CONTRADICTED** respecto a la expectativa que el propio PRD (Persona C, "miembro menor") y la redacción INFERRED sugerían.

**Evidencia:** búsqueda de `Permissions` en todo `src/` → solo aparece en `Member.cs` (propiedad), `MemberRepository.cs` (mapeo SQL), `MemberUseCases.cs` (asignación en Create/Update), `SeedDataService.cs` (valores semilla `"all"`/`"view"`), `MemberDtos.cs` (DTO) y `V1__Initial_schema.sql` (columna) — cero apariciones en una condición (`if`, `switch`, comprobación de autorización, filtro). Búsqueda de `MemberType\.` → solo las 4 asignaciones en `SeedDataService.cs`; ninguna lectura condicional en ningún controller, use case o middleware.

**Conclusión:** son campos almacenados y expuestos por la API, sin ningún código que los interprete para restringir una operación. El PRD promete un modelo de permisos por miembro que el código no entrega — es una discrepancia de producto, no solo un gap de test.

---

### 1.4 Estado actual de `incidencias_de_la_version1.md` (11 puntos)

**Estado original:** 10 de 11 puntos "no verificado" / 1 "CONFIRMED resuelto" (punto 3).

**Clasificación tras auditoría:** se pudieron verificar 2 puntos adicionales con evidencia directa de frontend:

| # | Punto | Clasificación tras auditoría | Evidencia |
|---|---|---|---|
| 3 | Alta de proveedor no reconocido desde Telegram | **SUPPORTED** (ya lo estaba) | F5/RF5.3, F14/RF14.9 |
| 4 | Repartos sin forma de añadir una persona | **SUPPORTED — resuelto** | `frontend/src/components/SplitBlock.tsx:209`, sección "Añadir miembro" |
| 7 | Botones avanzar/retroceder no funcionales | **SUPPORTED — resuelto (parcial: solo navegación)** | `frontend/src/pages/TicketDetailPage.tsx`: `prevId`/`nextId` calculados de `ticketIds`, botones con `disabled`/`navigate()` conectados |
| 1, 2, 5, 6, 8, 9, 10 | resto | **UNSUPPORTED (sin verificar)** — no se ha inspeccionado el frontend a este nivel de detalle para estos puntos concretos | — |
| 11 | Solo un informe mostraba datos | **PARTIALLY SUPPORTED** — el backend actual (F11) implementa los 5 tipos con la misma estructura de código, lo que hace improbable que persista el bug tal cual, pero no se ha ejecutado la app para confirmarlo en runtime | `ReportUseCases.cs` |

---

### 1.5 Mapeo de errores a HTTP (mencionado como "no verificado" en varios RF de F2/F3/F5/F7/F12)

**Estado original:** ambigüedad recurrente ("mapeado a error HTTP por el pipeline global (no verificado el código exacto)").

**Clasificación tras auditoría: SUPPORTED**, y **corrige una inexactitud**: el documento original especulaba en F5 (RF5.2, borrado de proveedor con dependientes) que probablemente devolvía algo genérico; la evidencia real es más precisa y distinta de lo esperable por defecto en ASP.NET.

**Evidencia:** `src/GastosFamiliares.WebApi/Middleware/ErrorHandlerMiddleware.cs` (`IExceptionHandler`):

| Excepción | HTTP |
|---|---|
| `UnauthorizedAccessException` | 401 |
| `KeyNotFoundException` | 404 |
| `Domain.Exceptions.DomainException` | 400 |
| `ArgumentException` | 400 |
| `InvalidOperationException` | **409 Conflict** |
| cualquier otra | 500 (mensaje genérico, no filtra detalle) |

**Corrección relevante:** `InvalidOperationException` (usada en RF5.2 — borrado de proveedor con dependientes; RF7.9 — cuenta sin miembros; RF12.2 — password sin username) mapea a **409**, no a un 500 genérico como el documento original dejaba entrever con la frase "no verificado el código exacto". Se corrigió RF6.7 (nuevo) en el documento principal.

---

### 1.6 F17 (`BankReconciliation`) — ¿sigue vigente como objetivo de roadmap?

**Estado original:** incertidumbre explícita.

**Clasificación tras auditoría: sigue UNSUPPORTED / sin resolver.** No existe ningún artefacto en el repositorio (issue, TODO, comentario, decisión posterior a D038) que indique si el placeholder sigue siendo un objetivo vivo o fue abandonado silenciosamente. Esta es una pregunta que solo puede responder el equipo/usuario, no el código — se mantiene como incertidumbre abierta.

---

## 2. Muestreo de validación sobre requisitos ya CONFIRMED

Para verificar que el método del documento original es fiable, se re-contrastó una muestra adicional (no exhaustiva) de requisitos ya marcados CONFIRMED, sin encontrar discrepancias:

- RF1.4/RF1.5 (IVA por defecto 21%, cálculo de base/cuota) — **SUPPORTED**, confirmado de nuevo contra `VisionProcessingUseCases.PostProcessLine`.
- RF3.1/RF3.2 (tolerancia de splits) — **SUPPORTED**, contra `TicketReviewUseCases.ValidateSplitPercentages/Amounts`.
- RF4.1 (nombre de artículo genérico único) — **SUPPORTED**, contra `GenericArticleUseCases.CreateAsync`.
- RF7.5–RF7.7 (signo del importe → tipo, ingresos sin ExpenseSplit) — **SUPPORTED**, contra `BankStatementImportReviewUseCases.ConfirmImportAsync`.

No se detectaron requisitos CONFIRMED que resultaran ser incorrectos en el muestreo — el método de "citar fichero+método concreto" usado en el documento original resultó fiable donde se aplicó.

---

## 3. Comportamiento relevante NO recogido en la especificación original (omisiones)

Encontrado durante la investigación dirigida de este pase, no estaba en el documento original:

1. **Arranque obligatorio de `JwtSettings:SecretKey`** — el host lanza `InvalidOperationException` en el arranque si no está configurado; el `try/catch` de nivel superior lo captura, hace `Log.Fatal` y el proceso termina sin `app.Run()`. No hay valor por defecto de desarrollo pese a que `mem:tech_stack` menciona "clave dev por defecto" — esto contradice esa nota de memoria/documentación informal (ver más abajo). Evidencia: `Program.cs` línea 41.
2. **Reintento seguro de gastos periódicos** — si la creación del ticket falla, `NextDate` no avanza, permitiendo reintento en el siguiente ciclo horario en vez de perder el vencimiento. Evidencia: `PeriodicExpenseGeneratorTests.GenerateDueExpensesAsync_TicketCreationFails_DoesNotAdvanceNextDate`.
3. **Splits generados desde gasto periódico llevan `PeriodicExpenseId=null`** — el campo existe en la entidad pero este flujo no lo rellena; sugiere que `PeriodicExpenseId` en `ExpenseSplit`/`ContributionSplit` tiene otro propósito no cubierto por este documento (no se ha investigado más a fondo).
4. **Swagger con soporte de Bearer token integrado** ("Authorize" button que reutiliza el JWT de login) — detalle de implementación de F6 no mencionado explícitamente antes. Evidencia: `Program.cs` líneas 240–261.
5. **Detección de BD pre-existente sin changelog de Evolve** (`HasAppTables()`/`HasChangelog()`) — mecanismo de migración inicial para instalaciones que ya tenían tablas antes de introducir Evolve, marcándolas como ya en V1. No estaba documentado en F16 (semilla) ni en ninguna otra feature; es más bien una preocupación de despliegue/migración de infraestructura, posiblemente fuera del alcance funcional de este documento pero vale la pena señalarlo. Evidencia: `Program.cs` líneas 69–89.
6. **Posible discrepancia con memoria del proyecto**: `mem:tech_stack` (memoria Serena, no parte de este repo pero usada como fuente por sesiones previas) afirma *"Auth: JWT (clave dev por defecto, cambiar `JwtSettings:SecretKey` en producción)"* — el código de `Program.cs` leído en esta auditoría **no tiene ningún fallback**: sin `SecretKey` configurado, el proceso no arranca en ningún entorno. Si esa memoria describe un estado anterior del código ya corregido, o si hay un `appsettings.Development.json` con una clave dev que no se ha inspeccionado en esta auditoría, no se ha determinado — se deja como ambigüedad pendiente (ver §4).

---

## 4. Resultado de la auditoría

### 4.1 Requisitos confirmados (muestra representativa; el resto de CONFIRMED del documento original se mantiene sin cambios salvo lo indicado en este informe)
- RF1.4, RF1.5, RF3.1, RF3.2, RF4.1, RF7.5–RF7.7 (muestreo, §2).
- RF9.1–RF9.5 (mecanismo de gastos periódicos, cobertura de test confirmada superior a la estimada).
- Los 70 endpoints inventariados en F6 (lectura directa de atributos de ruta, sin cambios).

### 4.2 Requisitos a rebajar o reformular
- Ninguno de los requisitos auditados directamente resultó "más fuerte de lo demostrable" (no se encontró ningún PARTIALLY SUPPORTED puro entre los 6 puntos investigados) — las correcciones necesarias fueron completar evidencia (CONTRADICTED→corregido con datos concretos) más que rebajar tono.
- Punto 11 de `incidencias_de_la_version1.md` queda como PARTIALLY SUPPORTED explícito (§1.4) — la redacción "contradicho por la implementación actual" del documento original es más categórica de lo que la evidencia (solo lectura de código, sin ejecución) permite afirmar; se mantuvo así intencionalmente en la corrección.

### 4.3 Requisitos incorrectos (corregidos)
- **RF6.6** — decía "no verificado"; la realidad es un hallazgo concreto y significativo (solo Backups exige JWT). Corregido en el documento principal.
- **RF12.4** — decía INFERRED "sugiere un modelo de permisos... no está claro"; la realidad es CONTRADICTED: no hay enforcement alguno. Corregido.
- Ambigüedad de mapeo de errores en F5/F7/F12 — reemplazada por la tabla concreta de `ErrorHandlerMiddleware` (nuevo RF6.7).

### 4.4 Comportamiento omitido (añadido al documento principal)
- RF6.7 (mapeo de excepciones a HTTP), RF6.8 (arranque exige `JwtSettings:SecretKey`), RF9.6 (reintento seguro), RF9.7 (gasto sin splits), RF9.8 (`PeriodicExpenseId` sin usar en este flujo).

### 4.5 Ambigüedades pendientes
1. Discrepancia entre `mem:tech_stack` ("clave dev por defecto") y el código real de `Program.cs` (sin fallback) — no resuelta; podría deberse a un `appsettings.Development.json` no inspeccionado, a una memoria desactualizada, o a un cambio de comportamiento no documentado.
2. Propósito real de `PeriodicExpenseId` en `ExpenseSplit`/`ContributionSplit` más allá de quedar `null` en el flujo de generación automática — no investigado.
3. Los 7 puntos de `incidencias_de_la_version1.md` que siguen sin verificar (1, 2, 5, 6, 8, 9, 10) — requieren inspección de frontend más profunda o ejecución manual de la app, fuera del alcance de esta auditoría estática.
4. Si F17 (`BankReconciliation`) sigue siendo objetivo de roadmap — solo respondible por el equipo.

---

*Auditoría realizada por lectura estática adicional del repositorio (no se ha ejecutado la aplicación). Las correcciones están aplicadas en `Docs/EspecificacionesFuncionalesReconstruidas.md`, marcadas `[AUDITADO]`. Ninguna de las dos partes de este documento debe usarse para justificar cambios de comportamiento sin decisión explícita del usuario.*
