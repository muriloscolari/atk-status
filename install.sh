#!/usr/bin/env bash
set -euo pipefail

REPO="muriloscolari/atk-status"
DEFAULT_INSTALL_DIR="/opt/atk-status"
AUTOSTART_DIR="${HOME}/.config/autostart"
APPS_DIR="${HOME}/.local/share/applications"
UDEV_RULE="/etc/udev/rules.d/99-atk-mouse.rules"
UDEV_CONTENT='ACTION!="remove", KERNEL=="hidraw*", ATTRS{idVendor}=="373b", MODE="0660", TAG+="uaccess"'

INSTALL_DIR="${INSTALL_DIR:-}"
NON_INTERACTIVE=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --dir|-d)
            INSTALL_DIR="$2"
            shift 2
            ;;
        --yes|-y)
            NON_INTERACTIVE=1
            shift
            ;;
        --help|-h)
            echo "Uso: $0 [--dir <diretorio>] [--yes]"
            echo "  --dir, -d  Diretório de instalação (padrão: ${DEFAULT_INSTALL_DIR})"
            echo "  --yes, -y  Não perguntar interativamente (usa padrão ou instalação existente)"
            exit 0
            ;;
        *)
            echo "Opção desconhecida: $1" >&2
            exit 1
            ;;
    esac
done

echo "=========================================="
echo "  ATK Status — Instalador / Atualizador   "
echo "=========================================="

# Detect existing installation directory if already installed
DETECTED_DIR=""
if [[ -f "${AUTOSTART_DIR}/atk-status.desktop" ]]; then
    EXISTING_EXEC="$(grep -E '^Exec=' "${AUTOSTART_DIR}/atk-status.desktop" | head -n1 | sed 's/^Exec=//; s/"//g; s/ .*$//')"
    if [[ -n "$EXISTING_EXEC" && -f "$EXISTING_EXEC" ]]; then
        DETECTED_DIR="$(dirname "$EXISTING_EXEC")"
    fi
elif [[ -f "/opt/atk-status/atk-status" ]]; then
    DETECTED_DIR="/opt/atk-status"
elif [[ -f "${HOME}/.local/bin/atk-status" ]]; then
    DETECTED_DIR="${HOME}/.local/bin"
fi

SUGGESTED_DIR="${DETECTED_DIR:-$DEFAULT_INSTALL_DIR}"

if [[ -z "$INSTALL_DIR" ]]; then
    if [[ "$NON_INTERACTIVE" -eq 0 && -r /dev/tty ]]; then
        if [[ -n "$DETECTED_DIR" ]]; then
            echo "Instalação existente detectada em: ${DETECTED_DIR}"
        fi
        printf "Diretório de instalação [%s] (ex: %s ou ~/.local/bin): " "$SUGGESTED_DIR" "$DEFAULT_INSTALL_DIR" > /dev/tty
        IFS= read -r USER_DIR < /dev/tty || USER_DIR=""
        INSTALL_DIR="${USER_DIR:-$SUGGESTED_DIR}"
    else
        INSTALL_DIR="$SUGGESTED_DIR"
    fi
fi

# Expand leading tilde
INSTALL_DIR="${INSTALL_DIR/#\~/$HOME}"
BIN_PATH="${INSTALL_DIR}/atk-status"

echo "==> Instalando/atualizando em: ${INSTALL_DIR}"

# 1. Preparar binário temporário (local ou GitHub Releases)
TMP_BIN="$(mktemp /tmp/atk-status-XXXXXX)"
trap 'rm -f "$TMP_BIN"' EXIT

if [[ -f "./target/release/atk-status" ]]; then
    echo "==> Usando binário local compilado (./target/release/atk-status)"
    cp "./target/release/atk-status" "$TMP_BIN"
else
    URL="https://github.com/${REPO}/releases/latest/download/atk-status-linux-x86_64"
    echo "==> Baixando última release de ${URL}..."
    if command -v curl >/dev/null 2>&1; then
        curl -fL --progress-bar "$URL" -o "$TMP_BIN"
    elif command -v wget >/dev/null 2>&1; then
        wget -q --show-progress "$URL" -O "$TMP_BIN"
    else
        echo "Erro: curl ou wget é necessário para baixar o binário." >&2
        exit 1
    fi
fi

chmod +x "$TMP_BIN"

# 2. Encerrar instância antiga antes de substituir o executável
if pgrep -x atk-status >/dev/null 2>&1; then
    echo "==> Encerrando instância anterior do ATK Status..."
    pkill -x atk-status || true
    sleep 0.5
fi

# 3. Instalar no diretório escolhido (usando sudo somente se necessário)
NEED_SUDO=0
if [[ -d "$INSTALL_DIR" ]]; then
    [[ -w "$INSTALL_DIR" ]] || NEED_SUDO=1
else
    PARENT_DIR="$(dirname "$INSTALL_DIR")"
    while [[ ! -d "$PARENT_DIR" && "$PARENT_DIR" != "/" ]]; do
        PARENT_DIR="$(dirname "$PARENT_DIR")"
    done
    [[ -w "$PARENT_DIR" ]] || NEED_SUDO=1
fi

if [[ "$NEED_SUDO" -eq 1 ]]; then
    echo "==> Criando e instalando em ${INSTALL_DIR} (pode pedir senha sudo)..."
    sudo mkdir -p "$INSTALL_DIR"
    sudo install -m 0755 "$TMP_BIN" "$BIN_PATH"
    # Criar symlink em /usr/local/bin para facilitar execução via terminal
    if [[ "$INSTALL_DIR" != "/usr/local/bin" && -d "/usr/local/bin" ]]; then
        sudo ln -sf "$BIN_PATH" /usr/local/bin/atk-status
    fi
else
    mkdir -p "$INSTALL_DIR"
    install -m 0755 "$TMP_BIN" "$BIN_PATH"
fi

# 4. Configurar regra udev para acesso sem root ao mouse/dongle (VID 0x373B)
if [[ ! -f "$UDEV_RULE" ]] || ! grep -q '373b' "$UDEV_RULE" 2>/dev/null; then
    echo "==> Configurando permissão udev para o mouse ATK (pode pedir senha sudo)..."
    printf '%s\n' "$UDEV_CONTENT" | sudo tee "$UDEV_RULE" >/dev/null
    sudo udevadm control --reload-rules
    sudo udevadm trigger
else
    echo "==> Regra udev já configurada em ${UDEV_RULE}."
fi

# 5. Criar atalhos no menu (Tray + Configurações) e Autostart no KDE/Desktop
mkdir -p "$AUTOSTART_DIR" "$APPS_DIR"

cat > "${APPS_DIR}/atk-status.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=ATK Status
Comment=Monitor de perfil, jogos e bateria para ATK A9 Ultra Max 2.0
Exec="${BIN_PATH}"
Icon=input-mouse
Terminal=false
Categories=Utility;HardwareSettings;
Actions=Settings;

[Desktop Action Settings]
Name=Configurações (Jogos, Perfis e Updates)
Exec="${BIN_PATH}" --settings
EOF

cat > "${APPS_DIR}/atk-status-settings.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=ATK Status — Configurações
Comment=Configurar perfis, cores, troca automática de jogos e atualizações
Exec="${BIN_PATH}" --settings
Icon=preferences-desktop-color
Terminal=false
Categories=Utility;Settings;HardwareSettings;
EOF

cat > "${AUTOSTART_DIR}/atk-status.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=ATK Status
Comment=Monitor de perfil, jogos e bateria para ATK A9 Ultra Max 2.0
Exec="${BIN_PATH}"
Icon=input-mouse
Terminal=false
Categories=Utility;HardwareSettings;
X-KDE-autostart-phase=2
X-GNOME-Autostart-enabled=true
EOF

# 6. Iniciar em segundo plano
nohup "$BIN_PATH" >/dev/null 2>&1 &
disown || true

echo ""
echo "✓ ATK Status instalado/atualizado e rodando na bandeja!"
echo "  Executável:    ${BIN_PATH}"
echo "  Configurações: ${BIN_PATH} --settings"
echo "  Autostart:     ${AUTOSTART_DIR}/atk-status.desktop"
echo "  Config TOML:   ${HOME}/.config/atk-status/config.toml"
