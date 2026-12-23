# Quickstart: validar el arranque y datos semilla del agente remoto

1. Arrancar el agente sobre una base de datos vacía → log confirma admin sembrado y las 10
   categorías/6 proveedores/7 locales/8 artículos/3 equivalencias base creados.
2. Reiniciar el agente (misma base de datos) → ningún dato duplicado (SC-002) — verificable
   contando filas en cada tabla antes/después del segundo arranque.
3. `dotnet test` sigue en verde (sin cambios en `.NET`, esta capacidad es interna al agente sin
   ruta RPC pública que valide en vivo vía protocolo — se valida por recuento de filas directo
   sobre la base SQLite del agente, no por el canal cifrado).
