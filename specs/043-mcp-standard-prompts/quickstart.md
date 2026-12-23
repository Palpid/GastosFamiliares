# Quickstart: Prompts MCP estándar

## Escenario 1 — Usar un prompt de fábrica desde un cliente MCP (US1)

1. Con una instalación nueva (seed ya aplicado), conectar un cliente MCP real (Claude Code/
   Desktop) a la instancia con el MCP activado.
2. Pedir la lista de prompts del servidor (`prompts/list`) → verificar que aparecen "Cierre de
   mes" y "Evaluación de gastos del periodo".
3. Invocar "Cierre de mes" (`prompts/get`) → verificar que el LLM recibe una instrucción coherente
   que lo guía a usar tools ya existentes (`gastos_get_report`, etc.), no un texto vacío ni un
   error.

## Escenario 2 — Público/privado desde el backoffice (US2)

1. Desde Configuración, marcar "Evaluación de gastos del periodo" como privado.
2. Repetir `prompts/list` desde el cliente MCP → verificar que ya no aparece, sin reiniciar nada.
3. Volver a marcarlo público → verificar que reaparece en la siguiente consulta.

## Escenario 3 — Crear, editar y restaurar (US2, Clarifications)

1. Crear un prompt nuevo desde Configuración con un argumento propio → verificar que aparece en
   el catálogo y, si es público, en `prompts/list`.
2. Editar el contenido de "Cierre de mes" (uno de fábrica) → verificar que el cambio se refleja al
   invocarlo.
3. Restaurarlo → verificar que vuelve exactamente al contenido de fábrica original, no al último
   guardado.
4. Intentar restaurar el prompt creado en el paso 1 (no es de fábrica) → verificar que el sistema
   lo rechaza o no ofrece la opción, sin vaciar su contenido.

## Escenario 4 — Argumentos (research.md Decisión 4)

1. Invocar un prompt con un argumento declarado (p. ej. `mes=agosto`) pasando ese valor.
2. Verificar que el texto devuelto sustituye `{{mes}}` por "agosto" literalmente, sin ningún
   cálculo ni dato adicional inventado por el sistema.

## Validación de regresión

- `cargo test`/`clippy`/`fmt` limpios en `agent/` y `mcp-gateway/`.
- `npm run build`/`lint` limpios en `frontend/`.
- El catálogo de 105 tools MCP no cambia (research.md Decisión 6) — el test de conteo de
  `tools.rs` sigue en 105.
