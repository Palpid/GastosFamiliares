#!/usr/bin/env bash
# Elimina el servicio systemd del agente de GastosFamiliares (ver install-systemd.sh).
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
  echo "Este script debe ejecutarse como root (sudo)." >&2
  exit 1
fi

systemctl stop gastos-agent.service 2>/dev/null || true
systemctl disable gastos-agent.service 2>/dev/null || true
rm -f /etc/systemd/system/gastos-agent.service
systemctl daemon-reload

echo "Servicio 'gastos-agent' eliminado. Los datos en el directorio de datos NO se han borrado."
