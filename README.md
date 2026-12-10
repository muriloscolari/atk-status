# ATK Status

Monitor leve e nativo de bandeja (systray) em **Rust** para o mouse **ATK A9 Ultra Max 2.0** (e receptor **8K Nano Dongle-L**) via protocolo HID **COMPX**, com suporte a **Linux (KDE Plasma / StatusNotifierItem)** e **Windows**.

## Instalação rápida no Linux

Rode apenas este comando no terminal — ele baixa o binário, configura a permissão USB (`udev`), ativa o início automático e já abre o ícone na bandeja:

```bash
curl -fsSL https://raw.githubusercontent.com/muriloscolari/atk-status/main/install.sh | bash
```

## Windows

Baixe o arquivo `atk-status-windows-x86_64.exe` na aba [Releases](https://github.com/muriloscolari/atk-status/releases/latest) e execute diretamente (você pode ativar **Iniciar com o Windows** pelo próprio menu do ícone).

## Recursos

- **Ícones vetoriais multi-DPI** (`resvg` + `tiny-skia`) em dois estilos:
  - *Mouse ATK + Anel de Bateria* (silhueta na cor do perfil ativo + anel circular de bateria + badge de perfil / carregamento / sleep)
  - *Badge Minimalista*
- **Cores e nomes por perfil:** 9 cores predefinidas com swatches no menu + seletor de cor personalizado nativo (`kdialog` no KDE / `ChooseColorW` no Windows) + edição via `config.toml`.
- **Integração nativa com KDE Plasma:** `StatusNotifierItem` via D-Bus (`ksni`), ícones Breeze, OSD nativo ao trocar de perfil, alerta de bateria baixa e autostart.
- **Conexão cabeada e sem fio (2.4G):** detecta automaticamente o dongle `0x373B:0x11FE` e os modos cabeadas/tri-mode (`0x11DD`, `0x11F2`, `0x126F`, `0x1270`), evitando conflito com outros dispositivos `0x373B`.
- **Levíssimo:** ~6–7 MB de RAM e próximo de 0% de CPU em idle.

## Compilação manual (opcional)

```bash
# Linux
cargo build --release

# Windows (cross-compile via mingw-w64)
cargo build --release --target x86_64-pc-windows-gnu
```
