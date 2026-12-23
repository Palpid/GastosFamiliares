# 052 — Retiro del backend .NET legacy + landing como parte del control-plane

## Objetivo

Arquitectura objetivo confirmada por el dueño del producto: exclusivamente 2 binarios Rust
(`agent` dataplane, `mcp-gateway` control-plane — ya fusionado con el relay en specs/049). El
.NET (`src/GastosFamiliares.WebApi/Application/Domain/Infrastructure`) es el sistema legacy
original, previo a la reescritura en Rust, y debe desaparecer por completo — "no tiene que haber
nada de .net, todo es rust". La landing page pasa a ser servida siempre por `mcp-gateway` (sin
depender de ninguna env var de build): si no hay `instanceId` en la URL, se muestra el producto
con opción de descargar el dataplane y suscribirse.

## Evidencia (agente de mapeo, solo lectura, 2026-10-25)

### Paridad .NET → Rust
20 de 21 casos de uso de `src/GastosFamiliares.Application/UseCases/*.cs` tienen equivalente
funcional verificado en `agent/src/domain/*.rs` (tabla completa en el reporte del agente,
conservada en memoria de sesión). **Único gap real**: `StatementFormatUseCases.cs` (aprendizaje
de formato de extracto bancario vía IA — `POST /api/banks/{id}/learn-format`,
`BanksController.cs:64,84`, implementado con adaptadores LLM OpenAI-compatible + CLI Claude Code,
retry y hot-reload en `src/GastosFamiliares.Infrastructure/Services/*StatementFormat*.cs`, ~6
ficheros). `agent/src/domain/bank_import.rs` solo soporta un `parse_csv` fijo de 3 columnas
(fecha, descripción, importe), sin aprendizaje de formato ni persistencia de config por banco.

**Decisión del usuario (2026-10-25): portar esta función a Rust antes de borrar el .NET** (no
descartarla).

### Estado de despliegue
El .NET **no está en ningún pipeline de CI/CD activo** (`agent-build.yml`,
`control-plane-deploy.yml` solo tienen jobs Rust/cargo). Borrarlo no rompe ningún despliegue
real — solo queda limpiar referencias cruzadas.

### Referencias cruzadas a limpiar al borrar
- `frontend/vite.config.ts:7` (`outDir` → wwwroot del WebApi) y `:13` (proxy dev → `:5159`).
- `frontend/package.json:8-9` (script `build` self-hosted/.NET vs `build:control-plane`).
- `README.md` raíz (secciones de stack .NET 10/ASP.NET/Dapper).
- `.gitignore:48-52` (regla `!mcp-gateway/bin/` que choca con `bin/`/`obj/` de .NET).
- `Directory.Build.props` (config MSBuild raíz, a eliminar entera).
- Sin `.sln` en el repo.
- `Docs/DecisionesArquitectura.md` — historial D001-D041, documenta el .NET como arquitectura
  original; no bloqueante, queda como registro histórico, no se borra.

### Routing landing (`frontend/src/App.tsx`)
Gate actual, línea 43: `if (import.meta.env.VITE_DEPLOY_TARGET === 'worker' && !instanceId)`.
`getInstanceId()` (`frontend/src/api/client.ts:96-101`) ya es 100% runtime (regex sobre
`window.location.pathname`, sin depender de ninguna env var de build) — condición suficiente por
sí sola. `mcp-gateway/bin/mcp-server/src/static_route.rs` ya es agnóstico de instanceId: sirve el
mismo `index.html` (SPA fallback) para cualquier ruta no reconocida, incluida la raíz — la
decisión landing/login/app es 100% client-side. No existe hoy un endpoint público para consultar
"¿hay un agente conectado para este instanceId?", pero no hace falta para el caso pedido: sin
`instanceId`, no hay nada que comprobar — `!instanceId` solo ya es la condición correcta.

## Tareas

- [ ] **T01 (bajo riesgo, independiente)** — Quitar el gate `VITE_DEPLOY_TARGET === 'worker'` en
  `App.tsx:43`, dejar solo `if (!instanceId) return <LandingPage />;`. Verificar que un
  `instanceId` válido en la URL sigue yendo a `/login`/app protegida sin cambios.
- [x] **T02 (bloqueante para T03)** — Portado `StatementFormatUseCases`/`IStatementFormatService`
  a `agent/src/domain/bank_import.rs` (único fichero nuevo tocado en `domain/`, sin necesitar
  cambios en `ai_providers.rs` ni `storage/` — ver evidencia). Commit:
  `fix(agent): aprende formato de extracto bancario via IA y lo persiste por banco`.

  **Qué se implementó** (`agent/src/domain/bank_import.rs`):
  - `StatementFormatColumn`/`StatementFormatResult`: puerto 1:1 de las entidades .NET
    (`delimiter`, `skipLines`, `hasHeaders`, `encoding`, `decimalSeparator`, `hasQuotes`,
    `columns[]`, `accountNumberLine`, `accountNumberPosition`).
  - `resolve_statement_format_config` + `analyze_statement_format` (HTTP y CLI
    `claude-code-cli`): resuelve el proveedor activo contra `ai_providers::TEXT_PROVIDERS` y los
    ajustes `StatementFormat:Provider/ApiKey/Model/BaseUrl` (mismo naming que
    `StatementFormatServiceProxy` .NET), reutilizando `ai_providers::run_cli` ya existente — no se
    reinventó el cliente HTTP ni el subproceso CLI. Sin hot-reload: se resuelve de settings en
    cada llamada (no hay instancia de adaptador cacheada que recrear, a diferencia del proxy
    .NET) — confirmado innecesario, tal y como anticipaba la tarea.
  - `learn_format(conn: Connection, bank_id, content_base64)`: decodifica la muestra, la trunca a
    50 líneas (mismo límite que ambos adaptadores .NET), llama al proveedor, valida
    columnas/delimitador no vacíos, y persiste el JSON en **`banks.file_helpers_config`** — columna
    **ya existente desde la migración V9** (`agent/migrations/V9__bank_import.sql`), por lo que
    **no hizo falta ninguna migración nueva**. Toma `Connection` por valor (no `&Connection`),
    igual que `vision_processing::process_ticket`/`entitlement_account::get_account_availability`,
    para no arriesgar que el futuro deje de ser `Send` al mantener una `&Connection` viva a través
    del `.await` de la llamada a IA.
  - `parse_with_learned_format`: parsea un extracto con la config aprendida (delimitador
    configurable, columnas por índice, separador decimal es/en, comillas, paréntesis para
    negativos). `upload()` decide entre esta función y el `parse_csv` fijo original (que queda
    intacto como fallback/caso simple) según si `banks.file_helpers_config` del banco ya tiene
    config — así los extractos siguientes de ese banco NUNCA vuelven a llamar a la IA.
  - Endpoint RPC nuevo: `POST /api/banks/{id}/learn-format` en `agent/src/rpc/dispatch.rs`
    (`BankRoute::LearnFormat`, parseo de ruta antes de la rama genérica `{id}` como ya hacían
    GET/PUT/DELETE). `handle_bank_route` pasó a `async fn` (antes síncrona) y recibe `data_dir`
    para abrir una conexión propia (`crate::storage::open`), mismo patrón ya usado por
    `TicketRoute::ProcessImage`/`EntitlementHubRoute::GetAccount`.

  **Tests** (`agent/src/domain/bank_import.rs`, dentro de `mod tests`): parseo con separador
  personalizado y decimal español/inglés, columna `Amount` ausente → validación, banco inexistente
  → `NotFound`, sin proveedor configurado → `Validation`, contenido vacío → `Validation`, y el
  **contrato completo** exigido por la tarea: `aprende_el_formato_una_vez_y_reutiliza_la_config_
  sin_volver_a_llamar_a_la_ia` — sube un extracto con layout no estándar (`;`, decimales con
  coma), lo aprende contra un LLM mockeado con `wiremock` (`Mock::given(...).expect(1)`), y hace
  DOS subidas más del mismo banco verificando que ambas usan la config persistida — `expect(1)`
  habría fallado la verificación del `MockServer` si `upload()` hubiera vuelto a llamar al mock.

  **Verificación**: `cargo build --workspace` limpio. `cargo test --workspace`: 432 passed, 4
  failed — los 4 fallos son exactamente los preexistentes de `recurring_expenses` (reloj no
  inyectado, documentados como conocidos/no relacionados en la propia tarea), confirmados sin
  relación con este cambio (ninguno de los 27 tests nuevos de `bank_import` falla).

  **.NET de referencia**: no tocado (`git status` sobre `src/GastosFamiliares.Application/
  Domain/Infrastructure/WebApi` sin cambios) — sigue como referencia de lectura para T03.
- [x] **T03 (bloqueada por T02)** — Borrar `src/GastosFamiliares.WebApi`, `.Application`,
  `.Domain`, `.Infrastructure` y sus proyectos de test asociados; limpiar todas las referencias
  cruzadas listadas arriba (vite config, package.json, README, .gitignore, Directory.Build.props);
  actualizar el proxy de dev de `frontend/vite.config.ts` para apuntar a `mcp-gateway` en vez de
  `:5159`.

  **Qué se borró** (commit `f49630a`, 326 ficheros, 32959 líneas): los 4 proyectos .NET bajo
  `src/GastosFamiliares.{WebApi,Application,Domain,Infrastructure}` y sus 4 proyectos de test bajo
  `tests/GastosFamiliares.{Application,Domain,Infrastructure,WebApi}.Tests` — el agente de mapeo
  original no había detectado `Domain.Tests` (verificado con `fd`/`ls` antes de borrar, tal y como
  pedía la tarea); `Directory.Build.props`. Tras el borrado, `src/` y `tests/` quedan vacíos
  (`bin/`/`obj/` y una `.sqlite` local, gitignorados, se limpiaron del disco aparte).

  **Hallazgos no anticipados por la evidencia original** (verificados antes de actuar, no
  asumidos — borrados en el mismo commit por caer dentro de "no tiene que haber nada de .net"):
  - `GastosFamiliares.slnx` — la tarea decía "NO hay ningún `.sln` en el repo (ya confirmado)",
    pero sí había un `.slnx` (formato XML nuevo de soluciones .NET), no detectado porque la
    evidencia solo buscó la extensión `.sln`. Referenciaba únicamente los 8 proyectos ya borrados
    — confirmado leyendo el fichero completo antes de borrar.
  - Pipeline de build/instalación Windows del .NET, huérfano y ya no funcional tras el borrado de
    arriba (`Join-Path` a rutas que ya no existen): `build.ps1`, `build.ps1.orig`,
    `install-service.ps1`, `installer/{setup.iss,setup.iss.orig,configure-app.ps1,
    test-configure.ps1,test-upgrade.ps1}` (8 ficheros). Confirmado 100% .NET-only por contenido
    (publican `GastosFamiliares.WebApi.exe`, Inno Setup, `appsettings.json`) y ya superseded por
    `agent/install/{windows,linux,macos}/` (Rust, specs/017), existente desde antes de esta tarea.
  - **Hallazgo documentado, fuera de alcance, NO borrado**: `tools/QueryDb.csproj` +
    `tools/Program.cs` — utilidad .NET independiente (verificación de hash BCrypt), no referencia
    ni es referenciada por los proyectos borrados, no rota por este cambio. Distinto de los casos
    de arriba (que sí eran causalmente dependientes de lo borrado); queda para una tarea aparte si
    se decide completar el retiro del .NET.
  - También fuera de alcance (misma razón — no en la superficie de edición de esta tarea, no
    causalmente rotos): referencias a rutas/`dotnet test` en `Docs/MODELOS_IA.md`,
    `Docs/AuditoriaEspecificacionesFuncionales.md`, `Docs/EspecificacionesFuncionalesReconstruidas.md`,
    `Docs/uats/*.md` y en los `specs/*/{spec,tasks,quickstart}.md` históricos — estos últimos son
    registro histórico de rondas ya cerradas, misma categoría que `Docs/DecisionesArquitectura.md`
    (expresamente no tocado, como pedía la tarea).

  **Qué se limpió** (commit `f258eed`):
  - `frontend/vite.config.ts`: `build.outDir` fijo a `../mcp-gateway/public` (ya no hace falta
    `--outDir` por CLI). Proxy de dev: `/api` (modo local/self-hosted) y, nuevo, dos reglas regex
    acotadas a `/<InstanceId>/session-init` y `/<InstanceId>/api/*` (modo remoto —
    `secureChannel.ts` llama a esas rutas directamente, sin pasar por `/api`; no se detectó en la
    evidencia original porque nunca se había probado el modo remoto contra el proxy de dev). Las
    tres reglas apuntan a `mcp-gateway` en `:8090` (el puerto por defecto del propio binario sin
    fijar `MCP_GATEWAY_ADDR` — cero configuración extra en dev). La navegación de página a
    `/<InstanceId>/login`/`dashboard` queda deliberadamente fuera del proxy (la regex solo matchea
    los sufijos `/session-init` y `/api/`), para que la siga sirviendo Vite y no `mcp-gateway`.
    Comentarios en el propio fichero explican cómo levantar `mcp-gateway`+`agent` en local.
  - `frontend/package.json`: único script de build real (`build`, contenido de la antigua
    `build:control-plane`); `build:control-plane` queda como alias de compatibilidad
    (`npm run build`) porque `mcp-gateway/Dockerfile` y `.github/workflows/control-plane-deploy.yml`
    siguen invocándolo por nombre y ambos están fuera de la superficie de edición de esta tarea —
    no se tocaron, no se rompieron.
  - `.gitignore`: fuera las reglas `bin/`/`obj/`/`*.dll`/`*.pdb` de MSBuild y el parche
    `!mcp-gateway/bin/` que las compensaba (ya no hace falta — `mcp-gateway/` y `agent/` son Rust,
    usan `target/`). También fuera `publish/`/`publish-test/`/`installer-output/`, salida del
    pipeline de build/instalador .NET recién borrado.
  - `README.md`: stack, requisitos previos, arranque en desarrollo, build/instalación,
    configuración de Telegram/visión, estructura del proyecto, arquitectura y puertos reescritos
    para describir `agent` (dataplane Rust) + `mcp-gateway` (control-plane Rust) — sin inventar
    secciones nuevas, solo corrigiendo lo desactualizado.

  **Verificación — primera prueba end-to-end real de la sesión contra el stack Rust completo**
  (hasta ahora toda la verificación de frontend, incluido specs/051 T01/T02, se había hecho contra
  el .NET en `:5159`, único backend al que apuntaba el proxy de dev):
  1. Matado el proceso `dotnet run` que seguía vivo de una sesión anterior (`pgrep -af dotnet`).
  2. `mcp-gateway` levantado con `MCP_OAUTH_DATA_DIR=<dir-test> cargo run --bin mcp-server` — sin
     fijar `MCP_GATEWAY_ADDR`, escucha en `0.0.0.0:8090` por defecto. Confirmado con `curl` (200).
  3. `agent` levantado con `cargo run -- --control-plane ws://127.0.0.1:8090/agent-connect
     --data-dir <dir-test> --initial-admin-password admin123` — migra, siembra catálogos, se
     autentica contra el control plane (`Autenticado ante el control plane` en el log).
     `InstanceId` impreso: `CK8B-HJG2`.
  4. `npm run dev` (frontend) con el proxy ya repuntado — Vite arranca en `:5174` (`:5173` seguía
     ocupado por un proceso de una sesión anterior, matado aparte para no dejar un proxy viejo
     confundiendo verificaciones futuras).
  5. Con `mcp__brave-devtools__*`: navegado a `http://localhost:5174/CK8B-HJG2/login`, login con
     `admin`/`admin123` → `POST /CK8B-HJG2/session-init` [200] y `POST /CK8B-HJG2/api/auth/login`
     [200] (las dos reglas regex nuevas del proxy, confirmadas en uso real) → redirige a
     `/dashboard`, toast "Sesión iniciada", dashboard carga con `POST /CK8B-HJG2/api/dashboard/
     summary` [200] (datos reales vía el relay completo: browser → vite proxy → mcp-gateway → WS →
     agent → vuelta). Navegado también a Tickets: filtros con catálogos reales sembrados
     (proveedores Mercadona/Consum/Carrefour/Lidl/Dia/Aldi, categorías, miembro Administrador).
     Consola sin errores (solo un 404 cosmético de `favicon.ico`, no relacionado).
  6. **Ningún hallazgo de integración nuevo** — el relay completo funcionó a la primera, sin
     necesitar ningún fix de routing/proxy más allá de las reglas ya descritas arriba.
  7. `cargo build --workspace` limpio en `agent/` y en `mcp-gateway/` — confirmado que ninguna
     referencia cruzada de código Rust al .NET borrado quedó rota (no se esperaba ninguna, pero se
     verificó, no se asumió).
  8. `npm run build` (script consolidado) y `npm run build:control-plane` (alias) compilan ambos
     limpio y generan el mismo output en `mcp-gateway/public/` — el build de verificación generado
     durante esta prueba se revirtió (`git checkout -- mcp-gateway/public`) para no ensuciar el
     commit con una regeneración incidental de un artefacto ya trackeado.
  9. Todos los procesos de verificación (`mcp-gateway`, `agent`, `vite`) parados al terminar.

## Progreso

- 2026-10-25: Documento creado tras mapeo de paridad + routing. Usuario confirmó portar
  learn-format antes de borrar (no descartarlo). Arranca T01 (inline, mecánico) y T02 (delegado).
- 2026-10-25: T02 completada (delegada) — aprendizaje de formato de extracto vía IA portado a
  `agent/src/domain/bank_import.rs` + endpoint RPC `POST /api/banks/{id}/learn-format` en
  `agent/src/rpc/dispatch.rs`. Ver evidencia bajo la propia tarea. T03 queda desbloqueada.
- 2026-10-25: T03 completada — .NET legacy retirado por completo (326 ficheros, commit `f49630a`),
  incluidos dos hallazgos no anticipados por la evidencia original (`GastosFamiliares.slnx` y el
  pipeline de build/instalador Windows). Referencias cruzadas limpiadas (commit `f258eed`).
  Primera verificación end-to-end real de la sesión contra agent+mcp-gateway+frontend: login,
  dashboard y tickets funcionan de punta a punta sin ningún hallazgo de integración nuevo. Nota:
  durante el trabajo, otra sesión concurrente hizo un commit (`651aca8`→reset→`f4808eb`) sobre el
  mismo working tree mientras había cambios de esta tarea sin commitear; no hubo mezcla real (el
  commit final de esa sesión quedó acotado a `frontend/src/pages/LandingPage.tsx` vía commit con
  pathspec) pero sí requirió re-verificar el índice de git antes de commitear esta tarea — sin
  pérdida de trabajo.
