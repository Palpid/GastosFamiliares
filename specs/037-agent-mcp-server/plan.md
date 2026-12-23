# Implementation Plan: Servidor MCP integrado en la plataforma

**Branch**: `037-agent-mcp-server` | **Date**: 2026-08-28 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/037-agent-mcp-server/spec.md`

## Summary

Nuevo servicio Rust (`mcp-gateway`) desplegado junto al control plane, que reutiliza casi
verbatim `crates/mcp-auth` y el catálogo de herramientas de `D:\Desarrollo\GastosFamiliaresMcp`
(OAuth 2.1 contra el realm de Keycloak ya existente, DCR, PRM, `rmcp`), pero cambia por completo
el transporte de cada herramienta: en vez de `reqwest` plano contra el `.NET`, cada llamada de
herramienta se comporta como "un navegador más" frente al agente de la instancia — completa su
propio intercambio de claves X25519 por sesión (mismas primitivas ya usadas por el propio agente,
`x25519-dalek`/`chacha20poly1305`), reutilizando el `session-init`/`handleGatewayRequest` ya
existentes del control plane sin tocar ese contrato. La vinculación Keycloak↔Member (FR-005) se
resuelve con una página de vinculación propia (`/<InstanceId>/mcp/link`) que pide las credenciales
locales del Member ya existentes; el alta/bloqueo/cambio de contraseña en Keycloak (FR-005a/FR-009,
FR-005b) se centraliza en un puente de administración de Keycloak dentro del propio `mcp-gateway`,
llamado por el agente (nunca por el control plane ni el cliente) usando su identidad criptográfica
ya existente — sin distribuir credenciales de administración de Keycloak a cada agente.

## Technical Context

**Language/Version**: Rust — nuevo binario/crate (`mcp-gateway`), mismo ecosistema que `agent/` y
`GastosFamiliaresMcp` (de donde se porta casi todo el código de autenticación y catálogo).

**Primary Dependencies**: `rmcp` (protocolo MCP, servidor streamable HTTP — ya usado en
`GastosFamiliaresMcp`), `crates/mcp-auth` de ese mismo proyecto (Keycloak OAuth 2.1, DCR RFC 7591,
PRM RFC 9728 — se porta prácticamente sin cambios, solo el scope configurado pasa a
`mcp:gastos_familiares`), `x25519-dalek`/`chacha20poly1305`/`ed25519-dalek` (ya usadas por
`agent/` — el `mcp-gateway` las reutiliza para hablar el mismo protocolo cifrado que ya habla el
navegador), `reqwest` (llamadas a la API de administración de Keycloak).

**Storage**: ninguna propia del `mcp-gateway` (sin estado persistente más allá de sesiones ECDH en
memoria, igual que hoy el control plane) — el vínculo Keycloak↔Member se persiste en la base
SQLite de cada agente (migración aditiva nueva, ver data-model.md), no en el `mcp-gateway`.

**Testing**: `cargo test` para la lógica pura (parseo de tokens, mapeo herramienta→ruta,
traducción de errores); validación end-to-end manual vía `quickstart.md` (depende de un realm de
Keycloak real y un agente real conectado, igual que ya es manual el resto de specs que dependen de
servicios externos reales).

**Target Platform**: mismo VPS que el control plane (`worker/`) — contenedor adicional en el mismo
`docker-compose.yml`, sin exponer un puerto público propio (el control plane Node ya existente
hace de proxy inverso hacia él para las rutas `/<InstanceId>/mcp*`, mismo patrón que ya usa para
`/<InstanceId>/api/*` hacia el agente).

**Project Type**: extensión del despliegue ya existente (`worker/`) con un servicio Rust nuevo —
sin tocar el agente salvo por una migración aditiva + una nueva llamada saliente (FR-005b/FR-005a
disparadas desde `domain::members`) y sin tocar el frontend salvo una página nueva de vinculación
y el propio ajuste "MCP activado" en la pantalla de Miembros/Ajustes.

**Performance Goals**: sin objetivo distinto al resto del sistema — el volumen esperado (llamadas
de un asistente de IA por sesión, no tráfico masivo) es comparable al de un navegador humano.

**Constraints**: FR-005b exige que la llamada que cambia la contraseña en Keycloak se origine en
el agente, nunca en el control plane ni el cliente — el agente necesita alcance de red saliente
hacia el `mcp-gateway` (ya tiene precedente: llamadas salientes a proveedores de IA, Telegram).

**Scale/Scope**: una sesión MCP por cliente conectado, un `mcp-gateway` compartido por todas las
instancias (multi-tenant, igual que ya es multi-tenant el control plane) — sin límite de
instancias distinto al que ya soporta el control plane hoy.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **Principio V (excepción de specs/017, relay obligatorio)**: el `mcp-gateway` es infraestructura
  propia más (mismo VPS, mismo control operativo que el control plane ya excepcionado) — no
  introduce una dependencia de terceros nueva más allá del realm de Keycloak, que ya es
  infraestructura propia del usuario (`auth.example.com`) usada en producción hoy por
  `GastosFamiliaresMcp`. **PASS**.
- **Principio VII (cambio mínimo, extender contratos)**: el contrato `session-init`/gateway HTTP↔RPC
  ya existente (`specs/017`) no cambia en absoluto — el `mcp-gateway` es un cliente más de ese
  contrato, igual que ya lo es el frontend. El catálogo de herramientas y la capa de autenticación
  se portan de un proyecto ya funcionando (`GastosFamiliaresMcp`) en vez de diseñarse desde cero.
  La única migración de esquema es aditiva (Principio II, vía Evolve-equivalente del agente:
  `V11__...sql`). **PASS**.
- **Principios I–IV, VI** (arquitectura hexagonal .NET, Dapper, TDD xUnit, config en BD): no
  aplican — esta feature no toca `src/`/`tests/` .NET.
- Sin violaciones que requieran entrada en Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/037-agent-mcp-server/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   ├── mcp-gateway-session.md      # cómo el mcp-gateway "hace de navegador" (ECDH + gateway)
│   ├── keycloak-admin-bridge.md    # API interna que llama el agente (FR-005a/b, FR-009)
│   └── account-linking-page.md     # contrato de /<InstanceId>/mcp/link (FR-005)
└── tasks.md             # Phase 2 output (/speckit-tasks — no creado por este comando)
```

### Source Code (repository root)

```text
mcp-gateway/                        # NUEVO — workspace Rust, portado desde
│                                     # D:\Desarrollo\GastosFamiliaresMcp
├── crates/
│   ├── mcp-auth/                   # PORTADO casi verbatim (Keycloak OAuth/DCR/PRM/scope-check);
│   │                                 # scope por defecto pasa a "mcp:gastos_familiares"
│   ├── keycloak-admin/             # NUEVO — puente de administración (crea/bloquea/cambia
│   │                                 # contraseña de usuarios de Keycloak), expone la API interna
│   │                                 # que llama el agente (FR-005a/FR-005b/FR-009)
│   └── agent-channel/              # NUEVO — "ser un navegador más": X25519 por sesión +
│                                     # ChaCha20-Poly1305, hablando session-init/gateway del
│                                     # control plane ya existente (mismo contrato de specs/017)
└── bin/mcp-server/                 # PORTADO desde bin/mcp-server de GastosFamiliaresMcp —
                                      # catálogo de herramientas (rmcp) igual en forma, pero cada
                                      # una llama a agent-channel en vez de a gastos-client (HTTP
                                      # plano al .NET)

worker/                             # EXISTENTE — el control plane Node añade una regla de proxy
│                                     # más (`/<InstanceId>/mcp*` → mcp-gateway), sin tocar el
│                                     # resto de su enrutamiento.
└── docker-compose.yml              # EXTENDIDO — servicio `mcp-gateway` nuevo, junto a
                                      # `control-plane` ya existente.

agent/
└── src/
    ├── domain/
    │   └── members.rs              # EXTENDIDO — Member gana email/mcp_enabled/estado de vínculo;
    │                                 # activar/desactivar MCP dispara la llamada saliente a
    │                                 # keycloak-admin (FR-005a/FR-009); cambio de contraseña
    │                                 # dispara FR-005b.
    └── storage/
        └── migrations/V11__mcp_keycloak_link.sql   # NUEVO, aditiva

frontend/
└── src/pages/
    ├── SettingsPage.tsx (o MembersPage)   # EXTENDIDO — ajuste "MCP activado" por Member
    └── McpLinkPage.tsx                     # NUEVO — /<InstanceId>/mcp/link (FR-005)
```

**Structure Decision**: nuevo directorio de primer nivel `mcp-gateway/` (justificado: es un
servicio desplegable independiente, no una librería del agente ni del control plane — mismo
criterio que ya separa `agent/`, `worker/`, `frontend/` como unidades de despliegue propias). Todo
lo demás son extensiones de directorios ya existentes.

## Complexity Tracking

*Sin violaciones — tabla no aplica.*
