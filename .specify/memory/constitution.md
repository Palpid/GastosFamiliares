<!--
Sync Impact Report
- Version change: 1.0.0 → 2.0.0 (MAJOR — redefinición incompatible del Principio V: pasa de
  prohibir dependencias externas obligatorias a documentar una excepción aprobada para la nueva
  arquitectura de destino)
- Ratified: 2026-08-24 (sin cambio — sigue siendo la fecha de primera ratificación)
- Last Amended: 2026-08-25
- Modified principles: V. "Un solo proceso, self-contained, sin dependencias externas de runtime"
  → V. "...(MUST para el despliegue .NET vigente; excepción documentada para la arquitectura de
  destino de specs/017-remote-local-agent)"
- Added sections: "Transición arquitectónica en curso" (bajo Arquitectura); ampliación de
  "Legacy y deuda técnica" con el estado de la migración; ampliación de Gobernanza con el estatus
  de spec 017 como decisión arquitectónica registrada
- Removed sections: none
- Templates requiring follow-up: none — este fichero gobierna en runtime; los comandos
  dependientes (/speckit-plan, /speckit-tasks, /speckit-implement) lo leen tal cual.
- Deferred/TODO placeholders: los Principios I (arquitectura hexagonal en 4 proyectos .NET) y IV
  (TDD con xUnit/NSubstitute) siguen aplicando **solo al código .NET existente**, que sigue siendo
  el software en producción. Deliberadamente NO se reescriben para describir una arquitectura Rust
  que aún no existe como código — eso requerirá su propia enmienda cuando el port tenga
  implementación real que auditar, seguido el mismo principio de "el código es la fuente de
  verdad" con el que se redactó este documento originalmente.

2026-08-27 (PATCH 2.0.0 → 2.0.1): specs/034-agent-self-hosted-control-plane sustituyó el relay
Cloudflare Worker + Durable Object de la excepción del Principio V por un control plane autoalojado
en el VPS propio del usuario (Node/`ws` + Docker), tras un incidente real de cuota de Durable
Objects. La excepción del Principio V se actualiza para reflejarlo — el relay obligatorio sigue
existiendo (el agente Rust sigue sin ser autosuficiente en red), pero ya no es infraestructura de
terceros sino propia. No es una redefinición de regla (PATCH, no MINOR/MAJOR): la excepción ya
contemplaba "un relay de conectividad obligatorio" en abstracto; solo cambia qué tecnología
concreta lo implementa. El modo Cloudflare (wrangler.toml, deploy vía Worker) se retiró del todo
del código (specs/034 T021) — no queda como alternativa.
-->

# GastosFamiliares Constitution

## Identidad del proyecto

**GastosFamiliares** es una aplicación de gestión de gastos familiares para uso doméstico/local:
captura de tickets vía bot de Telegram, extracción por IA (visión OCR + interpretación de texto),
un backoffice web (React) para revisión/clasificación/análisis, importación y conciliación de
extractos bancarios, y backups programados (incluida subida a un canal de Telegram). Se distribuye
como aplicación .NET self-contained, instalada como servicio Windows vía instalador Inno Setup.

Es un **proyecto existente en desarrollo activo** (primer commit 2026-05-04), no un diseño desde
cero. Esta constitución documenta las reglas que ya gobiernan el proyecto — no introduce
arquitectura nueva por iniciativa propia. Ver `Docs/DecisionesArquitectura.md` (decisiones
D001–D041, histórico append-only) como registro detallado del razonamiento detrás de cada
principio de abajo.

**Transición arquitectónica aprobada (2026-08-25):** el proyecto tiene una migración de destino
aprobada y especificada — `specs/017-remote-local-agent/spec.md` (portal centralizado en Cloudflare
+ agente local en Rust, sustituyendo el despliegue self-hosted actual; ver FR-022). Mientras esa
migración no tenga implementación real, **el código .NET descrito en esta constitución sigue
siendo la única fuente de verdad ejecutable** y los Principios I–VI siguen rigiendo su desarrollo
sin excepción, salvo la ya documentada en el Principio V para la arquitectura de destino.

## Core Principles

### I. Arquitectura hexagonal estricta (MUST)
El backend sigue Clean Architecture con cuatro proyectos y dependencias que fluyen solo hacia
adentro: `Domain` → `Application` → `Infrastructure` → `WebApi`. `Domain` no referencia ningún
paquete externo ni a `Infrastructure`/`WebApi`; `Application` depende solo de `Domain`. Toda
integración externa (BD, servicios IA, Telegram, ficheros) se modela como un `Port` (interfaz) en
`Domain/Ports` y se implementa como adaptador en `Infrastructure`. Ningún caso de uso en
`Application` invoca directamente una librería de infraestructura.
**Razón**: D001; es la separación que hace testeable el dominio sin BD/red y la que ya siguen los
cuatro proyectos de `src/` y sus cuatro proyectos de test espejo en `tests/`.

### II. Acceso a datos explícito, sin ORM de entidades (MUST)
Persistencia con Dapper + SQL explícito en los adaptadores de repositorio de `Infrastructure`.
No se introduce un ORM de mapeo de entidades (EF Core u otro) como reemplazo de este patrón.
Las migraciones de esquema son gestionadas por Evolve con ficheros SQL versionados y son
**siempre aditivas** — nunca `DROP`/`DELETE` de datos ni de columnas existentes; no existe
mecanismo de rollback y no debe presuponerse.
**Razón**: D002, D021, D024 — SQLite local de uso familiar no justifica el overhead de un ORM;
el rollback añadiría complejidad sin beneficio real en este contexto.

### III. Proveedores de IA data-driven, nunca hardcodeados (MUST)
Los proveedores de IA (visión OCR e interpretación de texto) se definen como datos en el catálogo
de `appsettings.json` (`VisionProviders[]` / `TextProviders[]`) más overrides/API key en la tabla
`AppSettings` de BD. Todo proveedor compatible con el protocolo `POST /chat/completions` estilo
OpenAI se soporta a través de un único adaptador data-driven por servicio
(`OpenAiCompatibleVisionAdapter`, `OpenAiCompatibleStatementFormatAdapter`); provider/modelo/
baseUrl son datos, no identidad de clase. Añadir un proveedor nuevo de este tipo requiere solo una
entrada de catálogo, cero código nuevo. Un proveedor con un mecanismo de transporte distinto (p.ej.
invocar un CLI local) es una extensión explícita del catálogo (campo de tipo de transporte), nunca
una reinterpretación de este principio. Ver `Docs/MODELOS_IA.md` antes de tocar este subsistema.
**Razón**: D005, D040; evita duplicación funcional idéntica por proveedor y mantiene el catálogo
como única fuente de verdad.

### IV. TDD estricto y quality gate de warnings (MUST)
Todo cambio de backend en `Domain`/`Application` sigue TDD: test primero, ver fallar, implementar.
`Directory.Build.props` fija `Nullable=enable`, `ImplicitUsings=enable`, `TreatWarningsAsErrors=true`
y `AnalysisLevel=latest-recommended` para `src/` y `tests/` — cualquier warning del analyzer rompe
el build, con la única excepción documentada `NU1903` (D041, `WarningsNotAsErrors`, vulnerabilidad
transitiva sin fix disponible). Una nueva excepción de warning requiere la misma justificación
explícita y documentada que D041, nunca un `NoWarn` silencioso. Hay un proyecto de test por capa en
`tests/` (`GastosFamiliares.<Layer>.Tests`, xUnit + NSubstitute, mismo layout que su contraparte en
`src/`), incluyendo tests de integración E2E en `WebApi.Tests` vía `CustomWebApplicationFactory` +
`AuthHelper`.
**Razón**: D009 (requisito explícito del usuario), estructura ya presente en `tests/`.

### V. Un solo proceso, self-contained, sin dependencias externas de runtime (MUST para el despliegue .NET vigente)
El bot de Telegram corre como `IHostedService` dentro del mismo proceso ASP.NET Core que sirve la
API y el frontend compilado (`wwwroot`, `MapFallbackToFile` para SPA routing) — sin CORS, sin
proxy inverso en producción. El build de producción es self-contained `win-x64` e instala como
servicio Windows. No se introduce un segundo proceso, contenedor o servicio externo obligatorio
para funcionalidad núcleo sin justificación explícita.
**Razón**: D003, D006; uso doméstico/familiar de un solo host — un proceso simplifica despliegue,
configuración y debugging.

**Excepción documentada (2026-08-25, actualizada 2026-08-27) para la arquitectura de destino**:
`specs/017-remote-local-agent/spec.md` aprueba conscientemente una dependencia de infraestructura
externa obligatoria (un relay de conectividad saliente) como parte del modelo de distribución que
sustituye al despliegue self-hosted .NET actual (FR-022 de esa spec). Ese relay era originalmente
Cloudflare Worker + Durable Object; `specs/034-agent-self-hosted-control-plane` lo sustituyó por un
control plane autoalojado en el VPS propio del usuario (Node/`ws` + Docker) tras un incidente real
de cuota de Durable Objects — el modo Cloudflare se retiró del código por completo (no queda como
alternativa). Esta excepción tiene el mismo peso evidencial que una entrada D0xx de
`Docs/DecisionesArquitectura.md` y se limita estrictamente a esa arquitectura de destino: el agente
local sigue siendo, dentro de la máquina del cliente, un **único binario autónomo sin runtimes
externos** (FR-015 de esa spec) — el espíritu de "un solo proceso, sin dependencias que instalar"
se preserva a nivel de cliente; lo que cambia es que ese proceso ya no es autosuficiente en red,
sino que depende de un relay saliente obligatorio (ahora infraestructura propia, no de terceros).
Ningún otro principio queda excepcionado por esto — en particular, los datos de negocio siguen sin
residir en infraestructura externa a la del propio usuario (FR-003 de esa spec, coherente con el
espíritu original de este principio de minimizar dependencias operativas de terceros).

### VI. Configuración operativa en BD con hot-reload, secretos fuera de appsettings.json (MUST)
La configuración operativa sensible o cambiante en caliente (API keys de IA, BotToken de Telegram,
ajustes de backup) vive en la tabla `AppSettings` (Key/Value), leída vía `ISettingsProvider` con
caché en memoria y evento `OnSettingsChanged`; el seed inicial viene de `appsettings.json` solo en
primera instalación. Servicios afectados por un cambio de configuración (Telegram, proveedor de
IA activo) se re-configuran mediante el patrón Proxy/Manager (`TelegramBotManager`,
`VisionServiceProxy`) suscrito a `OnSettingsChanged` — nunca requieren reiniciar el proceso.
`README_Interno.md` u otro fichero con claves en claro no se commitea nunca.
**Razón**: D022, D023, D025; permite editar configuración sensible desde el backoffice sin
redeploy ni reinicio.

### VII. Cambio mínimo necesario; extender contratos, no romperlos (SHOULD)
Una feature nueva prefiere extender el sistema existente (nueva entidad, nuevo campo opcional,
nuevo valor de enum, nueva entrada de catálogo) antes que modificar un contrato público existente
(rutas HTTP, forma de DTOs/JSON, formato de eventos/mensajes de Telegram, esquema persistido). No
se reestructura, remigra de framework/ORM, ni se renombra masivamente como efecto colateral de
implementar una feature. Las migraciones de BD son aditivas (Principio II); si una feature legítima
exige romper un contrato existente, la decisión y su alcance deben quedar explícitos (equivalente a
una nueva entrada en `Docs/DecisionesArquitectura.md`), no aplicarse implícitamente.
**Razón**: proyecto en producción de uso familiar con un solo cliente activo (el propio backoffice);
D011 deja el versionado de API sin resolver formalmente, así que la disciplina de compatibilidad
recae en este principio hasta que exista una razón documentada para introducirlo.

## Arquitectura

- **Capas backend** (`src/`): `GastosFamiliares.Domain` (Entities, Enums, Exceptions, Ports,
  ValueObjects — sin dependencias externas) → `GastosFamiliares.Application` (UseCases, DTOs) →
  `GastosFamiliares.Infrastructure` (Persistence/Dapper, Security, Services: Telegram, Vision,
  proveedores IA) → `GastosFamiliares.WebApi` (Controllers, Middleware, `Program.cs`, `wwwroot`).
- **Frontend** (`frontend/`): React 19 + TypeScript + Vite, `src/pages`, `src/components`,
  `src/widgets` (dashboard), `src/reports`, `src/api` (cliente HTTP + tipos), `src/utils`. Se
  compila a estáticos dentro de `wwwroot/` del WebApi — no se sirve como servicio separado en
  producción.
- **Tests** (`tests/`): un proyecto por capa backend, mismo namespace/carpeta que su contraparte
  en `src/`.
- **Modelo de dominio bancario** (D034–D039): `Bank` (formato aprendido por IA) + `BankAccount`
  (many-to-many con `Member`) + `BankStatementImport` (lote) + `BankStatementRecord` (registro
  individual con estados + `ImportHash` para deduplicación) + `BankReconciliation` (matching
  explícito con `Ticket`/`PeriodicExpense`). Un movimiento bancario importado se modela como
  `Ticket` con `EntryMethod.BankStatement`, reutilizando toda la infraestructura de splits/informes
  existente en lugar de duplicarla.
- **Auth**: JWT + BCrypt sobre una entidad `Member` unificada (`Username`/`PasswordHash`/`Role`) —
  no hay tabla `Users` separada (D030).
- **Serialización**: `JsonStringEnumConverter` global en `AddControllers()` (D018) — el frontend
  consume enums como union types de strings; no se revierte a enteros.

### Transición arquitectónica en curso (spec 017)

`specs/017-remote-local-agent/spec.md` fija el destino aprobado: un agente local en Rust (binario
único, sin runtimes externos) conectado por WebSocket saliente a un relay — originalmente Cloudflare
Worker + Durable Object, sustituido por `specs/034-agent-self-hosted-control-plane` (control plane
Node/`ws` autoalojado en el VPS propio del usuario; ver excepción del Principio V) —, con cifrado de
extremo a extremo (FR-021/FR-021a) y autenticación de agente por reto-respuesta (FR-002a). Esa spec
**incorpora por referencia** las 16 capacidades de
negocio ya documentadas en `specs/001-016` (FR-023) como requisitos que el agente Rust deberá
cumplir, y corrige explícitamente el hueco de autorización detectado en la auditoría de
`specs/006-rest-api-and-auth` (FR-024) en vez de reproducirlo.

Mientras el port no tenga implementación real:
- El código .NET/React descrito en el resto de esta sección sigue siendo la arquitectura vigente y
  gobernada sin excepción por los Principios I–IV y VI.
- Toda nueva feature de negocio debe seguir evaluándose primero contra esos principios (arquitectura
  hexagonal, Dapper/SQLite, TDD, config en BD) — la existencia de spec 017 no autoriza a relajar
  disciplina en el código .NET actual, que sigue siendo el software en producción.
- Los Principios I y IV (estructura de 4 proyectos .NET, TDD con xUnit/NSubstitute) se redactarán
  de nuevo para el agente Rust en una enmienda futura, cuando exista código real que auditar — no
  se anticipan aquí para evitar inventar una estructura de proyecto Rust sin evidencia.

## Compatibilidad

Se asume por defecto que deben preservarse: rutas y métodos HTTP existentes de los controllers,
la forma de los DTOs en `Application/DTOs` (JSON consumido por `frontend/src/api/types.ts`), el
esquema persistido en SQLite, el formato de los mensajes/callbacks del bot de Telegram, y el
contrato del catálogo de proveedores IA en `appsettings.json`. No existe versionado formal de API
(D011, revisable si se añade acceso remoto) — hasta que exista, tratar toda ruta/DTO actual como
estable. Cambios de infraestructura de build/instalador (Inno Setup, `build.ps1`,
`install-service.ps1`) se consideran contrato operativo: alterarlos requiere que el pipeline
completo (Fase 4 incluida) siga generando un instalador funcional.

## Calidad y tests

- Backend: TDD estricto en `Domain`/`Application` (Principio IV); `dotnet test` debe pasar limpio
  antes de dar una tarea por terminada; `TreatWarningsAsErrors=true` hace fallar el build ante
  cualquier warning del analyzer salvo la excepción documentada `NU1903`.
- Frontend: TypeScript estricto vía `tsc -b` como parte de `npm run build` (falla el build si hay
  errores de tipos); ESLint flat config (`npm run lint`) debe pasar.
- Toda feature nueva SHOULD incorporar tests coherentes con la organización existente (mismo
  proyecto de test por capa, mismos frameworks: xUnit + NSubstitute backend). Los tests existentes
  no se modifican para forzar el paso de una implementación nueva; si un cambio legítimo exige
  alterar comportamiento cubierto por un test existente, esa decisión debe ser explícita, no
  incidental.
- Si el cambio afecta al pipeline de build/instalador, o el usuario menciona compilar/publicar
  "para producción" o "productivo": ejecutar `.\build.ps1` completo (incluye Fase 4, el
  instalador), no solo `dotnet publish`.

## Dependencias

- Stack fijado en `Directory.Build.props`: .NET 10 / `net10.0`, `Nullable`/`ImplicitUsings`
  habilitados, `TreatWarningsAsErrors`. Frontend: React 19, TypeScript ~6.0.2, Vite 8.
- Introducir una dependencia externa significativa nueva (librería, servicio, ORM, framework CSS)
  requiere justificación cuando la funcionalidad pueda implementarse razonablemente con el stack
  ya presente (Dapper, TanStack Table, Recharts, Radix UI, dnd-kit en frontend; xUnit/NSubstitute
  en tests). No se sustituye una dependencia arquitectónica (Dapper, Evolve, Quartz.NET, FileHelpers
  para parseo bancario) como efecto colateral de una feature.
- Excepciones de seguridad en dependencias (como `NU1903`) se documentan igual que D041: razón
  técnica, por qué no hay alternativa parcheada, y por qué se mantiene visible como warning en vez
  de silenciarse.

## Convenciones de implementación

- Nombres de test namespace/carpeta espejo de `src/` (evidencia: `tests/*.Tests` estructura 1:1).
- `using` globales `Xunit`/`NSubstitute` en proyectos de test — no repetir el `using` explícito.
- Nullability y warnings tratados como errores en todo `src/`/`tests/` (Principio IV); no se
  desactiva `Nullable` ni `TreatWarningsAsErrors` por proyecto sin justificación equivalente a D041.
- Configuración sensible/cambiante: BD (`AppSettings`) vía `ISettingsProvider`, no
  `appsettings.json`, salvo seed de primera instalación (Principio VI).
- Frontend: CSS custom del sistema de diseño existente (dark mode vía atributo `data-theme`
  persistido en `localStorage`) — no se introduce Tailwind ni otro framework CSS (D007, D016).

## Legacy y deuda técnica

- La antigua tabla `Users` fue eliminada y fusionada en `Member` (D030) — no reintroducir un
  concepto de usuario separado de `Member` sin una decisión explícita equivalente.
- `NU1903` (SQLitePCLRaw < 3.x) es deuda técnica de seguridad conocida y aceptada temporalmente
  (D041); una migración a SQLitePCLRaw v3.x es una tarea aparte, no un prerrequisito bloqueante de
  otras features, pero tampoco debe usarse como precedente para aceptar otras vulnerabilidades sin
  el mismo nivel de justificación documentada.
- El histórico de milestones M001–M016 en `Docs/DecisionesArquitectura.md` es un registro de solo
  lectura (herramienta "GSD" ya retirada); no se reactiva ese mecanismo ni se edita ese fichero
  como checklist activa — es referencia, no proceso vigente. Por el mismo motivo, la decisión de
  migrar a la arquitectura de `specs/017-remote-local-agent` se registra en esta constitución
  (Sync Impact Report + excepción del Principio V) y no como una entrada D042 en ese fichero.
- **Migración .NET → Rust/Cloudflare (en curso, no completada)**: `specs/017-remote-local-agent`
  es la especificación aprobada del destino, pero a fecha de esta enmienda **no existe código Rust
  del agente ni infraestructura Cloudflare desplegada** — es deuda de migración planificada, no
  implementada. El código .NET actual no debe degradarse ni congelarse mientras la migración esté
  en curso salvo decisión explícita en contrario; una regresión en el sistema .NET en producción no
  se justifica por "de todas formas se va a sustituir".

## Gobernanza

Esta constitución prevalece sobre decisiones locales de implementación y sobre preferencias
estilísticas individuales. Antes de implementar una feature, el plan (`/speckit-plan`) debe
comprobar su compatibilidad con esta constitución y con los patrones existentes del repositorio,
prefiriendo en este orden: (1) reutilizar componentes/patrones existentes, (2) extender contratos
antes que romperlos, (3) minimizar la superficie de cambio, (4) preservar compatibilidad, (5) añadir
tests siguiendo las convenciones ya establecidas en `tests/`.

Ninguna feature puede violar un principio `MUST` (I–VI) de forma silenciosa; si es estrictamente
necesario, la excepción debe documentarse explícitamente (equivalente a una nueva entrada en
`Docs/DecisionesArquitectura.md`) junto con su razonamiento, igual que se hizo con D041 y, ahora,
con la excepción del Principio V para `specs/017-remote-local-agent`. Modificar un principio `MUST`
existente requiere una modificación explícita de esta constitución (nueva entrada en el Sync Impact
Report, versión incrementada según SemVer: MAJOR para eliminación o redefinición incompatible de un
principio, MINOR para principios o secciones nuevas, PATCH para aclaraciones sin cambio de regla).
Las especificaciones y planes futuros generados por Spec Kit deben verificar su conformidad con
esta constitución antes de pasar a tareas de implementación.

`specs/017-remote-local-agent/spec.md` queda registrada como la decisión arquitectónica que
justifica la excepción del Principio V — cualquier `/speckit-plan` sobre esa feature debe citarla
en su Constitution Check en vez de tratarla como una violación no justificada. Cuando el agente
Rust tenga implementación real, esta constitución requerirá una nueva enmienda (probablemente MINOR
o MAJOR según cuánto redefina los Principios I y IV) para incorporar sus propias reglas de
arquitectura, testing y convenciones — no antes, para no gobernar código que aún no existe.

**Version**: 2.0.1 | **Ratified**: 2026-08-24 | **Last Amended**: 2026-08-27
