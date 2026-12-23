# Especificaciones funcionales reconstruidas — GastosFamiliares

**Tipo de documento:** reverse engineering funcional (AS-IS). No es una checklist de trabajo ni justifica cambios de comportamiento existente — ver `Docs/DecisionesArquitectura.md` para el porqué arquitectónico y la constitución de Spec Kit (`.specify/memory/constitution.md`) para las reglas que gobiernan cambios futuros.

**Método:** lectura directa del código (controllers, use cases, entidades, migraciones SQL, frontend), de la suite de tests (`tests/`), y de la documentación existente (`Docs/PRD_GestionGastosFamiliares_v1.0.md`, `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md`, `Docs/DecisionesArquitectura.md`, `Docs/MODELOS_IA.md`, `Docs/incidencias_de_la_version1.md`). No se ha ejecutado la aplicación ni se ha modificado código para producir este documento.

**Convención de confianza por requisito:**
- **CONFIRMED** — verificado leyendo la implementación y/o un test que lo ejerce.
- **INFERRED** — deducido del código o de un documento de diseño, sin test directo que lo confirme.
- **LEGACY** — comportamiento heredado de una versión anterior (documentado en `incidencias_de_la_version1.md` o en decisiones D0xx) cuyo estado actual no se ha podido verificar con certeza total.

**Nota de auditoría (pasada posterior):** este documento fue auditado contra el repositorio para verificar cada incertidumbre marcada en la Fase 6 original. Los cambios resultantes están aplicados inline (marcados `[AUDITADO]`); el informe completo de la auditoría, con la clasificación SUPPORTED/PARTIALLY SUPPORTED/UNSUPPORTED/CONTRADICTED/LEGACY, está en `Docs/AuditoriaEspecificacionesFuncionales.md`. El hallazgo más relevante de la auditoría: **la mayoría de la API no exige autenticación** pese a tener JWT completamente montado — ver F6/RF6.6 corregido abajo.

---

## FASE 1 — Inventario de features

Features agrupadas por comportamiento relacionado (no por controller/clase individual):

| # | Feature |
|---|---|
| F1 | Captura y extracción de tickets por IA de visión |
| F2 | Revisión, edición y ciclo de vida de tickets |
| F3 | Repartos de gasto y aportación (splits) |
| F4 | Catálogo de clasificación de productos (artículos genéricos, equivalencias, categorías) |
| F5 | Proveedores y locales (establecimientos) |
| F6 | API REST y autenticación |
| F7 | Importación y conciliación de extractos bancarios |
| F8 | Copias de seguridad |
| F9 | Gastos periódicos (recurrentes) |
| F10 | Dashboard analítico |
| F11 | Informes y exportación CSV |
| F12 | Gestión de miembros familiares |
| F13 | Ajustes generales y catálogo de proveedores de IA |
| F14 | Bot de Telegram |
| F15 | Servicios de IA (visión e interpretación de texto) |
| F16 | Arranque y datos semilla |
| F17 | *(comportamiento legacy)* Conciliación bancaria explícita — placeholder nunca implementado |
| F18 | *(comportamiento legacy)* Incidencias reportadas de la v1 |

---

## FASE 2 — Priorización

| Categoría | Features |
|---|---|
| 1. Núcleo del producto | F1, F2, F3, F4, F5 |
| 2. APIs / contratos públicos | F6 |
| 3. Funcionalidad crítica | F7, F8, F9 |
| 4. Funcionalidad secundaria | F10, F11 |
| 5. Administración | F12, F13, F16 |
| 6. Integraciones | F14, F15 |
| 7. Comportamiento legacy | F17, F18 |

---

## FASE 3 — Especificaciones reconstruidas

### F1 — Captura y extracción de tickets por IA de visión

**Objetivo:** convertir una foto de ticket en datos estructurados (proveedor, líneas, IVA, importes) sin intervención manual, dejando marcado lo que la IA no pudo clasificar con confianza.

**Actores:** miembro familiar (vía Telegram), servicio de IA de visión (Groq/GLM/OpenAI-compatible/CLI), sistema.

**Escenarios:**
1. Miembro autorizado envía una foto por Telegram → ticket creado en estado `Pending` → procesado en segundo plano → resumen con botones enviado de vuelta.
2. La IA no encuentra un artículo genérico coincidente para una línea → línea marcada `RequiresReview=true`, código `UNKNOWN`.
3. El ticket coincide con otro ya existente (mismo proveedor + fecha + total) → se marca como posible duplicado, se avisa en el resumen de Telegram.
4. El proveedor detectado no existe en el catálogo → los datos detectados (tipo, dirección, NIF, etc.) se guardan en campos `Detected*` del ticket para poder dar de alta el proveedor en un toque.

**Requisitos funcionales:**
- RF1.1 (CONFIRMED) — Al recibir la foto, el ticket pasa a `ProcessingStatus.Processing`, se invoca `IVisionService.ProcessTicketImageAsync` con la imagen y el catálogo activo de artículos genéricos (código/nombre/IVA/keywords) serializado como JSON. Evidencia: `VisionProcessingUseCases.ProcessTicketAsync`.
- RF1.2 (CONFIRMED) — Si la llamada a IA falla, el ticket pasa a `ProcessingStatus.Failed` y se devuelve un mensaje de error; nunca lanza una excepción no controlada. Evidencia: mismo método, bloque try/catch alrededor de `ProcessTicketImageAsync`.
- RF1.3 (CONFIRMED) — Post-procesado por línea, nunca lanza: código de artículo genérico validado contra el catálogo activo; si no está en catálogo o la IA no devolvió código, se fuerza `GenericArticleCode="UNKNOWN"`, `RequiresReview=true`, `ClassificationSource="Fallback"`. Evidencia: `PostProcessLine`.
- RF1.4 (CONFIRMED) — Regla fiscal: si la línea no trae `VatRate`, se usa 21% (IVA general español) por defecto; si el artículo está en catálogo con IVA propio, ese IVA prevalece salvo que la línea ya traiga uno distinto del defecto. Evidencia: `PostProcessLine`.
- RF1.5 (CONFIRMED) — Cálculo de base imponible y cuota de IVA cuando faltan: si el ticket desglosa IVA (`HasVatBreakdown=true`) se calculan a partir de `LineTotal`/`VatRate`; si el IVA va incluido en el precio (`false`), se recalcula igual por diferencia inversa. Evidencia: `PostProcessLine`.
- RF1.6 (CONFIRMED) — Unidad de medida (`Unit`): si la IA no detecta unidad, se aplica el valor por defecto `"U."` (unidades) — mismo patrón defensivo que el código `UNKNOWN`. Evidencia: `PostProcessLine`, migración `V6__Add_unit_to_ticket_lines.sql`.
- RF1.7 (CONFIRMED) — Vinculación automática de proveedor: si el nombre extraído coincide (exacto/alias/subcadena) con un `Provider` existente, el ticket se enlaza automáticamente (`ProviderId`); si no hay coincidencia, se guardan los campos `Detected*` (tipo, dirección, ciudad, CP, NIF, teléfono, email, web) para uso posterior. Evidencia: `ProcessTicketAsync`, `IProviderRepository.FindByNameOrAliasAsync`.
- RF1.8 (CONFIRMED) — Detección de duplicados: dos tickets son "posible duplicado" si coinciden en nombre de proveedor + fecha + total (excluyendo el propio ticket). No bloquea la creación, solo marca `IsDuplicate=true` en el resultado. Evidencia: `ProcessTicketAsync`, `ITicketRepository.GetByProviderDateTotalAsync`; D012.
- RF1.9 (CONFIRMED) — El fallo al guardar líneas o al cargar el catálogo nunca aborta el procesado global — se registra el warning y se continúa con datos parciales/seguros. Evidencia: bloques try/catch alrededor de `AddRangeAsync` y `GetAllActiveAsync`.

**Reglas de negocio:** IVA general por defecto 21%; catálogo de artículos activo (`IsActive`) es la única fuente válida de códigos; "sin match" siempre implica revisión manual, nunca se descarta la línea.

**Casos límite:** ticket sin proveedor detectado (no se comprueba duplicado, RF1.8 requiere nombre no vacío); catálogo de artículos vacío o con error de carga (post-procesador marca todo para revisión); imagen no descargable (ver F14).

**Errores:** fallo de IA → `ProcessingStatus.Failed` + mensaje; fallo de guardado de líneas → log warning, ticket queda sin líneas pero no falla.

**Criterios de aceptación:** un ticket enviado por Telegram siempre termina en `Completed` o `Failed`, nunca se queda indefinidamente en `Processing`; cada línea tiene siempre `GenericArticleCode`, `VatRate`, `Unit` y `TaxBase`/`VatAmount` rellenos (reales o por defecto).

**Dependencias:** F14 (Telegram, origen de la imagen), F15 (servicio de IA), F4 (catálogo de artículos), F5 (catálogo de proveedores).

**Evidencia:** `src/GastosFamiliares.Application/UseCases/VisionProcessingUseCases.cs`; tests `tests/GastosFamiliares.Application.Tests/UseCases/VisionProcessingUseCasesTests.cs`; `Docs/DecisionesArquitectura.md` D012, D031, D032; PRD §5.2; UX Specs §2.1.

**Nivel de confianza global:** alto (lógica central, con test dedicado y comentarios explícitos de diseño).

---

### F2 — Revisión, edición y ciclo de vida de tickets

**Objetivo:** permitir corregir/completar lo que la IA extrajo (o introducir un gasto 100% manual), y llevar el ticket por sus estados de validación.

**Actores:** miembro adulto (backoffice), miembro autorizado (Telegram, validación rápida).

**Escenarios:** guardar una revisión completa desde el backoffice; crear un gasto manual sin foto; validar/rechazar/marcar-para-revisar desde Telegram con un tap; borrar un ticket; navegar tickets con anterior/siguiente; normalizar un texto de línea a un artículo genérico.

**Requisitos funcionales:**
- RF2.1 (CONFIRMED) — `SaveReviewAsync` sustituye por completo cabecera, líneas y ambos tipos de split del ticket (borra todo lo existente y vuelve a insertar) — no hace un merge parcial. Evidencia: `TicketReviewUseCases.SaveReviewAsync`.
- RF2.2 (CONFIRMED) — `ValidationStatus` tiene 4 valores (`Pending`, `Valid`, `Invalid`, `NeedsReview`); las transiciones válidas desde la API son a `Valid`/`Invalid`/`NeedsReview`; intentar volver a `Pending` lanza `ArgumentException`. Evidencia: `TicketsController.UpdateStatus`, enum `ValidationStatus`.
- RF2.3 (CONFIRMED) — Un gasto manual (`TicketManualExpenseUseCases.CreateManualExpenseAsync`) siempre nace `ProcessingStatus.Completed` + `ValidationStatus.Pending` + `EntryMethod.Manual`, sin pasar por IA. Evidencia: `TicketManualExpenseUseCases.cs`.
- RF2.4 (CONFIRMED) — Borrar un ticket (`DeleteAsync`) borra en cascada sus líneas y ambos tipos de split antes de borrar la cabecera — no depende de `ON DELETE CASCADE` de SQLite. Evidencia: `TicketReviewUseCases.DeleteAsync`.
- RF2.5 (CONFIRMED) — Normalización de línea: busca una `ArticleEquivalence` por texto específico; si no existe pero se pasa un nombre de artículo genérico válido, la crea automáticamente (aprendizaje incremental del catálogo). Evidencia: `NormalizeLineAsync`.
- RF2.6 (CONFIRMED) — El filtrado server-side de `GET /api/tickets` solo soporta un criterio a la vez: si vienen `FromDate`+`ToDate` se usa rango de fechas (ignorando `MemberId` aunque también venga informado); si no, y viene `MemberId`, se filtra por miembro; en cualquier otro caso se devuelven todos los tickets. Evidencia: `TicketUseCases.GetFilteredAsync`.
- RF2.7 (INFERRED) — El resto de filtros visibles en el backoffice (proveedor, categoría, estado, búsqueda de texto, paginación) se aplican en el frontend sobre el resultado ya traído del backend, no en el servidor. Evidencia: `frontend/src/pages/TicketsPage.tsx` (`filteredData` con `useMemo`).
- RF2.8 (CONFIRMED) — `GET /api/tickets/{id}/image` resuelve rutas relativas contra el `ContentRootPath` de la app (no `AppContext.BaseDirectory`) y devuelve 404 explícito si el fichero no existe. Evidencia: `TicketsController.GetImage`.

**Reglas de negocio:** revisión = reemplazo total, no parche; borrado = cascada explícita en aplicación.

**Casos límite:** filtro combinado fecha+miembro (RF2.6, el miembro se ignora — comportamiento no documentado explícitamente en PRD/UX, posible sorpresa); ticket sin imagen (`ImagePath` nulo) — `GetImage` devuelve 404 con mensaje, no 500.

**Errores:** `KeyNotFoundException` (404) en cualquier operación sobre un ticket inexistente; `DomainException` si los splits no cuadran (ver F3).

**Criterios de aceptación:** guardar una revisión deja el ticket con exactamente las líneas y splits enviados en el request, ni más ni menos.

**Dependencias:** F1 (origen de los datos), F3 (splits), F4 (normalización), F5 (proveedor/local).

**Evidencia:** `TicketReviewUseCases.cs`, `TicketManualExpenseUseCases.cs`, `TicketUseCases.cs`, `TicketsController.cs`; tests `TicketReviewUseCasesTests.cs`, `TicketUseCasesTests.cs`, `TicketsControllerTests.cs`; UX Specs §2.2–2.4, §3.3.

**Nivel de confianza global:** alto.

---

### F3 — Repartos de gasto y aportación (splits)

**Objetivo:** repartir cada ticket entre miembros de dos formas independientes: quién debe pagar (`ExpenseSplit`) y quién puso el dinero (`ContributionSplit`).

**Actores:** miembro adulto (backoffice).

**Requisitos funcionales:**
- RF3.1 (CONFIRMED) — Los porcentajes de un tipo de split (expense o contribution) deben sumar 100% con una tolerancia de ±0.01; si no, se lanza `DomainException` con el detalle de la suma real. Evidencia: `TicketReviewUseCases.ValidateSplitPercentages`.
- RF3.2 (CONFIRMED) — Los importes de un tipo de split deben sumar el total del ticket, con tolerancia relativa (`max(0.01, |total|·0.01/100)`); si no, `DomainException`. Evidencia: `ValidateSplitAmounts`.
- RF3.3 (CONFIRMED) — Ambas validaciones son independientes por tipo (expense vs. contribution) y solo se ejecutan si la lista correspondiente no está vacía — un ticket puede guardarse sin ningún split de un tipo. Evidencia: `SaveReviewAsync`.
- RF3.4 (CONFIRMED) — Reparto igualitario automático (usado por F7 al confirmar movimientos bancarios): se reparte a partes iguales entre los miembros de la cuenta, y el **último** miembro de la lista absorbe el resto de redondeo para que la suma cuadre exacto a 100%/al total. Evidencia: `BankStatementImportReviewUseCases.BuildEqualSplits`.
- RF3.5 (INFERRED) — El frontend ofrece redistribución equitativa manual vía un popover reutilizable (`splits.ts::redistributeEqual`), fuera del flujo de importación bancaria. Evidencia: D019, D020; `frontend/src/utils/splits.ts` (no leído línea a línea, referenciado por Decisión D019).

**Reglas de negocio:** un split sin porcentaje que sume 100% (con tolerancia) es un ticket inválido — el backend rechaza el guardado completo, no guarda parcialmente.

**Casos límite:** ticket con total 0 (la tolerancia de importe se reduce a 0.01 absoluto ya que `Math.Abs(0)*0.01/100=0`); un solo miembro en el reparto (100%/total exacto, sin redondeo).

**Errores:** `DomainException` (mapeada probablemente a 400 por el pipeline de errores de WebApi — no verificado el middleware exacto en este documento).

**Criterios de aceptación:** cualquier combinación de splits que sume 100%±0.01 y total±tolerancia se acepta; cualquier otra se rechaza con mensaje explicando la suma real vs. la esperada.

**Dependencias:** F2 (se guardan como parte de la revisión del ticket), F7 (los usa para movimientos bancarios), F12 (miembros).

**Evidencia:** `TicketReviewUseCases.cs` (ValidateSplitPercentages/Amounts), `BankStatementImportReviewUseCases.cs` (BuildEqualSplits); `tests/GastosFamiliares.Domain.Tests/Entities/SplitTests.cs`; PRD §5.5; UX Specs §2.5, §3.3.

**Nivel de confianza global:** alto.

---

### F4 — Catálogo de clasificación de productos

**Objetivo:** mantener un catálogo de "artículos genéricos" (con código, IVA, categoría, keywords) y las equivalencias texto-específico → artículo-genérico que permiten a la IA y al usuario clasificar cada línea de ticket de forma consistente.

**Actores:** miembro adulto (backoffice), IA de visión (consumidor del catálogo), sistema (aprendizaje automático de equivalencias, ver RF2.5).

**Requisitos funcionales:**
- RF4.1 (CONFIRMED) — El nombre de un artículo genérico es único; crear uno duplicado lanza `InvalidOperationException` con mensaje explícito. Evidencia: `GenericArticleUseCases.CreateAsync`.
- RF4.2 (CONFIRMED) — `ArticleOrigin` por defecto es `Manual` si no se especifica o no es reconocido; el valor `Predefined` se reserva para el catálogo semilla (F16). Evidencia: `GenericArticleUseCases.CreateAsync`, `SeedDataService`.
- RF4.3 (CONFIRMED) — Solo los artículos con `IsActive=true` se envían a la IA como catálogo de clasificación (`GetAllActiveAsync`). Evidencia: `VisionProcessingUseCases.ProcessTicketAsync`.
- RF4.4 (CONFIRMED) — Cada `ArticleEquivalence` mapea un texto específico exacto a un único artículo genérico; si el artículo genérico referenciado ya no existe, la equivalencia queda "huérfana" (se loguea warning, no se autoborra). Evidencia: `TicketReviewUseCases.NormalizeLineAsync` (rama `EquivalenceOrphaned`).
- RF4.5 (CONFIRMED) — Categorías son una lista plana con nombre e `IsActive`, sin jerarquía. Evidencia: `Category.cs`, `CategoryUseCases.cs`.

**Reglas de negocio:** nombre de artículo genérico único (case-sensitive, no verificado explícitamente case-insensitive); catálogo enviado a la IA excluye artículos inactivos y sin código.

**Casos límite:** equivalencia huérfana (artículo genérico borrado tras crear la equivalencia) — se devuelve resultado "sin match" en vez de error.

**Errores:** `InvalidOperationException` (nombre duplicado) → mapeado a error HTTP por el pipeline global (no verificado el código exacto).

**Dependencias:** F1 (consumidor), F2 (normalización manual), F16 (semilla inicial).

**Evidencia:** `GenericArticleUseCases.cs`, `ArticleEquivalenceUseCases.cs`, `CategoryUseCases.cs`; migración `V3__Fiscal_classification.sql`; tests `GenericArticleTests.cs`, `ArticleEquivalenceTests.cs`, `CategoryTests.cs`, repositorios correspondientes; UX Specs §3.4–3.5.

**Nivel de confianza global:** alto.

---

### F5 — Proveedores y locales

**Objetivo:** mantener el catálogo de establecimientos (`Provider` = cadena/marca, `Location` = sucursal física) y su tipo de actividad, con alta automática desde un ticket no reconocido.

**Actores:** miembro adulto (backoffice), sistema (alta automática vía Telegram, ver F1/F14).

**Requisitos funcionales:**
- RF5.1 (CONFIRMED) — `ProviderType` es un catálogo abierto: al crear/editar un `Provider` o `Location`, el tipo en texto libre se resuelve contra el catálogo existente por coincidencia case-insensitive; si no hay coincidencia, se añade como nueva entrada (con la casing tal cual se escribió). El usuario/IA nunca queda bloqueado por una lista cerrada. Evidencia: `ProviderUseCases.ResolveTypeAsync`; D0xx no numerada explícita, pero descrita en el propio comentario XML del método.
- RF5.2 (CONFIRMED) — Borrar un `Provider` con locales o tickets asociados se rechaza con `InvalidOperationException` y mensaje indicando cuántos hay — el usuario debe desactivarlo en vez de borrarlo. Evidencia: `ProviderUseCases.DeleteAsync`; comentario indica que es porque la FK no tiene cascada (`V1__Initial_schema.sql`).
- RF5.3 (CONFIRMED) — `CreateFromTicketAsync` (disparado desde Telegram, callback `createprovider:{ticketId}`): idempotente si el ticket ya está vinculado a un proveedor (no-op, devuelve el existente); reutiliza un `Provider` existente por nombre exacto si apareció entre medias (evita duplicar cuando dos tickets del mismo comercio nuevo llegan casi a la vez); crea también un `Location` con todos los campos `Detected*` del ticket, y limpia esos campos del ticket tras vincularlo. Evidencia: `ProviderUseCases.CreateFromTicketAsync`.
- RF5.4 (CONFIRMED) — Si el ticket no tiene proveedor detectado (`Description` vacío) y no está ya vinculado, `CreateFromTicketAsync` lanza `InvalidOperationException`. Evidencia: mismo método.

**Reglas de negocio:** el catálogo de tipos de establecimiento nunca es una enumeración cerrada (decisión explícita, D0xx en `DecisionesArquitectura.md` sobre "el tipo de establecimiento no está basado en una tabla... es libre").

**Casos límite:** dos tickets simultáneos del mismo comercio nuevo → un solo `Provider` (RF5.3); proveedor con solo locales, sin tickets, o viceversa → igualmente bloqueado el borrado (RF5.2 cuenta ambos).

**Dependencias:** F1 (origen de los datos `Detected*`), F14 (disparador del alta vía Telegram).

**Evidencia:** `ProviderUseCases.cs`, `ProvidersController.cs`, `LocationUseCases.cs`; migraciones `V8__Add_provider_types_table.sql`, `V9__Add_contact_and_fiscal_fields_to_locations_and_tickets.sql`; tests `ProviderRepositoryTests.cs`, `ProviderTypeRepositoryTests.cs`, `ProvidersControllerTests.cs`; UX Specs §3.6.

**Nivel de confianza global:** alto.

---

### F6 — API REST y autenticación

**Objetivo:** exponer todas las capacidades del sistema como API HTTP consumida por el frontend SPA (y potencialmente por integraciones externas vía Swagger).

**Actores:** frontend SPA (cliente principal), cualquier cliente HTTP autenticado.

**Requisitos funcionales:**
- RF6.1 (CONFIRMED) — Autenticación JWT: `POST /api/auth/login` valida usuario/contraseña (BCrypt) contra la entidad `Member` unificada y devuelve un token; `GET /api/auth/me` devuelve el usuario actual a partir del token. Evidencia: `AuthUseCases.cs`, `AuthController.cs`; D004, D030.
- RF6.2 (CONFIRMED) — Login con credenciales inválidas (usuario inexistente o contraseña incorrecta) lanza `UnauthorizedAccessException` en ambos casos — mismo mensaje genérico "Invalid credentials", sin distinguir cuál de los dos falló. Evidencia: `AuthUseCases.LoginAsync`.
- RF6.3 (CONFIRMED) — 17 controllers, ~70 endpoints en total (inventario completo abajo). Enums se serializan como string (`JsonStringEnumConverter` global), no como enteros. Evidencia: grep de atributos `[Http*]`; D018.
- RF6.4 (CONFIRMED) — Documentación interactiva vía Swagger/Swashbuckle con `<summary>` XML en los 17 controllers. Evidencia: presencia de `Swashbuckle.AspNetCore.*` en `bin/`, sesión de trabajo previa documentada en memoria del proyecto.
- RF6.5 (INFERRED) — No hay versionado de API (`/api/v1/...`); todas las rutas son planas bajo `/api/`. Confirma D011 ("sin versionado en M001... revisable si se añade acceso remoto").
- RF6.6 **[AUDITADO — corregido]** (CONFIRMED, hallazgo crítico) — `BackupsController` es el **único** controller protegido con `[Authorize]`. `Program.cs` llama a `builder.Services.AddAuthorization()` sin ningún `FallbackPolicy` y no aplica `.RequireAuthorization()` global a `MapControllers()`; en ASP.NET Core eso significa que un endpoint sin `[Authorize]` explícito se sirve sin exigir token, aunque `UseAuthentication()`/`UseAuthorization()` estén activos en el pipeline. Los otros 16 controllers (Tickets, Members, Providers, Locations, Categories, GenericArticles, ArticleEquivalences, PeriodicExpenses, Banks, BankAccounts, BankStatementImports, Dashboard, Reports, Settings, Auth, Health) son alcanzables **sin JWT válido** pese a que toda la infraestructura JWT está completa y operativa. Evidencia: `src/GastosFamiliares.WebApi/Program.cs` líneas 209–235, 289 (`AddAuthentication`/`AddAuthorization`/`AddControllers`/`MapControllers`, sin `RequireAuthorization`); ausencia de `[Authorize]` en los 16 ficheros de `Controllers/*.cs` restantes.
- RF6.7 **[AUDITADO — nuevo]** (CONFIRMED) — Mapeo global de excepciones a HTTP (`ErrorHandlerMiddleware`, `IExceptionHandler`): `UnauthorizedAccessException`→401, `KeyNotFoundException`→404, `Domain.Exceptions.DomainException`→400, `ArgumentException`→400, `InvalidOperationException`→**409** (no 500 — corrige la ambigüedad de la versión anterior de este documento), cualquier otra excepción→500 genérico (mensaje no filtrado: "An unexpected error occurred."). Respuesta siempre `application/problem+json`. Evidencia: `src/GastosFamiliares.WebApi/Middleware/ErrorHandlerMiddleware.cs`.
- RF6.8 **[AUDITADO — nuevo]** (CONFIRMED) — El host no arranca sin `JwtSettings:SecretKey` configurado: `Program.cs` lo exige con `?? throw new InvalidOperationException(...)` antes de construir el `WebApplicationBuilder`; la excepción la captura el `try/catch` de nivel superior, que hace `Log.Fatal` y termina sin volver a lanzar (el proceso sale del `try` sin `app.Run()`, no hay reintento). Evidencia: `Program.cs` línea 41 y bloque `catch (Exception ex)` final.

**Inventario de endpoints (evidencia = atributos de ruta leídos directamente):**

| Controller | Ruta base | Endpoints |
|---|---|---|
| AuthController | `/api/auth` | POST `/login`, GET `/me` |
| MembersController | `/api/members` | GET, GET `/{id}`, POST, PUT `/{id}`, PUT `/{id}/password`, DELETE `/{id}` |
| TicketsController | `/api/tickets` | GET, GET `/ids`, GET `/{id}`, POST, PUT `/{id}/review`, DELETE `/{id}`, PATCH `/{id}/status`, GET `/{id}/image`, POST `/normalize` |
| ProvidersController | `/api/providers` | GET, GET `/{id}`, POST, PUT `/{id}`, DELETE `/{id}`, GET `/vision`, GET `/text`, POST `/test-connection` |
| LocationsController | `/api/locations` | GET, GET `/{id}`, POST, PUT `/{id}`, DELETE `/{id}` |
| CategoriesController | `/api/categories` | GET, GET `/{id}`, POST, PUT `/{id}`, DELETE `/{id}` |
| GenericArticlesController | `/api/genericarticles` | GET, GET `/{id}`, POST, PUT `/{id}`, DELETE `/{id}` |
| ArticleEquivalencesController | `/api/articleequivalences` | GET, POST, DELETE `/{id}` |
| PeriodicExpensesController | `/api/periodicexpenses` | GET, GET `/{id}`, POST, PUT `/{id}`, DELETE `/{id}` |
| BanksController | `/api/banks` | GET, GET `/{id}`, POST, PUT `/{id}`, DELETE `/{id}`, POST `/{id}/learn-format` |
| BankAccountsController | `/api/bankaccounts` | GET, GET `/{id}`, POST, PUT `/{id}`, PUT `/{id}/members`, DELETE `/{id}`, GET `/{id}/balance` |
| BankStatementImportsController | `/api/bank-imports` | GET, POST `/upload`, GET `/{id}`, GET `/{id}/records`, GET `/{id}/review`, POST `/{id}/confirm`, DELETE `/{id}` |
| DashboardController | `/api/dashboard` | GET `/summary` |
| ReportsController | `/api/reports` | GET `/{type}`, GET `/{type}/export` |
| BackupsController *(Authorize)* | `/api/backups` | GET, POST `/trigger`, POST `/{filename}/restore`, GET `/settings`, PUT `/settings`, GET `/status` |
| SettingsController | `/api/settings` | GET, PUT |
| HealthController | `/api/health` | GET |

**Dependencias:** todas las demás features cuelgan de este contrato.

**Evidencia:** todos los ficheros de `src/GastosFamiliares.WebApi/Controllers/*.cs`; tests `tests/GastosFamiliares.WebApi.Tests/Controllers/*.cs` (uno por controller salvo `BackupsController` y `HealthController`, ver Fase 5).

**Nivel de confianza global:** alto — inventario de rutas y modelo de autorización ambos confirmados por lectura directa de `Program.cs` y `ErrorHandlerMiddleware.cs` (auditoría posterior).

---

### F7 — Importación y conciliación de extractos bancarios

**Objetivo:** subir un extracto bancario (CSV), reconocer su formato mediante IA la primera vez, parsear los movimientos, detectar duplicados frente a importaciones anteriores, y convertir los movimientos confirmados en tickets con reparto automático.

**Actores:** miembro adulto (sube el extracto y confirma), IA de interpretación de texto (aprendizaje de formato).

**Escenarios:** aprender el formato de un banco nuevo subiendo un CSV de muestra; importar un extracto de un banco ya conocido (sin IA); revisar duplicados antes de confirmar; confirmar generando tickets; consultar el saldo calculado de una cuenta.

**Requisitos funcionales:**
- RF7.1 (CONFIRMED) — `POST /api/banks/{id}/learn-format` analiza un fichero de muestra vía IA (`IStatementFormatService.AnalyzeFormatAsync`) y persiste el resultado (delimitador, columnas, líneas a saltar) serializado como JSON en `Bank.FileHelpersConfig`. Una vez aprendido, las importaciones futuras de ese banco no vuelven a llamar a la IA. Evidencia: `StatementFormatUseCases.LearnFormatAsync`; D036, D037.
- RF7.2 (CONFIRMED) — `ParseAsync` exige que el banco ya tenga `FileHelpersConfig` (si no, `InvalidOperationException` — "learn format first"); transiciones de estado del import: `Pending → Parsing → Parsed` (éxito) o `→ Failed` (excepción de parseo, que se relanza tras marcar el estado). Evidencia: `StatementImportUseCases.ParseAsync`.
- RF7.3 (CONFIRMED) — Detección de duplicados en revisión: un registro es duplicado si existe otro con el mismo `ImportHash` y estado `Imported` en **otro** lote de importación distinto — no compara dentro del mismo lote. Evidencia: `BankStatementImportReviewUseCases.GetReviewDataAsync`; D039.
- RF7.4 (CONFIRMED) — `ConfirmImportAsync`: por cada registro confirmado se crea un `Ticket` con `EntryMethod.BankStatement`, vinculado 1:1 al `BankStatementRecord` (`BankStatementRecordId`), con una única línea (`OriginalText` = descripción del movimiento). Evidencia: `ConfirmImportAsync`; D034.
- RF7.5 (CONFIRMED) — Signo del importe determina el tipo: `Amount >= 0` → `TicketType.Ingreso`; negativo → `TicketType.Gasto`. Evidencia: mismo método.
- RF7.6 (CONFIRMED) — Ingresos **no** generan `ExpenseSplit` (no son un gasto compartido); generan un `ContributionSplit` al 100% para un único miembro receptor, resuelto por prioridad: (1) receptor explícito indicado en la revisión, (2) quien subió el extracto (si es miembro de la cuenta), (3) reparto igualitario entre todos los miembros de la cuenta como último recurso. Evidencia: comentario XML + código en `ConfirmImportAsync`.
- RF7.7 (CONFIRMED) — Gastos (importe negativo) generan tanto `ExpenseSplit` como `ContributionSplit` igualitarios entre todos los miembros de la cuenta (usa `BuildEqualSplits`, ver RF3.4). Evidencia: mismo método.
- RF7.8 (CONFIRMED) — Registros ni confirmados ni rechazados explícitamente, que sigan en estado `Pending`, se marcan `Duplicate` al confirmar (limpieza automática del resto del lote). Evidencia: mismo método.
- RF7.9 (CONFIRMED) — `ConfirmImportAsync` exige que la cuenta bancaria tenga al menos un miembro asociado; si no, `InvalidOperationException` — no se pueden crear splits sin miembros. Evidencia: mismo método.
- RF7.10 (CONFIRMED) — Saldo de cuenta (`GET /api/bankaccounts/{id}/balance`) = `InitialBalance` + suma con signo de todos los movimientos posteriores a `InitialBalanceDate` — cálculo derivado en cada consulta, no un campo persistido. Evidencia: `BankAccountUseCases.GetBalanceAsync`; migración `V10__Ticket_type_and_bank_account_balance.sql`.
- RF7.11 (CONFIRMED) — El import registra quién lo subió (`ImportedByMemberId`); solo se usa como candidato a receptor de ingresos si sigue siendo miembro de la cuenta en el momento de confirmar. Evidencia: migración `V11__Bank_statement_import_uploader.sql`; RF7.6.

**Reglas de negocio:** un movimiento bancario importado nunca lleva desglose de IVA (`TaxBase=0`, `VatTotal=0`, `VatRate=0` en su línea única) — se trata como gasto/ingreso sin IVA, a diferencia de un ticket de compra.

**Casos límite:** cuenta con un solo miembro (reparto igualitario = 100% a ese miembro); registro sin `ImportHash` (no participa en la detección de duplicados, RF7.3 lo excluye implícitamente al comprobar `!string.IsNullOrEmpty`).

**Errores:** `KeyNotFoundException` (import/cuenta/banco/registro inexistente); `InvalidOperationException` (formato no aprendido, cuenta sin miembros).

**Criterios de aceptación:** tras confirmar, cada registro queda en exactamente uno de los tres estados terminales (`Imported`, `Rejected`, `Duplicate`); el número de tickets creados es igual al número de `ConfirmedRecordIds`.

**Dependencias:** F3 (splits), F15 (IA de interpretación para aprender formato), F2/F1 (los tickets creados usan la misma infraestructura de gasto).

**Evidencia:** `StatementImportUseCases.cs`, `BankStatementImportReviewUseCases.cs`, `StatementFormatUseCases.cs`, `BankAccountUseCases.cs`; migraciones V4, V10, V11; tests `StatementImportUseCasesTests.cs`, `BankStatementImportReviewUseCasesTests.cs`, `StatementFormatUseCasesTests.cs`, `BankStatementParserServiceTests.cs`; D034–D040.

**Nivel de confianza global:** alto — es el flujo con más tests dedicados y comentarios explícitos de por qué de todo el sistema.

---

### F8 — Copias de seguridad

**Objetivo:** proteger los datos (BD SQLite + imágenes de tickets) con snapshots consistentes, programables, con retención automática y una copia externa opcional vía Telegram.

**Actores:** administrador (backoffice), Quartz.NET (scheduler), bot de Telegram (canal externo de subida/recepción).

**Requisitos funcionales:**
- RF8.1 (CONFIRMED) — El snapshot de BD se genera con `VACUUM INTO` sobre un fichero temporal — garantiza una copia consistente sin bloquear la BD en uso durante todo el proceso. Evidencia: `BackupService.VacuumDatabaseAsync`.
- RF8.2 (CONFIRMED) — Cada backup creado (manual o programado) se sube automáticamente al canal de Telegram configurado (`Backup:TelegramChannelId`), si hay uno — aplica a todas las vías de creación, no solo al job programado. Evidencia: comentario `// Upload to Telegram if a channel is configured — applies to every backup` en `CreateBackupAsync`.
- RF8.3 (CONFIRMED) — La subida a Telegram es best-effort: si falla, se loguea como warning y **no** hace fallar el backup — el fichero ya existe en disco en ese punto. Evidencia: comentario XML de `TryUploadToTelegramAsync`.
- RF8.4 (CONFIRMED) — Si `Backup:TelegramChannelId` no es un entero válido, se salta la subida con warning explícito (no excepción) — mensaje verificado literalmente: *"Backup:TelegramChannelId {ChannelIdValue} is not a valid integer"*. Evidencia: `Log.TelegramUploadSkippedInvalidChannel`.
- RF8.5 (CONFIRMED) — Retención automática (`ApplyRetentionAsync`) basada en `Backup:RetentionDays` (default 30 si no configurado). Evidencia: `BackupsController.GetSettings` default, `BackupService.ApplyRetentionAsync`.
- RF8.6 (CONFIRMED) — Programación por defecto: cron `0 0 3 * * ?` (3:00 AM diario) si no hay ajuste explícito. Evidencia: `BackupsController.GetSettings`.
- RF8.7 (CONFIRMED) — Recepción de backups vía Telegram: solo acepta documentos cuyo nombre empiece por `backup_` y termine en `.zip`; cualquier otro documento se rechaza con mensaje pidiendo una foto para tickets. El fichero recibido **solo se almacena** en el directorio de backups — restaurarlo es siempre una acción explícita y separada desde el backoffice, nunca automática, para que nunca sobrescriba datos en silencio. Evidencia: `TelegramMessageHandler.HandleDocumentAsync`.
- RF8.8 (CONFIRMED) — Validación de `TelegramChannelId` en `PUT /api/backups/settings`: si no está vacío y no parsea como `long`, se rechaza con 400 y mensaje en español indicando el formato esperado. Evidencia: `BackupsController.UpdateSettings`.
- RF8.9 (INFERRED) — `BackupsController` es el único controller con `[Authorize]` explícito verificado en este documento — indicaría que backups es una operación considerada más sensible que el resto del CRUD. No se ha verificado si hay una política de autorización global que cubra a los demás igualmente.

**Reglas de negocio:** un backup nunca se resuelve contra `AppContext.BaseDirectory` en modo dev — usa el `ContentRootPath`/CWD correcto (ver memoria del proyecto sobre este pitfall ya corregido).

**Casos límite:** canal de Telegram mal configurado (RF8.4, no rompe el backup); backup restaurado desde un fichero recibido por Telegram (dos pasos separados, RF8.7).

**Errores:** `InvalidOperationException` en creación de backup → 500 con `Problem()`; fallo de Telegram → nunca error visible al usuario del backup en sí.

**Dependencias:** F14 (canal de subida/recepción), F13 (ajustes).

**Evidencia:** `BackupService.cs`, `BackupJob.cs`, `BackupScheduleManager.cs`, `BackupsController.cs`, `TelegramMessageHandler.HandleDocumentAsync`; tests `BackupServiceTests.cs`, `BackupJobTests.cs`; `Docs/ManualUsuario.html` (sección de backups, documentada en sesión previa); D033.

**Nivel de confianza global:** alto.

---

### F9 — Gastos periódicos (recurrentes)

**Objetivo:** generar automáticamente tickets de gasto recurrente (alquiler, suscripciones, etc.) según una periodicidad configurada, sin intervención manual.

**Actores:** sistema (`PeriodicExpenseGeneratorService`, `BackgroundService`).

**Requisitos funcionales:**
- RF9.1 (CONFIRMED) — Ciclo de generación cada hora (`Task.Delay(TimeSpan.FromHours(1))`) mientras la app está en marcha; no usa Quartz (a diferencia de backups) sino un `BackgroundService` con bucle propio. Evidencia: `PeriodicExpenseGeneratorService.ExecuteAsync`.
- RF9.2 (CONFIRMED) — Un gasto periódico está "vencido" si `IsActive=true` y `NextDate <= hoy (UTC)`. Evidencia: `GenerateDueExpensesAsync`.
- RF9.3 (CONFIRMED) — Por cada vencido: crea un `Ticket` (`EntryMethod.Manual`, `ProcessingStatus.Completed`, `ValidationStatus.Pending`, sin IVA — `TaxBase=Total`, `VatTotal=0`), copia los `ExpenseSplits`/`ContributionSplits` predefinidos en el gasto periódico, y avanza `NextDate` según la periodicidad (`Weekly`→+7 días, `Monthly`→+1 mes, `Quarterly`→+3 meses, `Yearly`→+1 año). Evidencia: `GenerateDueExpensesAsync`, `PeriodicExpenseUseCases.AdvanceNextDate`.
- RF9.4 (CONFIRMED) — `RegisteredByMemberId` se fija siempre a `1` (hardcoded) para los tickets generados automáticamente — no configurable por gasto periódico. Ver Fase 5 (gap).
- RF9.5 (CONFIRMED) — El fallo al procesar un gasto periódico concreto se loguea y **no** interrumpe el resto del lote ni el ciclo. Evidencia: try/catch por gasto dentro del bucle `foreach`.
- RF9.6 **[AUDITADO — nuevo]** (CONFIRMED) — Si crear el `Ticket` falla, `NextDate` **no avanza** — el siguiente ciclo (una hora después) reintentará el mismo gasto como vencido, en vez de perderlo silenciosamente. Comportamiento explícitamente probado, no incidental. Evidencia: test `GenerateDueExpensesAsync_TicketCreationFails_DoesNotAdvanceNextDate`.
- RF9.7 **[AUDITADO — nuevo]** (CONFIRMED) — Un gasto periódico sin splits definidos (`ExpenseSplits`/`ContributionSplits` vacíos) genera igualmente el ticket, simplemente sin llamar a `AddRangeAsync` para ninguno de los dos tipos. Evidencia: test `GenerateDueExpensesAsync_ExpenseWithNoSplits_StillCreatesTicket`.
- RF9.8 **[AUDITADO — nuevo]** (INFERRED) — Los splits copiados al ticket generado llevan `PeriodicExpenseId=null` — el `ExpenseSplit`/`ContributionSplit` del ticket generado no queda enlazado de vuelta al gasto periódico origen (la entidad tiene un campo `PeriodicExpenseId` que en este flujo queda sin usar). Evidencia: test `GenerateDueExpensesAsync_CopiesSplitsToGeneratedTicket` (aserción explícita `s.PeriodicExpenseId == null`); no se ha leído `ExpenseSplit.cs`/`ContributionSplit.cs` para confirmar el propósito general de ese campo, de ahí INFERRED y no CONFIRMED.

**Reglas de negocio:** un gasto periódico define sus splits una vez (en el CRUD) y se reutilizan sin cambios en cada generación — no se recalculan contra los miembros activos del momento.

**Casos límite:** gasto periódico desactivado a mitad de vencimientos acumulados (no genera nada hasta reactivarse, y entonces genera solo la instancia actual, no las que se "perdieron" mientras estaba inactivo — `NextDate` no avanza si `IsActive=false`); fallo de creación del ticket → reintento en el siguiente ciclo (RF9.6).

**Errores:** ninguno propagado — todo capturado y logueado por diseño (RF9.5); fallo puntual no consume el vencimiento (RF9.6).

**Dependencias:** F2 (crea tickets), F3 (splits predefinidos).

**Evidencia:** `PeriodicExpenseGeneratorService.cs`, `PeriodicExpenseUseCases.cs`; test `PeriodicExpenseGeneratorTests.cs` (en `Application.Tests` aunque la clase vive en `Infrastructure`; el nombre del namespace del fichero es `GastosFamiliares.Application.Tests.UseCases` pero instancia y ejerce `GastosFamiliares.Infrastructure.Services.PeriodicExpenseGeneratorService` directamente — **[AUDITADO]**: confirmado que sí es un test real y completo de la clase de Infrastructure, no solo de `AdvanceNextDate`; la incertidumbre de la Fase 6 original queda resuelta, solo persiste la desviación de convención de ubicación del fichero, ver Fase 5); UX Specs §3.9; PRD §5.6.

**Nivel de confianza global:** alto para el mecanismo, con 8 tests directos sobre el propio `BackgroundService` (auditoría confirma cobertura mayor de la estimada inicialmente); el `RegisteredByMemberId=1` hardcoded es una debilidad conocida (ver Fase 5).

---

### F10 — Dashboard analítico

**Objetivo:** dar una vista resumen configurable por widgets del estado financiero familiar en un periodo.

**Actores:** cualquier miembro con acceso al backoffice.

**Requisitos funcionales:**
- RF10.1 (CONFIRMED) — `GET /api/dashboard/summary` agrega en una sola respuesta: gasto total, pendientes, comparación vs. periodo anterior (variación %), desglose por categoría, por miembro (aportación/gasto/balance), top 10 productos, top 10 proveedores, evolución temporal. Evidencia: `DashboardUseCases.GetDashboardSummaryAsync`.
- RF10.2 (CONFIRMED) — El porcentaje de cambio vs. periodo anterior solo se calcula si hay un total anterior distinto de cero; si no, queda `null` (no se fuerza a 0% ni infinito). Evidencia: mismo método.
- RF10.3 (CONFIRMED) — Balance por miembro = `Contribution - Expense` (positivo = puso más de lo que gastó). Evidencia: mismo método.
- RF10.4 (INFERRED) — El dashboard es configurable por widgets en el frontend (catálogo de widgets, modo edición) según UX Specs §3.1, aunque el backend simplemente sirve todos los datos agregados en una respuesta única — la composición/orden de widgets es responsabilidad del frontend.

**Reglas de negocio:** ausencia total de datos en el periodo se loguea como warning (no error) — dashboard vacío es un estado válido, no un fallo.

**Dependencias:** F2 (tickets como fuente), F3 (splits para desglose por miembro).

**Evidencia:** `DashboardUseCases.cs`, `DashboardController.cs`; test `DashboardControllerTests.cs`, `DashboardRepositoryTests.cs`; UX Specs §3.1.

**Nivel de confianza global:** alto.

---

### F11 — Informes y exportación CSV

**Objetivo:** ofrecer 5 tipos de informe analítico con gráfico + tabla, exportables a CSV.

**Requisitos funcionales:**
- RF11.1 (CONFIRMED) — 5 tipos: `AportacionVsGasto`, `EvolucionTemporal` (agrupable), `TopProductos`, `TopCategorias`, `ConsumoArticulo` (filtrable por artículo). Evidencia: `ReportUseCases.GetReportAsync` (switch), enum `ReportType`.
- RF11.2 (CONFIRMED) — Rango por defecto si no se especifica: desde el día 1 del mes actual hasta hoy. Evidencia: `GetReportAsync`.
- RF11.3 (CONFIRMED) — Exportación CSV: BOM UTF-8 al inicio (compatibilidad Excel), campos con coma/comilla/salto de línea se escapan entre comillas dobles duplicando comillas internas (RFC4180-like manual, no librería). Evidencia: `ExportCsvAsync`, `EscapeCsvField`.
- RF11.4 (CONFIRMED) — Reporte sin datos → CSV vacío (solo BOM) en vez de error o cabeceras vacías. Evidencia: `ExportCsvAsync`, rama `TableData.Count == 0`.

**Dependencias:** F2/F3 (fuente de datos vía `IReportRepository`).

**Evidencia:** `ReportUseCases.cs`, `ReportsController.cs`; test `ReportsControllerTests.cs`; UX Specs §3.7.

**Nivel de confianza global:** alto.

---

### F12 — Gestión de miembros familiares

**Objetivo:** administrar quién forma parte de la unidad familiar, su tipo (adulto/niño), su acceso al backoffice (usuario/contraseña) y su identidad de Telegram.

**Requisitos funcionales:**
- RF12.1 (CONFIRMED) — Un `Member` puede existir sin credenciales de acceso (solo participa en repartos/Telegram); solo obtiene `Role="User"` y `PasswordHash` si se informan `Username` **y** `Password` al crearlo — si no, quedan vacíos. Evidencia: `MemberUseCases.CreateAsync`.
- RF12.2 (CONFIRMED) — Cambiar la contraseña (`SetPasswordAsync`) exige que el miembro ya tenga `Username`; si no, `InvalidOperationException` — no se puede poner contraseña a un miembro sin usuario. Evidencia: `MemberUseCases.SetPasswordAsync`.
- RF12.3 (CONFIRMED) — Búsqueda por `TelegramId` (`GET /api/members?telegramId=...`) es el mecanismo de control de acceso al bot — ver F14. Evidencia: `MembersController.GetAll`, `IMemberRepository.GetByTelegramIdAsync`.
- RF12.4 **[AUDITADO — corregido: INFERRED → CONTRADICTED]** — `Type` (`MemberType.Adult`/`Child`) y `Permissions` (texto libre: `"all"`/`"view"` en el seed) **no tienen ningún efecto funcional** en el código actual: se buscó `Permissions` en todo `src/` y solo aparece en la entidad, el repositorio, el DTO, el use case CRUD y la migración — nunca en una comprobación condicional; `MemberType` solo se asigna (en `SeedDataService`), nunca se lee en una rama de código para restringir nada. El PRD (Persona C, "miembro menor") sugiere que debería existir un modelo de permisos por tipo de miembro, pero el repositorio contradice esa expectativa: son campos almacenados y expuestos por la API sin ningún consumidor que los interprete. Evidencia: `grep -r "Permissions"` limitado a `MemberRepository.cs`, `Member.cs`, `MemberUseCases.cs`, `SeedDataService.cs`, `MemberDtos.cs`, `V1__Initial_schema.sql`; `grep -r "MemberType\."` limitado a las 4 asignaciones de `SeedDataService.cs`.

**Dependencias:** F3 (splits referencian miembros), F14 (identidad Telegram), F6 (login).

**Evidencia:** `MemberUseCases.cs`, `MembersController.cs`, `Member.cs`; migración `V2__Unify_members_users.sql`; tests `MemberRepositoryTests.cs`, `MembersControllerTests.cs`; D030; PRD §3.2 (Persona C), §5.8.

**Nivel de confianza global:** alto para el CRUD; alto (tras auditoría) en que `Permissions`/`Type` son puramente descriptivos hoy, sin enforcement — ver Fase 5.

---

### F13 — Ajustes generales y catálogo de proveedores de IA

**Objetivo:** exponer y editar configuración operativa (clave/valor genérica en BD) y permitir elegir/probar el proveedor de IA activo (visión y texto) desde el backoffice sin tocar ficheros ni redeploy.

**Requisitos funcionales:**
- RF13.1 (CONFIRMED) — `GET/PUT /api/settings` es genérico clave/valor sobre `AppSettings`, con caché en memoria y evento `OnSettingsChanged` para hot-reload de los servicios afectados (Telegram, proveedor de IA activo). Evidencia: `SettingsController.cs`, `ISettingsProvider`; D022, D023, D025.
- RF13.2 (CONFIRMED) — `GET /api/providers/vision` y `/text` leen el catálogo **estático** de `appsettings.json` (`VisionProviders[]`/`TextProviders[]`), no de BD — la BD solo guarda cuál está activo y su API key. Evidencia: `ProvidersController.ReadCatalog`.
- RF13.3 (CONFIRMED) — Cada entrada de catálogo tiene un `Kind`: `"Http"` (por defecto, protocolo OpenAI-compatible) o `"Cli"` (invoca un ejecutable local). El test de conexión (`POST /api/providers/test-connection`) se comporta distinto según el tipo: para `Cli` ejecuta `{command} --version` con timeout de 10s y verifica que el proceso exista/arranque (no valida autenticación real); para `Http` hace un `POST {baseUrl}/chat/completions` mínimo (`max_tokens:1`) con la API key dada. Evidencia: `ProvidersController.TestConnection`, `TestCliConnectionAsync`; D040 + nota sobre adaptadores CLI.
- RF13.4 (CONFIRMED) — Test de conexión nunca lanza al llamador — todos los fallos (timeout, red, proceso no encontrado, HTTP no-2xx) se devuelven como `200 OK` con `Success=false` y un `Error` descriptivo, para que el frontend siempre pueda mostrar el resultado sin manejar excepciones HTTP. Evidencia: bloques catch en `TestConnection`/`TestCliConnectionAsync`.
- RF13.5 (CONFIRMED) — Un proveedor "custom" (no presente en el catálogo estático) exige que el propio request aporte `BaseUrl` y `Model`; si no, 400. Evidencia: `TestConnection`.

**Reglas de negocio:** el catálogo de proveedores de IA nunca se edita desde la API — solo se lee; añadir un proveedor nuevo (F15) es una edición de `appsettings.json`, no una operación de negocio en runtime (Principio III de la constitución).

**Dependencias:** F15 (los proveedores probados/activados), F8 (settings de backup comparten el mismo mecanismo `AppSettings`).

**Evidencia:** `SettingsController.cs`, `ProvidersController.cs` (parte de catálogo/test-connection), `Docs/MODELOS_IA.md`; tests `SettingsControllerTests.cs`, `SettingsProviderTests.cs`; D022, D025, D040; UX Specs §3.11.

**Nivel de confianza global:** alto.

---

### F14 — Bot de Telegram

**Objetivo:** ser el canal principal de captura de tickets y de validación rápida "sobre la marcha", con control de acceso por lista blanca de `TelegramId`.

**Requisitos funcionales:**
- RF14.1 (CONFIRMED) — Control de acceso: solo usuarios cuyo `TelegramId` esté registrado como `Member` pueden usar el bot; cualquier otro recibe un mensaje de rechazo explícito y queda logueado como intento no autorizado — nunca se crea ticket ni se procesa nada para un usuario desconocido. Evidencia: `TelegramMessageHandler.HandleUpdateAsync`, `HandleDocumentAsync`.
- RF14.2 (CONFIRMED) — Mensaje sin foto ni documento → respuesta de ayuda ("Envía una foto de tu ticket"), no error. Evidencia: mismo método.
- RF14.3 (CONFIRMED) — Se descarga siempre la foto de **mayor resolución** disponible (`Photo[^1]`, Telegram envía varios tamaños). Evidencia: `HandleUpdateAsync`.
- RF14.4 (CONFIRMED) — El procesado de visión (F1) se dispara en fire-and-forget (`Task.Run`) tras confirmar recepción — el bot nunca bloquea el bucle de actualizaciones de Telegram esperando a la IA. Evidencia: comentario + código en `HandleUpdateAsync`.
- RF14.5 (CONFIRMED) — Callbacks soportados: `validate:{id}` (→ `ValidationStatus.Valid`), `reject:{id}` (→ `Invalid`), `review:{id}` (→ `NeedsReview`), `createprovider:{id}` (alta de proveedor, F5). Callback malformado o acción desconocida → respuesta de error específica, nunca excepción sin capturar. Evidencia: `HandleCallbackQueryAsync`.
- RF14.6 (CONFIRMED) — El resumen enviado tras procesar usa una tabla ASCII de ancho fijo dentro de un bloque de código Markdown (única forma fiable de alinear columnas en Telegram); líneas que requieren revisión llevan un asterisco `*` como marca (no emoji, para no romper el cálculo de ancho fijo). Evidencia: `BuildLinesTable`, comentario XML.
- RF14.7 (CONFIRMED) — Todo texto derivado de OCR/IA (nombre de comercio, cajero, número de ticket) se escapa contra caracteres especiales de Markdown legacy de Telegram (`_ * `` [`) antes de insertarse en el mensaje, para que contenido impredecible nunca rompa el formato. Evidencia: `EscapeMarkdown`.
- RF14.8 (CONFIRMED) — Formato de visualización monetaria/fecha en es-ES explícito (no `InvariantCulture`, que renderiza el símbolo genérico "¤" en vez de "€"). Evidencia: comentario + `DisplayCulture`.
- RF14.9 (CONFIRMED) — Establecimiento no reconocido en el ticket (F5, RF1.7): el resumen antepone un aviso "❓ Establecimiento no reconocido" y añade un botón adicional "🏪 Dar de alta establecimiento". Evidencia: `ProcessAndSendSummaryAsync`.
- RF14.10 (CONFIRMED) — Recepción de documentos: solo procesa ficheros `backup_*.zip` (F8); cualquier otro documento se rechaza pidiendo una foto en su lugar. Evidencia: `HandleDocumentAsync`.

**Reglas de negocio:** el bot nunca ejecuta una restauración de backup por sí mismo — solo almacena el fichero recibido (RF8.7).

**Casos límite:** callback para un ticket ya borrado → `KeyNotFoundException` capturada, responde "❌ Ticket no encontrado" en vez de fallar silenciosamente.

**Dependencias:** F1, F5, F8, F12 (control de acceso).

**Evidencia:** `TelegramMessageHandler.cs`, `TelegramBotManager.cs`, `TelegramBackgroundService.cs`; tests `TelegramMessageHandlerTests.cs`, `TelegramBackgroundServiceTests.cs`, `TelegramBotManagerTests.cs`; D003, D023, D025; UX Specs §5.

**Nivel de confianza global:** alto.

---

### F15 — Servicios de IA (visión e interpretación de texto)

**Objetivo:** desacoplar completamente el sistema del proveedor concreto de IA usado para OCR de tickets y para reconocimiento de formato de extractos bancarios.

**Requisitos funcionales:**
- RF15.1 (CONFIRMED) — Dos puertos independientes: `IVisionService` (tickets) e `IStatementFormatService` (extractos bancarios) — no comparten implementación aunque ambos son "IA". Evidencia: `Ports/IVisionService.cs`, `Ports/IStatementFormatService.cs`.
- RF15.2 (CONFIRMED) — Un único adaptador HTTP por servicio (`OpenAiCompatibleVisionAdapter`, `OpenAiCompatibleStatementFormatAdapter`) sirve a todo proveedor que hable el protocolo `POST /chat/completions` estilo OpenAI — provider/modelo/URL son datos de catálogo, no subtipos de clase. Evidencia: D040.
- RF15.3 (CONFIRMED) — Adaptadores adicionales de tipo CLI (`ClaudeCodeCliVisionAdapter`, `ClaudeCodeCliStatementFormatAdapter`) invocan un ejecutable local como subproceso — mecanismo de transporte distinto, tratado como extensión del catálogo (campo `Kind`), no como excepción a D040. Evidencia: ficheros correspondientes, nota en D040.
- RF15.4 (CONFIRMED) — Ambos servicios tienen decoradores de reintento (`RetryingCliVisionServiceDecorator`, `RetryingCliStatementFormatServiceDecorator`) — específicamente para los adaptadores CLI, sugiriendo que son menos fiables/más lentos que los HTTP. Evidencia: nombres de fichero + tests dedicados.
- RF15.5 (CONFIRMED) — Sin API key configurada, el sistema arranca con un servicio "deshabilitado" (`DisabledVisionService`, `DisabledStatementFormatService`, patrón Null Object) que lanza un error claro solo si se intenta usar, nunca al arrancar — preserva el invariante de que todo servicio de DI es siempre resoluble. Evidencia: D017; ficheros `Disabled*Service.cs`.
- RF15.6 (CONFIRMED) — Hot-swap del adaptador activo sin reiniciar el proceso: `VisionServiceProxy`/`StatementFormatServiceProxy` mantienen una referencia intercambiable (`Volatile.Read`/`Interlocked.Exchange`), suscrita a `ISettingsProvider.OnSettingsChanged`. Evidencia: D025; `VisionServiceProxy.cs`, `StatementFormatServiceProxy.cs`.

**Dependencias:** F1, F7, F13.

**Evidencia:** `src/GastosFamiliares.Infrastructure/Services/*Vision*`, `*StatementFormat*`; tests correspondientes (8 ficheros de test); `Docs/MODELOS_IA.md`; D005, D017, D025, D036, D037, D040.

**Nivel de confianza global:** alto.

---

### F16 — Arranque y datos semilla

**Objetivo:** dejar el sistema usable desde el primer arranque sin pasos manuales previos (usuario admin, categorías base, catálogo de artículos base).

**Requisitos funcionales:**
- RF16.1 (CONFIRMED) — Usuario `admin` se crea siempre si no existe, con contraseña desde `Admin:InitialPassword` (config) o `"admin123"` como fallback si no está configurada. Evidencia: `SeedDataService.SeedAdminMemberAsync`; D013.
- RF16.2 (CONFIRMED) — El resto de la semilla (miembros de ejemplo, categorías, proveedores, locales, artículos genéricos, equivalencias) solo se inserta si la tabla correspondiente está vacía — no se re-siembra sobre datos ya existentes. Evidencia: comprobaciones `if (existing.Any()) return;` en cada método `Seed*Async`.
- RF16.3 (CONFIRMED) — Excepción: el catálogo de artículos genéricos tiene un modo de "enriquecimiento idempotente" — si ya existen artículos (por nombre) pero les faltan `Code`/`VatRate`/`Keywords`, se completan esos campos sin tocar el resto. Esto permite que instalaciones ya migradas desde una versión anterior (sin campos fiscales) reciban los datos nuevos sin duplicar artículos. Evidencia: `SeedGenericArticlesAsync`, rama `else`.

**Dependencias:** F4, F5, F12.

**Evidencia:** `SeedDataService.cs`; tests `SeedDataServiceTests.cs`, `SeedDataTests.cs` (WebApi.Tests); D013, D032.

**Nivel de confianza global:** alto.

---

### F17 — *(legacy)* Conciliación bancaria explícita — nunca implementada

**Objetivo original (documentado):** según D038, debía existir una tabla explícita `BankReconciliation` que enlazara `BankStatementRecord` con `Ticket` o `PeriodicExpense`, con confianza y tipo de match, para escenarios de conciliación más complejos que el 1:1 directo de F7.

**Estado real (CONFIRMED por inspección):** la tabla `BankReconciliations` existe en `V4__Bank_statement_tables.sql` pero está definida como **placeholder vacío** — solo columna `Id`, literalmente comentada en el propio SQL: *"BankReconciliations placeholder (empty for M014)"*. No existe entidad de dominio, ni puerto, ni repositorio, ni caso de uso, ni controller, ni test para este concepto en ningún proyecto de `src/` o `tests/`.

**Lo que sustituye esta necesidad hoy:** el modelo real de conciliación es el 1:1 implícito de F7 (`Ticket.BankStatementRecordId`) — suficiente para el caso de uso actual (confirmar un movimiento → crear un ticket), pero no soporta los escenarios de matching más ricos que D038 preveía (por ejemplo, vincular un movimiento a un `PeriodicExpense` ya existente en vez de crear un ticket nuevo, o matches con score de confianza).

**Evidencia:** `src/GastosFamiliares.Infrastructure/Persistence/Migrations/V4__Bank_statement_tables.sql:59-62`; ausencia confirmada vía búsqueda de `"Reconcil"` en todo `src/` (Domain/Application) fuera de esa migración.

**Nivel de confianza:** alto en que no está implementado; no se puede saber con certeza si sigue siendo un objetivo del roadmap o fue descartado silenciosamente — marcar como incertidumbre en Fase 5.

---

### F18 — *(legacy)* Incidencias reportadas de la v1

`Docs/incidencias_de_la_version1.md` es una lista de bugs/gaps reportados por el usuario sobre una versión anterior del producto. Se listan aquí como comportamiento legacy porque no se ha podido verificar en este pase si cada punto sigue vigente o ya fue corregido (varias correcciones de splits/estados constan en el historial de decisiones y en memoria del proyecto, pero no se ha re-verificado punto por punto contra el código actual):

1. Precios sin IVA indicado se asumían con IVA incluido, sin intentar inferir el tipo por artículo — **parcialmente vigente**: RF1.4/RF1.5 confirman que hoy sí hay lógica de inferencia de IVA por catálogo, así que este punto probablemente esté resuelto (INFERRED, no reverificado end-to-end).
2. El editor de tickets no mostraba datos del local/proveedor aunque Telegram sí — estado no verificado en este pase (requeriría inspección del frontend `TicketDetailPage.tsx` a fondo).
3. Alta de proveedor no reconocido desde Telegram — **CONFIRMED resuelto**: es exactamente F5/RF5.3 + F14/RF14.9 tal como están implementados hoy.
4. Repartos sin forma de añadir una persona — **[AUDITADO] CONFIRMED resuelto**: `frontend/src/components/SplitBlock.tsx` contiene una sección "Añadir miembro" (línea 209) operativa dentro del bloque de reparto.
5. Buscador de artículo genérico sin sugerencia de "crear nuevo con código resaltado" — estado no verificado (frontend).
6. Colores de estado no sincronizados con las acciones de Telegram — estado no verificado (frontend).
7. Botones avanzar/retroceder no funcionales, falta de botones confirmar/revisar equivalentes a Telegram — **[AUDITADO] CONFIRMED resuelto (navegación)**: `frontend/src/pages/TicketDetailPage.tsx` calcula `prevId`/`nextId` a partir de `ticketIds` (recibido por `state` de navegación, alimentado por `GET /api/tickets/ids`) y los botones usan `disabled={!prevId}`/`disabled={!nextId}` con `navigate()` — mecanismo completo y conectado, no solo el endpoint backend. Los botones confirmar/revisar equivalentes a Telegram no se han verificado en esta pasada (ver RF2.2 para el endpoint backend `PATCH /{id}/status`, que sí los soporta).
8. Fecha "invalid date" bajo la foto — estado no verificado (frontend).
9. Dashboards con datos pero información incorrecta — estado no verificado end-to-end (F10 backend parece correcto por lectura de código, no se ha comparado contra una BD real).
10. Menú lateral de catálogos no funcional — estado no verificado (frontend/routing).
11. Solo el informe "Aportación vs Gasto" mostraba datos, el resto no — contradicho por la implementación actual de F11 (los 5 tipos de informe están implementados con la misma estructura), pero no se ha verificado en ejecución real.

**Nivel de confianza:** bajo para el estado actual de cada punto — este documento es de código estático, no de pruebas manuales. Se recomienda una verificación funcional manual explícita antes de asumir que todos están cerrados.

---

## FASE 4 — Trazabilidad (resumen)

| Feature | Tests directos | Migraciones | Docs de diseño |
|---|---|---|---|
| F1 | `VisionProcessingUseCasesTests` | V3, V6, V7 | PRD §5.2, UX §2.1, D012/D031/D032 |
| F2 | `TicketReviewUseCasesTests`, `TicketUseCasesTests`, `TicketsControllerTests` | V1, V9 | PRD §5.3, UX §2.2–2.4/§3.3 |
| F3 | `SplitTests`, (implícito en `TicketReviewUseCasesTests`) | V1 | PRD §5.5, UX §2.5, D019/D020 |
| F4 | `GenericArticleTests`, `ArticleEquivalenceTests`, `CategoryTests` + repos | V3 | UX §3.4–3.5 |
| F5 | `ProviderTests`, `ProviderRepositoryTests`, `ProviderTypeRepositoryTests`, `ProvidersControllerTests` | V8, V9 | UX §3.6 |
| F6 | un `*ControllerTests` por controller (excepciones: Backups, Health) | — | Swagger, D004/D011/D018/D030 |
| F7 | `StatementImportUseCasesTests`, `BankStatementImportReviewUseCasesTests`, `StatementFormatUseCasesTests`, `BankStatementParserServiceTests` + repos | V4, V10, V11 | D034–D040 |
| F8 | `BackupServiceTests`, `BackupJobTests` | — | `Docs/ManualUsuario.html`, D033 |
| F9 | `PeriodicExpenseGeneratorTests` | V1 | PRD §5.6, UX §3.9 |
| F10 | `DashboardControllerTests`, `DashboardRepositoryTests` | — | UX §3.1 |
| F11 | `ReportsControllerTests` | — | UX §3.7 |
| F12 | `MemberRepositoryTests`, `MembersControllerTests` | V2 | PRD §3.2/§5.8, D030 |
| F13 | `SettingsControllerTests`, `SettingsProviderTests` | — | `Docs/MODELOS_IA.md`, UX §3.11, D022/D025/D040 |
| F14 | `TelegramMessageHandlerTests`, `TelegramBackgroundServiceTests`, `TelegramBotManagerTests` | — | UX §5, D003/D023/D025 |
| F15 | 8 ficheros de test de adaptadores/proxies | — | `Docs/MODELOS_IA.md`, D005/D017/D025/D036/D037/D040 |
| F16 | `SeedDataServiceTests`, `SeedDataTests` | — | D013/D032 |
| F17 | ninguno | V4 (placeholder) | D038 |
| F18 | ninguno | — | `Docs/incidencias_de_la_version1.md` |

---

## FASE 5 — Gap analysis

**Comportamiento implementado pero no cubierto por tests directos:**
- `BackupsController` no tiene fichero de test propio en `tests/GastosFamiliares.WebApi.Tests/Controllers/` (todos los demás controllers sí) — su lógica se ejerce solo indirectamente vía `BackupServiceTests`/`BackupJobTests` a nivel de servicio, no a nivel de endpoint HTTP (validación del `TelegramChannelId`, mapeo de `Problem()`, etc.).
- `HealthController` no tiene test dedicado (superficie mínima, impacto bajo).
- El filtrado combinado fecha+miembro de `TicketUseCases.GetFilteredAsync` (RF2.6 — el `MemberId` se ignora si también hay rango de fechas) no tiene un test que documente explícitamente esta prioridad; es fácil de romper sin darse cuenta al tocar el método.
- **[AUDITADO — resuelto, no es un gap]** La resolución de `Permissions`/`Type` por miembro (RF12.4) no tiene test ni código de enforcement porque **no hay comportamiento que probar** — confirmado por auditoría que son campos sin efecto funcional en `src/` (ver RF12.4 corregido). Deja de ser "ausencia de test" para pasar a ser un hallazgo de documentación de producto (PRD promete algo que el código no entrega).

**Tests que reflejan comportamiento difícil de localizar en el código de producción:**
- `PeriodicExpenseGeneratorTests` vive en `tests/GastosFamiliares.Application.Tests/UseCases/`, pero la clase que prueba (`PeriodicExpenseGeneratorService`) está en `Infrastructure`, no en `Application` — la ubicación del test no sigue la convención "mismo namespace/carpeta que su contraparte en `src/`" documentada en `mem:conventions`. **[AUDITADO — resuelto]**: se ha leído el fichero completo; sí es un test real y exhaustivo (8 casos) de `GastosFamiliares.Infrastructure.Services.PeriodicExpenseGeneratorService` instanciado directamente — no solo de `AdvanceNextDate`. Solo queda como gap la desviación de convención de ubicación del fichero (namespace `GastosFamiliares.Application.Tests.UseCases` para una clase de `Infrastructure`), no la cobertura en sí.

**Documentación contradictoria:**
- D038 describe `BankReconciliation` como una tabla real con lógica de matching y confianza; el código (F17) muestra que nunca pasó de ser un placeholder de una columna. La decisión documentada no refleja el estado actual del sistema.
- `Docs/incidencias_de_la_version1.md` (F18) describe una serie de bugs de frontend cuyo estado actual no se ha podido re-verificar contra el código — algunos parecen resueltos por evidencia indirecta (existencia de las features que deberían solucionarlos), otros no se han podido confirmar ni refutar sin inspeccionar el frontend en profundidad o ejecutar la app.

**Funcionalidades parcialmente implementadas:**
- F17 (conciliación bancaria explícita): 0% implementado más allá del placeholder SQL.
- Versionado de API (D011): explícitamente pospuesto, sin implementar — no es un gap accidental, es una decisión consciente, pero queda listado por si una integración externa futura lo asume.
- `TicketFilterRequest` (RF2.6/RF2.7): el backend soporta un subconjunto muy pequeño de filtros (fecha O miembro); toda la UX de filtrado rica que ofrece el frontend (proveedor, categoría, estado, búsqueda) depende de traer la lista completa (o filtrada por fecha) y filtrar en cliente — funciona a la escala familiar actual pero no escala a un volumen de tickets grande.

**Código aparentemente muerto o con acoplamiento sospechoso:**
- `PeriodicExpenseGeneratorService.GenerateDueExpensesAsync` fija `RegisteredByMemberId = 1` de forma hardcoded — asume que el miembro con Id=1 (el admin sembrado por F16) siempre existe y es un valor razonable de "registrado por". Si el admin se borra o se reindexa la BD, este código fallaría silenciosamente (el registro fallaría con FK constraint, capturado por el try/catch de RF9.5, así que no tumba el proceso, pero tampoco genera el gasto esperado).
- `TicketsController.UpdateStatus` contiene una rama muerta: si el string coincide con un valor de `ProcessingStatus` válido, construye un `UpdateTicketRequest` vacío que nunca usa y devuelve directamente un `BadRequest` explicando que las transiciones de `ProcessingStatus` no están soportadas por este endpoint — el objeto `updateRequest` se construye sin ningún propósito.

**Hallazgo confirmado por auditoría (ya no es incertidumbre — era la de mayor impacto potencial):**
- **Modelo de autorización global de la API — CONFIRMADO: la mayoría de la API no exige JWT.** `Program.cs` monta `AddAuthentication`/`AddAuthorization`/JWT Bearer completos, pero nunca aplica una política por defecto ni `.RequireAuthorization()` global; solo `BackupsController` lleva `[Authorize]` explícito. Los 16 controllers restantes (incluyendo `MembersController` con cambio de contraseña, `SettingsController` con las API keys de IA, `TicketsController`, etc.) responden sin necesidad de token. Ver RF6.6 corregido. Esto es una discrepancia potencialmente seria entre la intención (infraestructura JWT completa, login obligatorio en el frontend) y el comportamiento real del backend expuesto en red — merece decisión explícita del usuario, no se ha tocado código.

**Features cuyo comportamiento no puede reconstruirse con suficiente certeza (persisten tras la auditoría):**
- Estado real (resuelto/no resuelto) de los puntos 1, 2, 5, 6, 8, 9, 10 de `incidencias_de_la_version1.md` — los puntos 3, 4 y 7(parcial) sí se confirmaron resueltos en esta auditoría, ver F18.
- Si F17 (conciliación bancaria explícita) sigue siendo un objetivo del roadmap o fue descartado silenciosamente tras D038 — ningún artefacto del repositorio permite saberlo, es una pregunta solo respondible por el usuario/equipo.

---

## FASE 6 — Resultado

### 1. Índice funcional del sistema
F1 Captura de tickets (IA visión) · F2 Revisión/ciclo de vida de tickets · F3 Repartos · F4 Catálogo de productos · F5 Proveedores/locales · F6 API REST + Auth · F7 Extractos bancarios · F8 Backups · F9 Gastos periódicos · F10 Dashboard · F11 Informes/CSV · F12 Miembros · F13 Ajustes + catálogo IA · F14 Bot Telegram · F15 Servicios de IA · F16 Semilla inicial · F17 *(legacy, no implementado)* Conciliación bancaria explícita · F18 *(legacy)* Incidencias v1.

### 2. Relación de especificaciones reconstruidas
18 especificaciones (F1–F18), ver Fase 3 completa arriba. 16 activas + 2 legacy (una nunca implementada, una de estado incierto).

### 3. Dependencias entre features

```
F16 (semilla) ──> F4, F5, F12
F15 (IA) ──> F1, F7, F13
F14 (Telegram) ──> F1, F5, F8, F12
F1 ──> F2 ──> F3
F3 ──> F7, F9, F10
F2 ──> F10, F11
F12 ──> F3, F6, F7, F9, F14
F13 ──> F8, F15
F6 ── (contrato transversal, todas las features lo usan)
F17 (no implementado) ── dependía conceptualmente de F7
```

### 4. Lista de incertidumbres
*(Auditada — 3 de las 6 incertidumbres originales quedaron resueltas y se han retirado de esta lista; ver `Docs/AuditoriaEspecificacionesFuncionales.md` para el detalle de cómo se resolvieron.)*
1. Estado actual (resuelto/no) de los puntos 1, 2, 5, 6, 8, 9, 10 de `incidencias_de_la_version1.md` (los puntos 3, 4 y 7-parcial ya se confirmaron resueltos).
2. Si F17 (conciliación bancaria explícita) sigue siendo un objetivo del roadmap o fue descartado silenciosamente tras D038.
3. Comportamiento exacto del frontend en varios puntos de `incidencias_de_la_version1.md` no cubiertos por el punto 1 de esta lista — este documento no ha inspeccionado el frontend a nivel de detalle de interacción más allá de los greps puntuales hechos en la auditoría.

*(Resueltas por la auditoría, ya no listadas como incertidumbre: política de autorización de la API → CONFIRMADA como mayoritariamente abierta, ver Fase 5; si `PeriodicExpenseGeneratorTests` ejerce el `BackgroundService` real → CONFIRMADO que sí; semántica de `Permissions`/`Type` → CONFIRMADO que no tienen enforcement.)*

### 5. Lista de gaps de documentación o tests
1. `BackupsController` y `HealthController` sin test de controller dedicado.
2. Sin test que documente explícitamente la prioridad fecha>miembro en `GetFilteredAsync`.
3. D038 (`BankReconciliation`) desactualizada respecto al código — documenta una feature nunca construida como si fuera una decisión de diseño ya aplicada.
4. Ubicación de `PeriodicExpenseGeneratorTests` no sigue la convención documentada del proyecto (mismo namespace que la clase probada) — la cobertura en sí es completa, es solo un gap de organización.
5. **[AUDITADO — nuevo]** `Program.cs` no tiene ningún test de integración que verifique el modelo de autorización real (qué endpoints exigen JWT y cuáles no) — dado que el comportamiento real difiere de lo que la presencia de infraestructura JWT sugeriría, esta ausencia de test es la que más ha ocultado el hallazgo de RF6.6.
6. **[AUDITADO — nuevo]** `Docs/PRD_GestionGastosFamiliares_v1.0.md` (Persona C, "miembro menor") describe una expectativa de permisos diferenciados por tipo de miembro que el código no implementa — el PRD no se ha actualizado para reflejar que `Permissions`/`Type` quedaron como campos descriptivos.
5. Ningún test cubre `Member.Permissions`/`Type` como reglas de negocio (consistente con que probablemente no exista tal enforcement).
6. `incidencias_de_la_version1.md` es un registro histórico sin fecha de cierre por punto — no hay forma de saber, solo leyendo el repo, cuáles de sus 11 puntos siguen abiertos.

---

*Documento generado por reverse engineering estático del repositorio en el estado del commit `5449b9c` (rama `main`). Representa el estado AS-IS observado; no debe usarse como justificación para modificar comportamiento existente sin decisión explícita del usuario.*
