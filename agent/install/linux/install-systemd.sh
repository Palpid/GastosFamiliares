#!/usr/bin/env bash
# Instala el agente de GastosFamiliares como servicio systemd (FR-017).
#
# Uso: sudo ./install-systemd.sh --control-plane wss://gastos.example.com/agent-connect \
#          [--install-dir /opt/gastos-agent] [--data-dir /var/lib/gastos-agent]
set -euo pipefail

INSTALL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DATA_DIR="/var/lib/gastos-agent"
CONTROL_PLANE_URL=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --control-plane) CONTROL_PLANE_URL="$2"; shift 2 ;;
    --install-dir) INSTALL_DIR="$2"; shift 2 ;;
    --data-dir) DATA_DIR="$2"; shift 2 ;;
    *) echo "Argumento desconocido: $1" >&2; exit 1 ;;
  esac
done

if [[ -z "$CONTROL_PLANE_URL" ]]; then
  echo "Falta --control-plane <url>" >&2
  exit 1
fi

if [[ $EUID -ne 0 ]]; then
  echo "Este script debe ejecutarse como root (sudo)." >&2
  exit 1
fi

# El binario descargado desde la landing page se llama "gastos-agent-linux-x86_64" (nombre
# estable por plataforma, ver agent-build.yml) -- se acepta ese nombre o "gastos-agent" (por si
# el usuario ya lo renombro, o para desarrollo local con `cargo build --release`), sin exigir un
# paso de renombrado manual que nadie documenta en ningun sitio.
BINARY_NAME=""
for candidate in gastos-agent gastos-agent-linux-x86_64; do
  if [[ -f "$INSTALL_DIR/$candidate" ]]; then
    # Un binario recien descargado (curl/navegador) no trae el bit de ejecucion -- se lo damos
    # aqui en vez de exigir un `chmod +x` manual sin documentar en ningun sitio.
    chmod +x "$INSTALL_DIR/$candidate"
    BINARY_NAME="$candidate"
    break
  fi
done
if [[ -z "$BINARY_NAME" ]]; then
  echo "No se encuentra gastos-agent ni gastos-agent-linux-x86_64 en $INSTALL_DIR" >&2
  exit 1
fi

if ! id -u gastos-agent >/dev/null 2>&1; then
  echo "Creando usuario de servicio dedicado 'gastos-agent'..."
  useradd --system --no-create-home --shell /usr/sbin/nologin gastos-agent
fi

mkdir -p "$DATA_DIR"
chown -R gastos-agent:gastos-agent "$DATA_DIR"

echo "Generando unidad systemd..."
sed \
  -e "s#__INSTALL_DIR__#${INSTALL_DIR}#g" \
  -e "s#__CONTROL_PLANE_URL__#${CONTROL_PLANE_URL}#g" \
  -e "s#__DATA_DIR__#${DATA_DIR}#g" \
  -e "s#__BINARY_NAME__#${BINARY_NAME}#g" \
  "$INSTALL_DIR/gastos-agent.service" > /etc/systemd/system/gastos-agent.service

systemctl daemon-reload
systemctl enable --now gastos-agent.service

echo "Servicio 'gastos-agent' instalado y arrancado. Logs: journalctl -u gastos-agent -f"
