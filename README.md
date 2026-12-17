# ATK Status

Monitor nativo e ultraleve de bandeja (systray) em **Rust** para o mouse **ATK A9 Ultra Max 2.0** (e receptor **8K Nano Dongle-L**) via protocolo HID **COMPX**, com suporte a **Linux (KDE Plasma / StatusNotifierItem)** e **Windows**, troca automática de perfil para jogos/aplicativos, interface de configuração sob demanda e auto-update via GitHub Releases.

## Instalação

### Windows (Recomendado — Instalador Setup)
1. Baixe **`ATK-Status-Setup.exe`** na aba [Releases](https://github.com/muriloscolari/atk-status/releases/latest).
2. Execute o instalador: instala por padrão em `C:\Program Files\ATK Status` (você pode escolher outra pasta), cria atalhos no Menu Iniciar e permite ativar o início com o Windows.
3. Atualizações futuras são baixadas e instaladas automaticamente pelo próprio aplicativo (ou reexecutando o Setup).

*(Também disponibilizamos o executável portátil `atk-status-windows-x86_64.exe` nas releases.)*

### Linux (Instalador / Atualizador automático)
Rode o comando abaixo — ele permite escolher a pasta de instalação (padrão `/opt/atk-status`, ou `~/.local/bin`), detecta instalações existentes para atualizar, configura a regra `udev`, cria os atalhos/autostart no KDE e inicia na bandeja:

```bash
curl -fsSL https://raw.githubusercontent.com/muriloscolari/atk-status/main/install.sh | bash
```

*(Para instalar sem perguntas em uma pasta específica: `curl -fsSL ... | bash -s -- --dir ~/.local/bin --yes`)*

## Recursos

- **Troca automática entre "Perfil para Games" e "Perfil para Desktop":**
  - Detecta jogos automaticamente (Steam, Epic Games, Riot, Xbox/GOG/EA/Ubisoft, Lutris, Heroic, Wine/Proton, Unreal Engine e títulos populares).
  - Mantém o perfil de jogos no Alt+Tab e volta automaticamente para o **Perfil para Desktop** ao fechar o jogo.
  - Permite adicionar **qualquer jogo ou programa aberto no sistema** (ou digitar o nome do executável) com um perfil específico dedicado (ex.: Perfil 3 para Blender, Perfil 2 para CS2).
- **GUI de configurações nativa em GPUI (`--settings`):**
  - Construída em **GPUI** (`gpui` + `gpui-component`) com aceleração por GPU (Vulkan no Linux, Direct3D 11 no Windows), tipografia nativa e tema dark moderno.
  - Abre como subprocesso apenas quando solicitada — **0 MB extras de RAM** no processo da bandeja em idle.
  - Edite perfis, cores (paleta completa HSLA/Hex + presets), regras de jogos/programas abertos no momento e atualizações em tempo real.
- **Auto-update integrado (GitHub Releases):**
  - Verifica e instala automaticamente novas versões lançadas no GitHub (configurável na GUI ou menu da tray).
- **Ícones vetoriais multi-DPI** (`resvg` + `tiny-skia`):
  - *Mouse ATK + Anel de Bateria* ou *Badge Minimalista*, com renderização nativa `StatusNotifierItem` no KDE e dark mode + PNG-in-ICO no Windows.
- **Levíssimo:** ~8–9 MB de RAM e ~0% de CPU em idle.

## Versão Legada (egui — sem dependência de Vulkan)

Se você preferir o binário mais compacto com a interface antiga em `egui` (útil em máquinas/VMs sem driver Vulkan no Linux), o código-fonte e os binários compilados continuam disponíveis permanentemente:

- **Código-fonte:** branch [`legacy-egui`](https://github.com/muriloscolari/atk-status/tree/legacy-egui)
- **Download dos binários antigos (`v0.3.1`):** [Release v0.3.1 (egui)](https://github.com/muriloscolari/atk-status/releases/tag/v0.3.1) (`ATK-Status-Setup.exe`, `atk-status-windows-x86_64.exe` e `atk-status-linux-x86_64`)

## Comandos úteis

```bash
atk-status                 # Inicia o ícone na bandeja
atk-status --settings      # Abre a janela de configurações
atk-status --probe         # Diagnóstico do mouse/dongle e detecção de jogos
atk-status --check-update  # Verifica se há nova versão no GitHub
```
