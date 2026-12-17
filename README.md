<div align="center">

# ATK Status

**Monitor nativo, ultraleve e multiplataforma em Rust para o mouse ATK A9 Ultra Max 2.0 (8K Nano Dongle-L)**

[![Versão](https://img.shields.io/github/v/release/muriloscolari/atk-status?style=flat-square&color=F07C38&label=Release)](https://github.com/muriloscolari/atk-status/releases/latest)
[![Plataformas](https://img.shields.io/badge/Plataformas-Linux%20%7C%20Windows-74AEF2?style=flat-square)](https://github.com/muriloscolari/atk-status/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-GPUI-161512?style=flat-square&logo=rust)](https://github.com/muriloscolari/atk-status)
[![Licença](https://img.shields.io/badge/Licen%C3%A7a-MIT-5CCB87?style=flat-square)](LICENSE)

<p>
  <strong>🇧🇷 Português</strong> &nbsp;|&nbsp;
  <a href="README.en.md"><img src="https://img.shields.io/badge/Read%20in%20English-EN-F07C38?style=flat-square" alt="Read in English" /></a>
</p>

</div>

---

O **ATK Status** é um utilitário nativo de bandeja (systray) escrito em **Rust** que se comunica diretamente via protocolo HID **COMPX** (sem navegador aberto, sem Electron e sem software oficial pesado) com o mouse **ATK A9 Ultra Max 2.0** — tanto no **modo sem fio (8K Nano Dongle-L)** quanto no **cabo USB**.

Ele foi projetado para rodar permanentemente em segundo plano consumindo **quase zero CPU e RAM**, sem roubar **nem 1 FPS** em jogos.

---

## Principais Recursos

### Troca automática de perfil (Desktop vs. Games)
- Defina um **Perfil para Desktop** e um **Perfil para Games**.
- **Detecção automática de jogos:** identifica títulos da Steam, Epic Games, Riot Games, Xbox/GOG/EA/Ubisoft, Lutris, Heroic, Wine/Proton e executáveis Unreal Engine.
- **Regras personalizadas:** escolha qualquer jogo ou programa aberto no momento (ou digite o nome do executável, ex.: `cs2.exe`, `blender`) e associe a um perfil específico.
- Mantém o perfil de jogos no `Alt+Tab` e restaura automaticamente o perfil de Desktop quando o jogo fecha.

### Rastreamento de bateria sincronizado entre Linux e Windows (Dual-Boot)
- Registra o nível de bateria, tempo ativo real (ignorando mouse em repouso ou PC desligado) e ciclos de carga no arquivo append-only `battery_history.jsonl`.
- **Sincronização automática em dual-boot:**
  - No **Windows**, grava em `%APPDATA%\atk-status\battery_history.jsonl`.
  - No **Linux**, detecta automaticamente partições Windows montadas (ex.: `/mnt/Windows/Users/<usuário>/AppData/Roaming/atk-status`) e lê/grava **no mesmo arquivo** sem precisar configurar nada.
  - Se a partição Windows estiver desmontada ou somente leitura, salva num espelho local e mescla automaticamente assim que voltar a ficar gravável.
  - Também permite definir manualmente qualquer pasta compartilhada (partição de dados, Syncthing, OneDrive, etc.).
- **Aba Bateria com estatísticas completas:**
  - Consumo estimado por hora em uso ativo (`%/h`).
  - Autonomia restante estimada e projeção para carga completa (100%).
  - Tempo total ativo e divisão **Linux vs. Windows**.
  - Gráfico de consumo por dia da semana (`Seg` – `Dom`) e histórico dos últimos 7 dias.
- **Impacto zero em jogos:** nos 99,9% dos ciclos do worker em segundo plano ocorre apenas uma comparação de inteiros em memória (zero alocações e zero I/O); grava apenas ~100 bytes a cada 2 minutos ou quando a bateria cai 1%. O motor de estatísticas nunca roda no tray — só abre na janela sob demanda.

### Interface de configurações nativa em GPUI (sob demanda)
- Construída em **GPUI** (`gpui` + `gpui-component`) com aceleração por GPU (Vulkan no Linux, Direct3D 11 no Windows) e design dark minimalista de instrumento (**Rim**).
- Abre como subprocesso separado (`--settings`) — ao fechar a janela, **100% da memória/VRAM da interface é liberada**.
- Permite personalizar nome e cor de cada perfil (paleta completa HSLA/Hex + presets), regras de jogos/apps, estatísticas de bateria, idioma e atualizações.

### Idioma automático (Português e Inglês)
- Detecta automaticamente o idioma do sistema operacional (via `LANG`/`LC_MESSAGES` no Linux e `GetUserDefaultUILanguage` no Windows).
- Também permite alternar manualmente entre **Auto**, **Português** e **English** na aba **Perfis → Bandeja e sistema**.

### Integração nativa Linux (KDE Plasma) e Windows
- **Ícones vetoriais multi-DPI** (`resvg` + `tiny-skia`) com 2 estilos: *Mouse ATK + Anel de Bateria* ou *Badge Minimalista*.
- **Linux / KDE Plasma:** `StatusNotifierItem` (`ksni`), ícones Breeze, OSD nativo do Plasma ao trocar de perfil, alerta de bateria baixa (`≤ 15%`), `kdialog` para cor/renomear e autostart XDG.
- **Windows 10 / 11:** menu da bandeja em Dark Mode nativo, ícones multi-DPI PNG-in-ICO sem artefatos de transparência, seletor de cor Win32 e início automático via Registro.

### Atualização automática (GitHub Releases)
- Verifica novas releases em segundo plano e baixa/instala automaticamente (atualização silenciosa via Inno Setup no Windows preservando sua pasta de instalação, e substituição atômica/pkexec no Linux).

---

## Instalação

### Windows (Recomendado — Instalador Setup)
1. Baixe **`ATK-Status-Setup.exe`** na página de [Releases](https://github.com/muriloscolari/atk-status/releases/latest).
2. Execute o instalador: instala por padrão em `C:\Program Files\ATK Status` (você pode escolher qualquer pasta), cria os atalhos no Menu Iniciar e permite ativar o início com o Windows.
3. Atualizações futuras são baixadas e instaladas automaticamente pelo aplicativo.

*(O executável portátil `atk-status-windows-x86_64.exe` também está disponível nas releases.)*

### Linux (Instalador / Atualizador automático)
Execute o comando abaixo no terminal — ele permite escolher a pasta de instalação (padrão `/opt/atk-status`, ou `~/.local/bin`), detecta instalações existentes para atualizar, configura a regra `udev` do mouse, cria os atalhos/autostart e inicia na bandeja:

```bash
curl -fsSL https://raw.githubusercontent.com/muriloscolari/atk-status/main/install.sh | bash
```

Para instalar sem perguntas em uma pasta específica:
```bash
curl -fsSL https://raw.githubusercontent.com/muriloscolari/atk-status/main/install.sh | bash -s -- --dir ~/.local/bin --yes
```

---

## Comandos de terminal (CLI)

```bash
atk-status                       # Inicia o ícone na bandeja
atk-status --settings            # Abre a janela de configurações (GPUI)
atk-status --settings --tab battery  # Abre direto na aba Bateria
atk-status --probe               # Diagnóstico do mouse/dongle e detecção de jogos
atk-status --battery-stats       # Exibe estatísticas de bateria sincronizadas no terminal
atk-status --check-update        # Verifica se há nova versão disponível no GitHub
```

---

## Versão Legada (`egui` — sem dependência de Vulkan)

Caso utilize uma máquina antiga ou VM no Linux sem suporte a Vulkan e prefira o binário mais compacto com a interface anterior em `egui`, o código-fonte e os binários compilados continuam disponíveis permanentemente:

- **Código-fonte:** branch [`legacy-egui`](https://github.com/muriloscolari/atk-status/tree/legacy-egui)
- **Download dos binários antigos (`v0.3.1`):** [Release v0.3.1 (egui)](https://github.com/muriloscolari/atk-status/releases/tag/v0.3.1) (`ATK-Status-Setup.exe`, `atk-status-windows-x86_64.exe` e `atk-status-linux-x86_64`)

---

## Compilando a partir do código-fonte

```bash
# Requer Rust stable atualizado (1.100+)
# Linux: instale libudev-dev, libhidapi-dev, libwayland-dev, libxkbcommon-dev, libfontconfig1-dev, libvulkan-dev
cargo build --release
```

Licenciado sob a licença [MIT](LICENSE).
