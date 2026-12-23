# Quickstart: validar el análisis real vía CLI

## Prerrequisitos

- Agente compilado y corriendo localmente (`cargo run` o el binario, apuntando a un control plane
  de prueba — ver `agent/install/README.md`).
- `claude` (Claude Code CLI) instalado, en el `PATH`, y **autenticado** en la máquina donde corre
  el agente (`claude --version` debe funcionar sin pedir login).
- Una foto de ticket real (JPEG) para procesar.
- Opcional, para la Historia 2: `codex` instalado y autenticado igual que `claude`.

## Validación 1 — Claude Code CLI, camino feliz (Historia 1)

1. Desde Ajustes, activa "Claude Code CLI" como proveedor de Visión.
2. Sube/envía un ticket real (vía el trigger de Telegram, o `POST /api/tickets/process-image` con
   una imagen de prueba).
3. **Esperado**: el ticket queda `Completed` en segundos/minutos (no indefinidamente en
   `Processing`), con comercio/fecha/líneas/importes extraídos — comparable en calidad a un
   proveedor HTTP como Groq.

## Validación 2 — Fallo controlado (Historia 1, Acceptance Scenario 2)

1. Con "Claude Code CLI" activo, renombra temporalmente el ejecutable `claude` (o revoca su
   autenticación) para forzar un fallo.
2. Procesa un ticket.
3. **Esperado**: el ticket queda `Failed` con un `errorMessage` claro (nunca `Processing`
   indefinidamente, nunca un panic del agente). Restaura `claude` después de esta prueba.

## Validación 3 — Codex CLI (Historia 2, si está disponible)

1. Desde Ajustes, confirma que "Codex CLI" aparece en el catálogo de Visión y que "Probar
   conexión" funciona.
2. Actívalo como proveedor de Visión y repite la Validación 1.
3. **Esperado**: mismo resultado que la Validación 1 — mismo formato, mismo comportamiento ante
   fallo si se repite la Validación 2 con `codex`.

## Validación 4 — El catálogo de Texto no cambia (confirma la nota de alcance)

1. Desde Ajustes, confirma que el catálogo de Texto sigue mostrando solo Groq/custom (sin entrada
   Claude Code CLI/Codex de análisis real) — o si aparece listada por `specs/030`, que "Probar
   conexión" sigue funcionando pero no hay ningún flujo de negocio que dispare un análisis real de
   extracto con ella.
2. **Esperado**: ningún cambio de comportamiento en la interpretación de extractos bancarios
   respecto a antes de esta spec (sigue siendo solo CSV fijo, sección "Extractos bancarios" de la
   landing pública).
