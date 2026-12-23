# Research: Informes y exportación CSV a través del agente remoto

## R1 — `TableData` como filas ordenadas, no un mapa arbitrario

**Decisión**: en vez de replicar `Dictionary<string, object>` (.NET, orden de inserción implícito),
cada fila del informe se modela como `Vec<(String, serde_json::Value)>` serializado como objeto
JSON — serde preserva el orden de inserción de un `Vec` de pares al serializar manualmente
(`serde_json::Map` con `preserve_order` no está activado, así que se construye el `Value::Object`
directamente desde los pares en orden).

**Rationale**: la exportación CSV (FR-003) necesita la cabecera en el mismo orden que las columnas
mostradas en pantalla — igual que `report.TableData[0].Keys` en .NET, que depende del orden de
inserción del diccionario. Un `HashMap` de Rust no preserva orden; un `Vec<(String, Value)>` sí, sin
añadir una dependencia nueva (`serde_json` con la feature `preserve_order` añadiría `indexmap`).

## R2 — CSV como campo de texto (Assumptions de spec.md)

**Decisión**: `POST /api/reports/{type}/export` devuelve `{ "csv": "<contenido con BOM>" }` en vez
de un cuerpo binario — mismo criterio que la imagen de ticket (`specs/018` R3).
