#!/usr/bin/env bash
# Elimina el LaunchDaemon del agente de GastosFamiliares (ver install-launchd.sh).
set -euo pipefail

PLIST_LABEL="com.gastosfamiliares.agent"
PLIST_DEST="/Library/LaunchDaemons/${PLIST_LABEL}.plist"

if [[ $EUID -ne 0 ]]; then
  echo "Este script debe ejecutarse como root (sudo)." >&2
  exit 1
fi

if launchctl list "$PLIST_LABEL" >/dev/null 2>&1; then
  launchctl unload "$PLIST_DEST"
fi
rm -f "$PLIST_DEST"

echo "LaunchDaemon '$PLIST_LABEL' eliminado. Los datos en el directorio de datos NO se han borrado."
