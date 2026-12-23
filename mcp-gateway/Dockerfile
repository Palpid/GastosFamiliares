# specs/049-rust-control-plane-fusion (T07+T09) — imagen de un único servicio "control-plane"
# (Rust), que sustituye a los dos servicios Docker separados que había antes (`worker/Dockerfile`,
# Node). T09 retiró `worker/` por completo del repo: ya no existe ningún proceso Node separado,
# ni en el repo ni en el pipeline de despliegue. Este único binario atiende: AS OAuth 2.1, puerta
# MCP, relay WS/HTTP de agentes (antes `worker/`, specs/049 T03-T06) y el estático del frontend —
# ver `odd/tasks/049-rust-control-plane-fusion.md`.
#
# El contexto de build de ESTE Dockerfile es la RAÍZ DEL REPO, no `mcp-gateway/` (ver
# `mcp-gateway/docker-compose.yml`: `build.context: ..`, `build.dockerfile: mcp-gateway/Dockerfile`)
# — necesario porque la etapa 1 ahora también construye `frontend/`. Todas las rutas `COPY` de
# abajo son relativas a esa raíz.

# --- Etapa 1: assets estáticos del frontend --------------------------------------------------
# `npm run build:control-plane` (`frontend/package.json`; T09 renombró el script — antes
# `build:worker` — porque ya no hay ningún `worker/` real al que apuntar; el flag `--mode worker`
# de Vite NO se renombra: sigue siendo el nombre de modo que carga `frontend/.env.worker`
# (`VITE_DEPLOY_TARGET=worker`), un valor de lógica de negocio del frontend ajeno a esta tarea)
# escribe en la ruta relativa `../mcp-gateway/public`. Dentro de ESTA etapa efímera, esa ruta
# resuelve a `/app/mcp-gateway/public` — nunca existe `mcp-gateway/` entero aquí, solo ese
# directorio de salida — y se copia a la etapa 3 (`COPY --from=frontend-build`) más abajo.
FROM node:22-alpine AS frontend-build
WORKDIR /app/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend ./
RUN npm run build:control-plane

# --- Etapa 2: binario Rust ---------------------------------------------------------------------
FROM rust:1-slim-bookworm AS rust-build
WORKDIR /app
COPY mcp-gateway/Cargo.toml mcp-gateway/Cargo.lock ./
COPY mcp-gateway/bin ./bin
COPY mcp-gateway/crates ./crates
RUN cargo build --release -p mcp-server

# --- Etapa 3: runtime ----------------------------------------------------------------------------
# `reqwest` usa `rustls-tls` (sin OpenSSL) — la imagen final solo necesita `ca-certificates` para
# TLS saliente (puente admin de Keycloak). Ninguna llamada saliente a `CONTROL_PLANE_BASE_URL`
# necesita ya TLS: el relay vive en el mismo proceso desde T05/T06, esa URL es loopback (ver
# `docker-compose.yml`).
FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=rust-build /app/target/release/mcp-server ./mcp-server
# Frontend ya construido (specs/049 T05: servido por `static_route::combined_fallback` como
# fallback de menor prioridad). `FRONTEND_PUBLIC_DIR` por defecto vale `public` relativo al cwd
# del proceso (`/app`, ver `static_route::DEFAULT_FRONTEND_PUBLIC_DIR`) — coincide con este
# layout sin necesitar sobreescribir la variable.
COPY --from=frontend-build /app/mcp-gateway/public ./public
# specs/049 T09: superpone sobre lo anterior el contenido real de `mcp-gateway/public/` tal como
# está en el CONTEXTO DE HOST (no la etapa interna de arriba) — necesario porque los binarios de
# release del agente + `version.json` NUNCA pasan por la etapa `frontend-build` (esa etapa solo
# compila `frontend/`): los coloca `control-plane-deploy.yml` directamente en
# `mcp-gateway/public/downloads/` y `mcp-gateway/public/version.json` (descargados del artifact de
# `agent-build.yml`) ANTES de `docker compose build`. Mismo mecanismo exacto que tenía el
# `worker/Dockerfile` retirado (`COPY public ./public` desde su propio contexto, que era
# `worker/` y por tanto ya incluía esos dos elementos). `mcp-gateway/public/` siempre existe como
# directorio (los 6 ficheros de frontend recién migrados desde `worker/public/` quedan commiteados
# aquí como baseline, ver T09), así que este `COPY` nunca falla por ausencia del directorio en sí
# — solo compila `downloads/`/`version.json` cuando están presentes en el checkout del runner.
# Contrapartida aceptada (idéntica a la que ya existía con `worker/`, no nueva): un `docker
# compose build` manual, sin haber ejecutado antes el paso "Construir el frontend" de CI en ese
# mismo checkout, superpone el baseline commiteado (potencialmente desactualizado) sobre el build
# fresco de la etapa 1 — nunca pasa en el pipeline real, donde ambos builds parten del mismo commit.
COPY mcp-gateway/public ./public

EXPOSE 8787
CMD ["./mcp-server"]
