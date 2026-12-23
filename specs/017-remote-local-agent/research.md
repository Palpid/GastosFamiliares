# Phase 0 Research: Portal remoto con agente local

Resuelve los `NEEDS CLARIFICATION` del Technical Context de `plan.md`. Cada decisión referencia los
requisitos de `spec.md` que la motivan.

---

## R1 — Runtime asíncrono y cliente WebSocket del agente

**Decision**: `tokio` (runtime async) + `tokio-tungstenite` (cliente WebSocket sobre `tokio`) con
`rustls` como backend TLS (no OpenSSL).

**Rationale**: es la combinación más madura y usada del ecosistema Rust para clientes WebSocket
persistentes con reconexión (FR-010, FR-018); `rustls` es TLS puro en Rust — no depende de la
librería OpenSSL del sistema operativo, lo que preserva FR-015 (binario único sin dependencias de
runtime que instalar; con OpenSSL dinámico el binario dependería de que el SO tenga la versión
correcta instalada, rompiendo la promesa de "cero dependencias").

**Alternatives considered**: `async-std` + `async-tungstenite` (ecosistema más pequeño, menos
mantenimiento activo reciente); `hyper`+`tokio-tungstenite` a mano sin más abstracción (más control,
más código propio de bajo nivel sin beneficio claro para este alcance); OpenSSL como backend TLS
(descartado explícitamente por la razón de FR-015 arriba).

---

## R2 — Lenguaje y plataforma del control plane (Worker + Durable Object)

**Decision**: TypeScript sobre Cloudflare Workers, usando la **WebSocket Hibernation API** nativa de
Durable Objects para el registro de conexiones (FR-008, FR-009).

**Rationale**: FR-014 exige Rust solo para *el agente*; no menciona el control plane. Cloudflare
soporta Workers en Rust vía `workers-rs` (compilado a WASM), pero el soporte de Durable Objects +
WebSocket Hibernation API es first-class y mejor documentado en TypeScript — y la Hibernation API
es la única forma soportada de mantener cientos de conexiones WebSocket persistentes (FR-009,
SC-011) sin facturar el Durable Object como "activo" mientras no hay tráfico, lo cual importa para
un servicio Fase 1 sin modelo de cobros (ver "Out of Scope" de spec.md). Usar TypeScript aquí no
contradice ningún requisito — es una elección de implementación libre para una parte del sistema
que la spec no ata a Rust.

**Alternatives considered**: `workers-rs` (Rust vía WASM) — descartado para esta Fase 1 por soporte
menos maduro de Hibernation API en Durable Objects y por no aportar beneficio real (el control
plane no comparte código con el agente, son procesos y runtimes completamente distintos); un
servidor propio fuera de Cloudflare (contradice FR-006/FR-007 — el control plane debe ser
Cloudflare, sin base de datos central propia).

---

## R3 — Persistencia local del agente

**Decision**: `rusqlite` con el feature `bundled` (compila el código fuente de SQLite dentro del
binario — sin dependencia de una instalación de SQLite del sistema operativo), acceso mediante SQL
explícito (sin ORM de mapeo de entidades).

**Rationale**: continúa el motor ya usado por el sistema .NET actual (recomendación ya dada a este
mismo usuario en esta sesión: SQLite embebido estáticamente es la opción correcta multiplataforma),
preserva el espíritu del Principio II de la constitución (SQL explícito, sin ORM) aunque ese
principio no ata literalmente al código Rust todavía, y el feature `bundled` es imprescindible para
FR-015 (binario único, sin runtimes/librerías del sistema que instalar aparte).

**Alternatives considered**: `sqlx` (async, buen soporte SQLite, pero su modelo de verificación de
queries en tiempo de compilación añade complejidad de build no justificada para este alcance);
`sea-orm`/`diesel` (ORMs — descartados por la misma razón que Dapper se prefirió a EF Core en el
sistema .NET: SQL explícito es suficiente y más simple para este dominio).

---

## R4 — Migraciones de esquema del agente

**Decision**: ficheros SQL versionados embebidos en el binario (vía `include_str!` o
`rust-embed`), aplicados en orden al arrancar, con una tabla de changelog propia — mismo patrón
conceptual que Evolve en el sistema .NET (Principio II de la constitución), reimplementado sin esa
librería concreta (no existe un puerto directo de Evolve a Rust).

**Rationale**: preserva "mismo tratamiento de actualizaciones de schema" (requisito explícito del
usuario en el mensaje que originó esta feature) sin añadir una dependencia externa de gestión de
migraciones cuando el propio motor (aplicar N ficheros `.sql` en orden, registrar cuáles ya se
aplicaron) es trivial de reimplementar y mantiene el binario autónomo.

**Alternatives considered**: crate `refinery` (soporta SQLite, embebe migraciones — candidato
razonable, se puede adoptar en `/speckit-tasks` si se prefiere no mantener el runner a mano; no se
descarta, se deja como alternativa válida no bloqueante para esta fase de investigación).

---

## R5 — Criptografía (identidad, reto-respuesta, ECDH, cifrado de payload)

**Decision**:
- Identidad del agente y firma de reto-respuesta (FR-002, FR-002a): **Ed25519** (`ed25519-dalek`).
- Intercambio de claves efímero por conexión (FR-021a): **X25519** (`x25519-dalek`).
- Derivación de la clave de sesión desde el secreto compartido: **HKDF-SHA256**.
- Cifrado de payload de extremo a extremo (FR-021): **ChaCha20-Poly1305** (AEAD).

**Rationale**: es la combinación estándar moderna (el mismo patrón que Signal/WireGuard/TLS 1.3
usan) para "identidad de firma duradera + secreto de sesión efímero + cifrado autenticado de
payload"; todas son primitivas ampliamente auditadas con crates Rust maduros y sin dependencias del
sistema operativo (coherente con FR-015). ChaCha20-Poly1305 en particular evita depender de
aceleración AES-NI de hardware, relevante porque el agente debe funcionar igual en Windows, Linux y
macOS sobre x86_64 y ARM64 (FR-016).

**Alternatives considered**: RSA para la identidad (descartado — claves más grandes, más lento,
sin ventaja sobre Ed25519 para este caso de uso); AES-GCM para el payload (opción igualmente válida;
se prefiere ChaCha20-Poly1305 por no depender de aceleración de hardware específica de x86, sin que
esto sea una diferencia de seguridad relevante entre ambas).

*Nota sobre latencia*: no hay un SLA de latencia RPC explícito en `spec.md` — el diseño (ECDH por
conexión de navegador, no por operación) evita repetir el intercambio de claves en cada petición,
así que el coste criptográfico recurrente por operación es solo el cifrado AEAD simétrico, que es
del orden de microsegundos y no debería ser el cuello de botella frente a la latencia de red del
relay. Si `/speckit-tasks` necesita un objetivo numérico de latencia end-to-end, requerirá una
clarificación explícita de la spec — no se ha inventado uno aquí.

---

## R6 — Herramientas de testing

**Decision**: agente Rust → `cargo test` (tests unitarios) + `tokio::test` para código async;
Worker/Durable Object → `vitest` con `@cloudflare/vitest-pool-workers` (el runner de tests oficial
de Cloudflare para Workers, ejecuta contra un runtime Workers real, no un mock).

**Rationale**: son las herramientas estándar y oficialmente soportadas de cada ecosistema — no hay
razón de dominio para desviarse. Preserva el espíritu del Principio IV de la constitución (tests
como parte innegociable del desarrollo) aunque ese principio, literalmente, solo ata al código .NET
hoy.

**Alternatives considered**: `wrangler dev` + tests end-to-end manuales sin framework (insuficiente
para TDD real); `miniflare` standalone (predecesor de `vitest-pool-workers`, ya no es la vía
recomendada por Cloudflare para proyectos nuevos).

---

## R7 — Mecanismo de sesión de aplicación tras el login (resuelve la Assumption abierta de spec.md)

**Decision**: tras validar credenciales (FR-004), el agente emite un **token de sesión opaco y
firmado** (p. ej. un JWT compacto firmado con una clave de firma de sesión propia del agente,
distinta de su identidad de conexión FR-002/FR-002a, con expiración corta y renovación
transparente). El navegador incluye ese token en cada operación RPC posterior dentro del mismo
contexto cifrado (FR-021); **el agente es el único validador del token — Cloudflare nunca lo
inspecciona ni lo entiende**, preservando FR-004 (Cloudflare no autentica usuarios finales).

**Rationale**: satisface FR-024 (JWT exigido de forma consistente en todos los endpoints de
negocio) reutilizando el patrón JWT ya usado por el sistema .NET actual (`specs/006-rest-api-and-auth`,
D004 de `Docs/DecisionesArquitectura.md`) — minimiza la sorpresa de diseño para quien migre el
código de autenticación existente. Usar una clave de firma de sesión distinta de la identidad
criptográfica de conexión (FR-002) evita acoplar la rotación de una a la otra: revocar sesiones de
usuario no debería invalidar la identidad del agente frente al registro de Cloudflare.

**Alternatives considered**: cookies de sesión con estado guardado en el Worker (descartado —
requeriría que Cloudflare mantenga estado de sesión de usuarios finales, contradiciendo FR-004);
reenviar la contraseña en cada petición en vez de un token (descartado — peor práctica de
seguridad sin ningún beneficio).

---

## Resumen de decisiones

| # | Área | Decisión |
|---|---|---|
| R1 | Runtime/WS del agente | tokio + tokio-tungstenite + rustls |
| R2 | Control plane | TypeScript, Cloudflare Workers + Durable Object (WebSocket Hibernation API) |
| R3 | Persistencia del agente | rusqlite (bundled), SQL explícito |
| R4 | Migraciones | ficheros SQL versionados embebidos, runner propio (alternativa: `refinery`) |
| R5 | Criptografía | Ed25519 (identidad) + X25519 (ECDH) + HKDF-SHA256 + ChaCha20-Poly1305 |
| R6 | Testing | cargo test/tokio::test (agente); vitest + vitest-pool-workers (control plane) |
| R7 | Sesión de aplicación | JWT firmado por el agente, validado solo por el agente, nunca por Cloudflare |

Todos los `NEEDS CLARIFICATION` del Technical Context de `plan.md` quedan resueltos arriba.
