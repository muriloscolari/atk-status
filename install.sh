#!/usr/bin/env bash
set -euo pipefail

REPO="muriloscolari/atk-status"
BIN_DIR="${HOME}/.local/bin"
BIN_PATH="${BIN_DIR}/atk-status"
AUTOSTART_DIR="${HOME}/.config/autostart"
APPS_DIR="${HOME}/.local/share/applications"
UDEV_RULE="/etc/udev/rules.d/99-atk-mouse.rules"
UDEV_CONTENT='ACTION!="remove", KERNEL=="hidraw*", ATTRS{idVendor}=="373b", MODE="0660", TAG+="uaccess"'

echo "==> Instalando ATK Status..."

mkdir -p "$BIN_DIR" "$AUTOSTART_DIR" "$APPS_DIR"

# 1. Baixar última release (ou usar binário local se já compilado no repo)
if [[ -f "./target/release/atk-status" ]]; then
    echo "==> Usando binário local compilado (./target/release/atk-status)"
    cp "./target/release/atk-status" "$BIN_PATH"
else
    URL="https://github.com/${REPO}/releases/latest/download/atk-status-linux-x86_64"
    echo "==> Baixando última versão de ${URL}..."
    if command -v curl >/dev/null 2>&1; then
        curl -fL --progress-bar "$URL" -o "${BIN_PATH}.tmp"
    elif command -v wget >/dev/null 2>&1; then
        wget -q --show-progress "$URL" -O "${BIN_PATH}.tmp"
    else
        echo "Erro: curl ou wget é necessário para baixar o binário." >&2
        exit 1
    fi
    mv "${BIN_PATH}.tmp" "$BIN_PATH"
fi

chmod +x "$BIN_PATH"

# 2. Configurar regra udev para acesso sem root ao mouse/dongle (VID 0x373B)
if [[ ! -f "$UDEV_RULE" ]] || ! grep -q '373b' "$UDEV_RULE" 2>/dev/null; then
    echo "==> Configurando permissão udev para o mouse ATK (pode pedir sua senha sudo)..."
    printf '%s\n' "$UDEV_CONTENT" | sudo tee "$UDEV_RULE" >/dev/null
    sudo udevadm control --reload-rules
    sudo udevadm trigger
else
    echo "==> Regra udev já configurada em ${UDEV_RULE}."
fi

# 3. Criar atalho no menu de aplicativos e autostart no KDE/Desktop
DESKTOP_ENTRY="[Desktop Entry]
Type=Application
Name=ATK Status
Comment=Monitor de perfil e bateria para ATK A9 Ultra Max 2.0
Exec=${BIN_PATH}
Icon=input-mouse
Terminal=false
Categories=Utility;HardwareSettings;
X-KDE-autostart-phase=2
X-GNOME-Autostart-enabled=true
"

printf '%s' "$DESKTOP_ENTRY" > "${APPS_DIR}/atk-status.desktop"
printf '%s' "$DESKTOP_ENTRY" > "${AUTOSTART_DIR}/atk-status.desktop"

# 4. Iniciar (ou reiniciar) em segundo plano
if pgrep -x atk-status >/dev/null 2>&1; then
    pkill -x atk-status || true
    sleep 0.5
fi

nohup "$BIN_PATH" >/dev/null 2>&1 &
disown || true

echo ""
echo "✓ ATK Status instalado e rodando na bandeja do sistema!"
echo "  Binário:   ${BIN_PATH}"
echo "  Autostart: ${AUTOSTART_DIR}/atk-status.desktop"
echo "  Config:    ${HOME}/.config/atk-status/config.toml"
