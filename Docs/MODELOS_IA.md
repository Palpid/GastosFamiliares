# Modelos de IA para Visión e Interpretación

El sistema usa dos servicios de IA independientes y configurables en caliente (hot-reload):

| Servicio | Interfaz | Entrada | Catálogo (appsettings) | Settings (BD) |
|----------|----------|---------|------------------------|---------------|
| **Visión / OCR de tickets** | `IVisionService` | Imagen del ticket (base64) | `VisionProviders[]` | `Vision:*` |
| **Interpretación de extractos** | `IStatementFormatService` | Texto CSV del extracto bancario | `TextProviders[]` | `StatementFormat:*` |

> **Clave:** los dos servicios hablan el protocolo **OpenAI-compatible** (`POST /chat/completions`, auth `Bearer`, `response_format: json_object`). Por eso **cualquier API compatible con OpenAI funciona sin tocar código** — solo hay que añadir una entrada al catálogo.

---

## 1. Modelos soportados de serie

### Visión (OCR de tickets)

Definidos en `appsettings.json` → `VisionProviders[]`:

| Id | Nombre | Modelo por defecto | BaseUrl | Dónde conseguir API key |
|----|--------|--------------------|---------|-------------------------|
| `groq` | Groq (Llama 4 Scout) | `meta-llama/llama-4-scout-17b-16e-instruct` | `https://api.groq.com/openai/v1` | [console.groq.com](https://console.groq.com) |
| `glm4v` | GLM-4V (ZhipuAI) | `glm-4v` | `https://open.bigmodel.cn/api/paas/v4` | [open.bigmodel.cn](https://open.bigmodel.cn) |

### Interpretación de extractos (texto)

Definidos en `appsettings.json` → `TextProviders[]`:

| Id | Nombre | Modelo por defecto | BaseUrl |
|----|--------|--------------------|---------|
| `groq` | Groq (Llama 3.3 70B) | `llama-3.3-70b-versatile` | `https://api.groq.com/openai/v1` |

---

## 2. Cómo se elige el modelo en tiempo de ejecución

El flujo de resolución (en `VisionServiceProxy.CreateAdapter` / `StatementFormatServiceProxy.CreateAdapter`) es:

```
1. Provider   = Settings[Provider key]     → p.ej. "groq"   (default si vacío: "groq")
2. ApiKey     = Settings[ApiKey key]       → si vacío → DisabledVisionService (servicio deshabilitado)
3. Model      = Settings[Model key]        → si vacío, cae al default del catálogo
4. BaseUrl    = Settings[BaseUrl key]      → si vacío, cae al default del catálogo
5. Catalog    = appsettings → VisionProviders[] / TextProviders[]  resuelve Model y BaseUrl por Id
6. Adapter    = OpenAiCompatibleVisionAdapter (un único adapter; provider/model/baseUrl son datos)
```

Prioridad: **Settings de BD > catálogo de appsettings > valores hardcodeados por defecto.**

Esto significa que puedes **sobreescribir solo el modelo** sin tocar el resto: deja `Vision:BaseUrl` vacío (cae al catálogo) y rellena `Vision:Model` con el modelo concreto que quieras.

---

## 3. Añadir un modelo nuevo (sin tocar código)

Para cualquier proveedor **compatible con la API de OpenAI** (v.g. OpenAI `gpt-4o`, Azure OpenAI, OpenRouter, Together, Fireworks, un endpoint de Ollama con visor, vLLM propio…), basta con añadir una entrada al catálogo correspondiente en `src/GastosFamiliares.WebApi/appsettings.json`:

```jsonc
// appsettings.json
{
  "VisionProviders": [
    {
      "Id": "openai",                                    // coincide con Settings Vision:Provider
      "Name": "OpenAI (GPT-4o)",                         // nombre a mostrar en la UI
      "Model": "gpt-4o",                                 // modelo por defecto
      "BaseUrl": "https://api.openai.com/v1"             // endpoint OpenAI-compatible
    }
    // , { ...más entradas... }
  ],
  "TextProviders": [
    {
      "Id": "openai",
      "Name": "OpenAI (GPT-4o-mini)",
      "Model": "gpt-4o-mini",
      "BaseUrl": "https://api.openai.com/v1"
    }
  ]
}
```

Campos de cada entrada del catálogo:

| Campo | Obligatorio | Descripción |
|-------|-------------|-------------|
| `Id` | sí | Identificador que va en `Vision:Provider` / `StatementFormat:Provider`. Debe ser único dentro del catálogo. |
| `Name` | sí | Etiqueta legible que se muestra en la página de Ajustes. |
| `Model` | sí | Modelo por defecto si no se especifica en BD. |
| `BaseUrl` | sí | Raíz del endpoint (sin `/chat/completions`). Se usa `{BaseUrl}/chat/completions`. |

Después de editar `appsettings.json`, **reinicia la API** (el catálogo se lee al arrancar). La configuración concreta (API key, modelo concreto, base URL) se pone después desde la **página de Ajustes** del frontend, que la guarda en la tabla `Settings` de la BD.

> **Requisito de compatibilidad.** Para que un modelo funcione sin código extra debe soportar:
> - `POST {BaseUrl}/chat/completions` con el esquema de mensajes de OpenAI.
> - Auth `Authorization: Bearer {ApiKey}`.
> - Imágenes como `content` tipo `image_url` con `data:image/jpeg;base64,...` (solo para Visión).
> - `response_format: { "type": "json_object" }` y `temperature: 0.0`.
> - Respuesta con `choices[0].message.content` conteniendo el JSON del esquema de `FiscalExtractionResult` (visión) o `StatementFormatResult` (texto).
>
> El esquema exacto que debe devolver el modelo está definido por los prompts en `VisionPrompts.cs` y `StatementFormatPrompts.cs`.

---

## 4. Configuración desde la UI (recomendado)

No hace falta editar `appsettings.json` para cambiar de modelo o de API key una vez añadido el catálogo. En el frontend:

1. Inicia sesión como admin → **Ajustes**.
2. Tarjeta **Vision IA** (o **StatementFormat**): eliges proveedor del desplegable, pegas la API key, y opcionalmente sobreescribes modelo/base URL.
3. **Probar conexión** (botón) → envía una petición mínima a `/api/providers/test-connection` y reporta éxito + latencia.
4. Guardar → los valores se escriben en la tabla `Settings` con las claves `Vision:Provider`, `Vision:ApiKey`, `Vision:Model`, `Vision:BaseUrl` (o `StatementFormat:*`).
5. El proxy detecta el cambio de settings **en caliente** y reconstruye el adapter sin reiniciar.

`test-connection` (`ProvidersController.TestConnection`) hace un `POST {BaseUrl}/chat/completions` con `max_tokens: 1` y un timeout de 10 s — valida que la API key, el modelo y el endpoint funcionan antes de procesar un ticket real.

---

## 5. Estado deshabilitado

Si `Vision:ApiKey` (o `StatementFormat:ApiKey`) está vacío, el proxy construye un `DisabledVisionService` / `DisabledStatementFormatService` (patrón *Null Object*). La API arranca con normalidad; solo falla si se intenta procesar un ticket/extracto, lanzando un `InvalidOperationException` con mensaje claro. Así el resto de la app (login, catálogos, reportes) sigue siendo usable sin IA.

---

## 6. Un solo adapter para todos los proveedores OpenAI-compatible

El sistema **no** tiene un adapter por proveedor. Existe un único `OpenAiCompatibleVisionAdapter` que sirve a cualquier proveedor que hable el protocolo OpenAI (`POST {BaseUrl}/chat/completions`). El proveedor, modelo y endpoint concretos son **datos** que `VisionServiceProxy` resuelve del catálogo `VisionProviders[]` + los settings de la BD, y se inyectan en el adapter en tiempo de construcción.

Los antiguos `GroqVisionAdapter` y `Glm4vVisionAdapter` eran funcionalmente idénticos (diff verificado) y se colapsaron en uno solo. Añadir un proveedor OpenAI-compatible (OpenAI, Azure OpenAI, OpenRouter, Together, Fireworks, Ollama con visor, vLLM propio…) **no requiere crear ni tocar ningún adapter** — solo una entrada en el catálogo (ver sección 3).

> Observabilidad: al perder la identidad de la clase, el adapter recibe `providerName` en el constructor y lo incluye en todos los logs (`Vision processing started: provider={Provider} model={Model}…`, errores, etc.), de modo que cada entrada de log identifica qué proveedor la generó.

### Añadir un proveedor NO compatible con OpenAI (requiere código)

Si el proveedor usa un protocolo distinto (p.ej. AWS Bedrock con SigV4, Google Gemini nativo, etc.), sí hace falta un adapter nuevo. Pasos:

1. **Nuevo adapter.** Crea una clase `XxxVisionAdapter : IVisionService` en `GastosFamiliares.Infrastructure/Services`, siguiendo el patrón de `OpenAiCompatibleVisionAdapter.cs`:
   - Constructor que reciba `(HttpClient, apiKey, model, baseUrl, providerName, logger)`.
   - `ProcessTicketImageAsync`: lee la imagen, llama a la API del proveedor, parsea a `FiscalExtractionResult`.
   - Mantén el logging estructurado (métodos `partial Log` como los existentes).
2. **Rama en el proxy.** En `VisionServiceProxy.CreateAdapter`, añade un `else if (provider.Equals("xxx", ...))` que instancie tu adapter. (Análogo en `StatementFormatServiceProxy` para texto.)
3. **Entrada en el catálogo.** Añade la entrada a `VisionProviders[]` (o `TextProviders[]`) en `appsettings.json` con el `Id` que coincide con la rama del proxy.
4. **Test de conexión.** Si el endpoint de test difiere del `/chat/completions` estándar, amplía `ProvidersController.TestConnection` para esa familia de proveedores.
5. **Tests.** Añade pruebas en `tests/GastosFamiliares.Infrastructure.Tests/Services/` mockeando el `HttpClient` (mismo enfoque que los tests existentes de adaptadores).

---

## 7. Resumen de archivos implicados

| Archivo | Rol |
|---------|-----|
| `src/GastosFamiliares.WebApi/appsettings.json` | Catálogos `VisionProviders[]` y `TextProviders[]` + defaults |
| `src/GastosFamiliares.Infrastructure/Services/VisionServiceProxy.cs` | Resolución provider→adapter + hot-reload de visión |
| `src/GastosFamiliares.Infrastructure/Services/StatementFormatServiceProxy.cs` | Igual para interpretación de extractos |
| `src/GastosFamiliares.Infrastructure/Services/OpenAiCompatibleVisionAdapter.cs` | Único adapter de visión (sirve a cualquier proveedor OpenAI-compatible) |
| `src/GastosFamiliares.Infrastructure/Services/OpenAiCompatibleStatementFormatAdapter.cs` | Único adapter de interpretación de extractos (texto) |
| `src/GastosFamiliares.Infrastructure/Services/DisabledVisionService.cs` | Null object cuando no hay API key de visión |
| `src/GastosFamiliares.Infrastructure/Services/DisabledStatementFormatService.cs` | Null object cuando no hay API key de texto |
| `src/GastosFamiliares.Infrastructure/Services/VisionPrompts.cs` | Prompt + esquema JSON que el modelo de visión debe devolver |
| `src/GastosFamiliares.Infrastructure/Services/StatementFormatPrompts.cs` | Prompt + esquema para interpretación de extractos |
| `src/GastosFamiliares.Domain/Ports/IVisionService.cs` | Contrato del servicio de visión |
| `src/GastosFamiliares.WebApi/Controllers/ProvidersController.cs` | `GET /api/providers/vision`, `GET /api/providers/text`, `POST /api/providers/test-connection` |
| `src/GastosFamiliares.WebApi/Program.cs` | Registro de proxies y aplicación de migraciones (Evolve) |

---

## 8. Receta rápida: cambiar de Groq a OpenAI para visión

1. Editar `src/GastosFamiliares.WebApi/appsettings.json` → añadir a `VisionProviders[]`:
   ```json
   { "Id": "openai", "Name": "OpenAI (GPT-4o)", "Model": "gpt-4o", "BaseUrl": "https://api.openai.com/v1" }
   ```
2. Reiniciar la API (para que relea el catálogo).
3. UI → Ajustes → Vision IA → proveedor **OpenAI**, pegar API key → **Probar conexión** → Guardar.
4. Enviar un ticket por Telegram y verificar en los logs `Vision adapter swapped from groq to openai`.
