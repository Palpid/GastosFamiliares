# Data Model: Portal remoto con agente local

Cubre exclusivamente las entidades **nuevas** introducidas por el contrato de conectividad de esta
spec (FR-001–FR-024). Las entidades de negocio (Ticket, Member, Provider, BankAccount, etc.) ya
están modeladas en `specs/001-016` y se incorporan por referencia (FR-023) — no se reproducen aquí
para no duplicar ni divergir de esos documentos.

---

## Instance

Representa una instalación autónoma de Gastos Familiares — no es necesariamente un registro
persistente en la nube (spec.md, sección Key Entities).

| Campo | Tipo | Notas |
|---|---|---|
| `instance_id` | string corto, apto para URL | FR-001. Formato orientativo `7K4M-P9Q2` (Base32 Crockford u equivalente). Único, no secuencial, con entropía suficiente. No es una credencial. |
| `agent_identity_public_key` | clave pública Ed25519 | FR-002. Ancla de confianza para verificar el reto-respuesta (FR-002a). |

**Dónde vive**: en el agente (local, SQLite) como su propia identidad; en el registro de Cloudflare
solo como clave de indexación efímera mientras hay una conexión activa (FR-009) — nunca persistida
por aplicación en Cloudflare (FR-007).

---

## AgentIdentity (local al agente)

| Campo | Tipo | Notas |
|---|---|---|
| `signing_keypair` | Ed25519 (privada + pública) | FR-002. Persiste entre reinicios/actualizaciones. Se genera una sola vez, en el primer arranque. |
| `created_at` | timestamp | Para diagnóstico/soporte, no expuesto a Cloudflare. |

**Almacenamiento**: fichero local separado de la base de datos SQLite de negocio, con permisos
restringidos por el sistema operativo (0600 en Unix, ACL equivalente en Windows) — para que una
copia de la base de datos (p. ej. un backup, ver `specs/008-backups`) no exponga la clave privada
de identidad del agente.

---

## AgentConnection (efímera, en el registro de Cloudflare)

| Campo | Tipo | Notas |
|---|---|---|
| `instance_id` | string | Clave del registro (FR-009). |
| `websocket_ref` | referencia de conexión Durable Object | No serializable fuera del runtime del Worker. |
| `platform` | enum `Windows` \| `Linux` \| `macOS` | FR-020, mostrado en el portal administrativo. |
| `version` | string (semver del agente) | FR-020. |
| `connected_at` | timestamp | Opcional en el portal (FR-020, "opcionalmente fecha/hora de conexión actual"). |

**Ciclo de vida**: creada al completar la autenticación por reto-respuesta (FR-002a); reemplazada
inmediatamente si llega una nueva conexión autenticada para el mismo `instance_id` (FR-009,
comportamiento de sustitución clarificado); eliminada al desconectarse el WebSocket (FR-008, estado
online efímero). **No se persiste** — vive solo en memoria del Durable Object mientras dura la
conexión (FR-007, FR-009).

---

## EncryptionHandshake (efímera, por sesión de navegador)

| Campo | Tipo | Notas |
|---|---|---|
| `ephemeral_public_key` (navegador) | clave pública X25519 | FR-021a. Generada por sesión, nunca reutilizada. |
| `ephemeral_public_key` (agente) | clave pública X25519 | FR-021a. Igualmente efímera por conexión. |
| `session_key` | derivada vía HKDF-SHA256 del secreto ECDH | Nunca sale del navegador ni del agente (FR-021a); Cloudflare solo retransmite las claves públicas, no secretas. |

**Nota de alcance**: es "por conexión de navegador", no "por conexión agente↔Cloudflare" — un mismo
agente puede tener múltiples handshakes activos simultáneos (uno por pestaña/sesión de navegador
conectada), todos multiplexados sobre el único WebSocket agente↔Cloudflare mediante la correlación
de `RemoteRequest` (ver abajo).

---

## RemoteRequest (efímera, por operación)

| Campo | Tipo | Notas |
|---|---|---|
| `request_id` | UUID o equivalente | FR-011. Único por petición, permite multiplexar múltiples operaciones concurrentes sobre la misma conexión de agente. |
| `instance_id` | string | FR-011, FR-013 (aislamiento — nunca se enruta a otro `instance_id`). |
| `operation` | string | Identifica qué endpoint/capacidad de `specs/001-016` (vía FR-023) se invoca. |
| `payload` | bytes cifrados (AEAD, ver EncryptionHandshake) | FR-021 — Cloudflare nunca ve el contenido descifrado. |
| `timeout_at` | timestamp | FR-012. Una respuesta después de `timeout_at` se descarta. |

---

## SessionToken (aplicación, emitido y validado solo por el agente)

*Nueva entidad, introducida por la Decisión R7 de `research.md` para resolver la Assumption abierta
de `spec.md` sobre el mecanismo de sesión post-login.*

| Campo | Tipo | Notas |
|---|---|---|
| `token` | JWT compacto, firmado por el agente | Firmado con una clave de firma de sesión propia del agente, distinta de `AgentIdentity.signing_keypair` (FR-002). |
| `member_id` | referencia a `Member` (ver `specs/012-member-management`) | Sujeto del token. |
| `issued_at` / `expires_at` | timestamps | Expiración corta, renovación transparente — patrón heredado del sistema .NET actual (D004 de `Docs/DecisionesArquitectura.md`). |

**Invariante crítico (FR-024)**: el agente MUST validar este token en **todos** los endpoints de
negocio expuestos vía el canal remoto, sin excepciones por controller — corrige explícitamente el
hueco de autorización documentado en `specs/006-rest-api-and-auth`. Cloudflare nunca valida ni
interpreta este token — solo transporta el payload cifrado que lo contiene (FR-021, FR-004).

---

## Diagrama de relaciones (conceptual)

```text
Instance 1───1 AgentIdentity (local, con clave privada)
Instance 1───0..1 AgentConnection (activa, efímera, en Cloudflare)
AgentConnection 1───0..N EncryptionHandshake (una por sesión de navegador conectada)
EncryptionHandshake 1───0..N RemoteRequest (una por operación en curso)
RemoteRequest 0..1───1 SessionToken (salvo la propia petición de login, que aún no tiene sesión)
```
