# Quickstart: Un email de Keycloak no puede ser administrador de dos familias a la vez

## Prerrequisitos

- Realm `control_gastos` en `auth.example.com` — sin cambios de configuración de Keycloak
  necesarios (Organizations NO se usa; el interruptor quedó desactivado tras el pivote).
- Dos agentes reales con `InstanceId` distintos, cada uno con su admin local ya sembrado
  (`admin`/`admin123`, comportamiento sin cambios).

## Escenario — Un email no puede ser administrador de dos familias

1. Desde la primera instancia, activar la integración con Keycloak (vínculo MCP) con un email
   real A.
2. En la consola de administración de Keycloak (`Users`), **verificar** que el usuario creado
   tiene el atributo `familyInstanceId` con el `InstanceId` de la primera instancia.
3. Desde la segunda instancia, intentar activar Keycloak usando ese mismo email A → **verificar**
   que se rechaza con un error explícito ("email ya en uso por otra familia"), y que el usuario
   de Keycloak de la primera instancia no cambia de dueño.
4. Reintentar la vinculación de la primera instancia con su propio email A (p. ej. tras un fallo
   de red) → **verificar** que sigue funcionando (reutiliza el vínculo existente, sin error).
5. Confirmar que ninguna de las dos instancias necesitó ningún alta especial para arrancar — el
   admin local (`admin`/`admin123`) ya funcionaba desde el primer arranque, sin ningún asistente.

## Validación de regresión

- `cargo test` en `agent/` y `mcp-gateway/` limpios.
