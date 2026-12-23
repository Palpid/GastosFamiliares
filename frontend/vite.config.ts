import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  build: {
    // specs/052: el .NET self-hosted (`src/GastosFamiliares.WebApi/wwwroot`) se retiró —
    // único build real, único destino: el estático que sirve `mcp-gateway` (control-plane Rust,
    // `FRONTEND_PUBLIC_DIR`/`static_route::DEFAULT_FRONTEND_PUBLIC_DIR`).
    outDir: '../mcp-gateway/public',
    emptyOutDir: true,
  },
  server: {
    proxy: {
      // specs/052: antes apuntaba al .NET (`:5159`, retirado). Ahora apunta al control-plane Rust
      // real (`mcp-gateway`), que relaya cada petición al `agent` (dataplane) por WebSocket.
      //
      // Para levantar `mcp-gateway` en local (desde `mcp-gateway/`):
      //   MCP_OAUTH_DATA_DIR=./data cargo run --bin mcp-server
      // Con eso basta: sin fijar `MCP_GATEWAY_ADDR` el binario escucha en `0.0.0.0:8090`
      // (mismo valor que el target de abajo) — ver default en
      // `mcp-gateway/bin/mcp-server/src/main.rs`. En producción el puerto real es `8787`
      // (`mcp-gateway/docker-compose.yml`), pero en dev conviene dejar el binario con su propio
      // puerto por defecto para no tener que fijar `MCP_GATEWAY_ADDR` a mano.
      //
      // El `agent` (dataplane) se levanta aparte (desde `agent/`) apuntando a este mismo puerto:
      //   cargo run -- --control-plane ws://127.0.0.1:8090/agent-connect --data-dir ./data \
      //     --initial-admin-password admin123
      '/api': {
        target: 'http://localhost:8090',
        changeOrigin: true,
      },
      // Modo remoto (specs/017): con `InstanceId` en la URL (`/XXXX-XXXX/...`), `secureChannel.ts`
      // llama directamente a `/${instanceId}/session-init` y `/${instanceId}/api/...` — sin pasar
      // por el prefijo `/api` de arriba. Solo estos dos sufijos se proxyean (regex acotada a
      // propósito): la propia navegación de página a `/XXXX-XXXX/login` o `/XXXX-XXXX/dashboard`
      // NO debe proxyearse — tiene que servirla este mismo Vite (SPA/HMR), no `mcp-gateway`.
      '^/[0-9A-Za-z]{4}-[0-9A-Za-z]{4}/session-init$': {
        target: 'http://localhost:8090',
        changeOrigin: true,
      },
      '^/[0-9A-Za-z]{4}-[0-9A-Za-z]{4}/api/': {
        target: 'http://localhost:8090',
        changeOrigin: true,
      },
    },
  },
})
