# GastosFamiliares

Gestión de gastos familiares con captura de tickets vía Telegram, procesamiento OCR con IA (Groq/GLM-4V), y backoffice web para revisión, clasificación y análisis.

## Stack

| Capa | Tecnología |
|------|-----------|
| `agent` (dataplane) | Rust — binario único, dueño de todos los datos del cliente (SQLite local) |
| `mcp-gateway` (control-plane) | Rust — AS OAuth 2.1, relay de agentes y servidor MCP; operado por el vendor; también sirve el frontend estático y la landing |
| Frontend | React 19, TypeScript, Vite 8, Recharts |
| IA / OCR | Groq (LLaMA Vision) o GLM-4V, configurable desde la UI de Ajustes |
| Captura | Bot de Telegram |
| Despliegue | Binario único por plataforma (Windows/Linux/macOS), servicio del sistema (NSSM/systemd/launchd) — ver `agent/install/README.md` |

## Requisitos previos

- **Rust (toolchain estable)** — para compilar `agent/` y `mcp-gateway/`
- **Node.js ≥ 20** — para compilar el frontend
- **Cuenta de Telegram** con bot creado via [@BotFather](https://t.me/BotFather)
- **API Key de visión** — Groq o GLM-4V (se configura desde la UI de Ajustes, no hace falta antes de arrancar)

## Arranque rápido (desarrollo)

### 1. Clonar

```bash
git clone <repo-url>
cd GastosFamiliares
```

### 2. Arrancar `mcp-gateway` (control-plane) + `agent` (dataplane) + frontend

No hay fichero de configuración estático (`appsettings.json` ya no existe) — la contraseña inicial
del admin se pasa por CLI al arrancar el `agent`, y el resto de ajustes (proveedor de visión/IA,
token de Telegram, etc.) se configuran después desde la UI de Ajustes y se persisten en SQLite.

**Terminal 1 — `mcp-gateway`** (control-plane, puerto por defecto `8090`):
```bash
cd mcp-gateway
MCP_OAUTH_DATA_DIR=./data cargo run --bin mcp-server
```

**Terminal 2 — `agent`** (dataplane, se conecta al control-plane anterior):
```bash
cd agent
cargo run -- --control-plane ws://127.0.0.1:8090/agent-connect --data-dir ./data --initial-admin-password admin123
```

El `agent` imprime su `InstanceId` (formato `XXXX-XXXX`) al arrancar.

**Terminal 3 — Frontend** (puerto 5173, con proxy `/api` → `mcp-gateway` en `:8090`):
```bash
cd frontend
npm install
npm run dev
```

Abrir `http://localhost:5173/<InstanceId>/login` (el `InstanceId` impreso por el `agent`) e iniciar
sesión con `admin` / `admin123` (o la contraseña indicada en `--initial-admin-password`).

## Build e instalación

- **`agent`** (dataplane, por plataforma): ver `agent/install/README.md` — scripts para
  Windows (NSSM), Linux (systemd) y macOS (launchd).
- **`mcp-gateway`** (control-plane): se despliega como contenedor Docker (`mcp-gateway/Dockerfile`,
  `mcp-gateway/docker-compose.yml`), lo opera el vendor — no es una instalación del cliente.
- **Frontend**: `npm run build` en `frontend/` lo compila y lo deja en `mcp-gateway/public/`, listo
  para que `mcp-gateway` lo sirva como estático (incluida la landing).

## Usuarios por defecto

En el primer arranque la aplicación crea el usuario administrador y los **datos base** (solo si las
tablas están vacías). Los datos de ejemplo se cargan bajo demanda desde **Ajustes → Datos de
ejemplo** (solo administradores).

### Usuario administrador

| Campo | Valor |
|-------|-------|
| Username | `admin` |
| Password | `admin123` (o la configurada en `Admin:InitialPassword`) |
| Rol | Admin |

> ⚠️ **Cambiar el password** tras el primer login.

### Datos base (primer arranque, también bajo demanda)

- **Categorías:** Alimentación, Hogar, Transporte, Salud, Ocio, Educación, Ropa, Higiene, Mascotas, Otros
- **Artículos genéricos:** Leche entera, Pan de molde, Aceite de oliva, Arroz, Pasta, Detergente, Papel higiénico, Gasolina
- **Equivalencias:** 3 reglas de ejemplo (e.g. "Leche entera Hacendado 1L" → "Leche entera")
- **Prompts MCP de fábrica:** cierre de mes y evaluación de gastos del periodo

### Datos de simulacro (solo bajo demanda)

Sirven para configurar rápido la aplicación o evaluarla sin cargar datos reales. Se cargan una sola
vez desde **Ajustes → Datos de ejemplo**:

- **Miembros:** Pareja (Adult, 2.000 € de ingresos), Hijo1 e Hijo2 (Child, solo lectura)
- **Bancos:** 2 bancos, con una cuenta corriente familiar y una tarjeta de crédito
- **Proveedores y locales:** Mercadona, Consum, Carrefour, Lidl, Dia y Aldi, con 7 locales
- **Tickets:** 14 tickets de los últimos ~3 meses, con líneas y reparto entre miembros
- **Movimientos bancarios:** 6 movimientos pendientes de conciliar

### Reiniciar la base de datos

**Ajustes → Datos de ejemplo → Zona de peligro** borra todos los datos y conserva solo al
administrador y los ajustes. Crea una copia de seguridad antes y exige escribir `REINICIAR`.
Después se puede volver a cargar el seed base.

## Estructura del proyecto

```
GastosFamiliares/
├── agent/                                # Dataplane (Rust) — dueño de todos los datos del cliente
│   ├── src/domain/                       # Casos de uso (un fichero por capacidad de negocio)
│   ├── src/rpc/                          # Despacho de peticiones venidas del control-plane
│   └── install/                          # Scripts de instalación por plataforma
├── mcp-gateway/                          # Control-plane (Rust) — AS OAuth 2.1, relay, servidor MCP
│   └── bin/mcp-server/                   # Binario `mcp-server`, sirve también el frontend estático
├── frontend/                             # React 19 + TypeScript + Vite
│   └── src/
│       ├── pages/                        # Vistas principales
│       ├── components/                   # Componentes reutilizables
│       ├── widgets/                      # Widgets del dashboard
│       ├── reports/                      # Informes
│       └── api/                          # Cliente HTTP y tipos
├── specs/                                # Especificaciones por funcionalidad (histórico ODD)
└── Docs/                                 # PRD, especificaciones UX, decisiones de arquitectura
```

## Configuración de Telegram

1. Habla con [@BotFather](https://t.me/BotFather) en Telegram
2. Crea un bot nuevo: `/newbot` → sigue las instrucciones
3. Copia el token y pégalo en la UI de Ajustes (`Telegram:BotToken`, se persiste en SQLite)
4. Los usuarios envían fotos de tickets al bot
5. El bot procesa el OCR, extrae líneas de detalle, y las deja en estado pendiente de revisión
6. Desde el backoffice se revisa, corrige y valida cada ticket

## Configuración de visión (OCR) e interpretación de extractos

El sistema usa dos servicios de IA independientes: **visión** (OCR de tickets, con imágenes) e **interpretación** (formato de extractos bancarios, con texto). Ambos son compatibles con la API de OpenAI, así que funcionan con cualquier proveedor compatible.

| Servicio | Proveedor por defecto | Dónde conseguir API key |
|----------|----------------------|------------------------|
| Visión — OCR de tickets | Groq `meta-llama/llama-4-scout-17b-16e-instruct` | [console.groq.com](https://console.groq.com) |
| Visión — OCR de tickets | GLM-4V (alternativa) | [open.bigmodel.cn](https://open.bigmodel.cn) |
| Interpretación — extractos | Groq `llama-3.3-70b-versatile` | [console.groq.com](https://console.groq.com) |

La API key y el modelo se configuran desde la **UI de Ajustes** (se guardan en la BD) tras arrancar el `agent`. El catálogo de proveedores disponibles está en `agent/src/domain/ai_providers.rs`.

Si no se configura ninguna API key, el servicio arranca **deshabilitado** (resto de la app funciona con normalidad).

> **Cómo añadir modelos nuevos o cambiar de proveedor** (OpenAI, OpenRouter, Azure, Ollama…): ver **[Docs/MODELOS_IA.md](Docs/MODELOS_IA.md)** — la mayoría no requiere tocar código, solo añadir una entrada al catálogo.

## Arquitectura

Dos binarios Rust, cada uno dueño de una responsabilidad distinta:

- **`agent`** (dataplane) — un binario único por cliente, sin runtimes externos. Guarda todos los
  datos del cliente en su propia SQLite local, corre el bot de Telegram y el procesado de IA
  (visión/OCR, interpretación de extractos), y se conecta al control-plane por WebSocket
  (`/agent-connect`) para recibir peticiones del frontend y reenviar las respuestas.
- **`mcp-gateway`** (control-plane) — lo opera el vendor, no el cliente. Es el AS OAuth 2.1, el
  relay que reenvía cada petición del frontend al `agent` correspondiente (por `InstanceId`), el
  servidor MCP, y el servidor estático del frontend compilado (incluida la landing cuando no hay
  `InstanceId` en la URL).

El frontend decide en el cliente, por la URL (`/<InstanceId>/...` o sin ella), si habla con el
`agent` remoto a través del `mcp-gateway` o muestra la landing pública — no depende de ninguna
variable de entorno de build (`App.tsx`, `api/client.ts`).

## Puertos

| Servicio | Puerto (dev) | Puerto (producción) |
|----------|--------------|----------------------|
| `mcp-gateway` (control-plane) | `8090` (default del binario si no se fija `MCP_GATEWAY_ADDR`) | `8787` (detrás de `cloudflared`, ver `mcp-gateway/docker-compose.yml`) |
| Frontend dev server (Vite) | `5173`, proxy `/api` → `mcp-gateway` | n/a — en producción `mcp-gateway` sirve el frontend ya compilado |

## Licencia

Este proyecto se distribuye bajo la [PolyForm Noncommercial License 1.0.0](LICENSE). Puedes usarlo, modificarlo y mejorarlo libremente para fines no comerciales (uso personal, estudio, etc.), conservando los avisos `Required Notice:` del archivo `LICENSE`.

El uso comercial **requiere autorización escrita previa** del autor y debe acreditarlo; consulta [COMMERCIAL.md](COMMERCIAL.md).

> Al prohibir el uso comercial, esta licencia no cumple la definición de código abierto de la OSI: es *source-available*.
