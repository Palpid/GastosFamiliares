#!/usr/bin/env bash
# Instala el agente de GastosFamiliares como LaunchDaemon de macOS (FR-017) -- arranca con el
# sistema, sin necesitar una sesión de usuario iniciada (a diferencia de un LaunchAgent).
#
# Uso: sudo ./install-launchd.sh --control-plane wss://gastos.example.com/agent-connect \
#          [--install-dir /usr/local/gastos-agent] [--data-dir /usr/local/var/gastos-agent]
set -euo pipefail

INSTALL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DATA_DIR="/usr/local/var/gastos-agent"
CONTROL_PLANE_URL=""
PLIST_LABEL="com.gastosfamiliares.agent"
PLIST_DEST="/Library/LaunchDaemons/${PLIST_LABEL}.plist"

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

# El binario descargado desde la landing page se llama "gastos-agent-macos-aarch64" (Apple
# Silicon) o "gastos-agent-macos-x86_64" (Intel, specs/053) -- nombres estables por plataforma,
# ver agent-build.yml. Se acepta cualquiera de los dos, o "gastos-agent" (por si el usuario ya lo
# renombro, o para desarrollo local con `cargo build --release`), sin exigir un paso de
# renombrado manual que nadie documenta en ningun sitio.
BINARY_NAME=""
for candidate in gastos-agent gastos-agent-macos-aarch64 gastos-agent-macos-x86_64; do
  if [[ -f "$INSTALL_DIR/$candidate" ]]; then
    # Un binario recien descargado (curl/navegador) no trae el bit de ejecucion, ni pasa la
    # cuarentena de Gatekeeper -- se lo damos aqui en vez de exigir pasos manuales sin documentar.
    chmod +x "$INSTALL_DIR/$candidate"
    xattr -d com.apple.quarantine "$INSTALL_DIR/$candidate" 2>/dev/null || true
    BINARY_NAME="$candidate"
    break
  fi
done
if [[ -z "$BINARY_NAME" ]]; then
  echo "No se encuentra gastos-agent, gastos-agent-macos-aarch64 ni gastos-agent-macos-x86_64 en $INSTALL_DIR" >&2
  exit 1
fi

mkdir -p "$DATA_DIR/logs"

if launchctl list "$PLIST_LABEL" >/dev/null 2>&1; then
  echo "Descargando la instancia previa de $PLIST_LABEL..."
  launchctl unload "$PLIST_DEST" 2>/dev/null || true
fi

echo "Generando $PLIST_DEST..."
sed \
  -e "s#__INSTALL_DIR__#${INSTALL_DIR}#g" \
  -e "s#__CONTROL_PLANE_URL__#${CONTROL_PLANE_URL}#g" \
  -e "s#__DATA_DIR__#${DATA_DIR}#g" \
  -e "s#__BINARY_NAME__#${BINARY_NAME}#g" \
  "$INSTALL_DIR/com.gastosfamiliares.agent.plist" > "$PLIST_DEST"

chown root:wheel "$PLIST_DEST"
chmod 644 "$PLIST_DEST"

launchctl load -w "$PLIST_DEST"

echo "LaunchDaemon '$PLIST_LABEL' instalado y arrancado. Logs en $DATA_DIR/logs/"
