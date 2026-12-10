use crate::config::AppConfig;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningProcess {
    pub name: String,
    pub path: String,
    pub is_auto_game: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveAutoMatch {
    pub process_name: String,
    pub display_name: String,
    pub target_profile: u8,
    pub is_custom_rule: bool,
}

/// Processes that must NEVER be auto-detected as games (launchers, overlays, OS helpers, anti-cheat daemons).
const IGNORED_GAME_NAMES: &[&str] = &[
    "steam",
    "steam.exe",
    "steamwebhelper",
    "steamwebhelper.exe",
    "steamservice.exe",
    "steamerrorreporter.exe",
    "gameoverlayui",
    "gameoverlayui.exe",
    "fossilize_replay",
    "pressure-vessel-wrap",
    "pressure-vessel-adverb",
    "srt-bwrap",
    "bwrap",
    "reaper",
    "pv-adverb",
    "epicgameslauncher.exe",
    "epicwebhelper.exe",
    "eosoverlayrenderer-win64-shipping.exe",
    "eosoverlayrenderer-win32-shipping.exe",
    "battle.net.exe",
    "agent.exe",
    "eadesktop.exe",
    "eabackgroundservice.exe",
    "ealaunchhelper.exe",
    "origin.exe",
    "ubisoftconnect.exe",
    "upc.exe",
    "ubisoftgamelauncher.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "riotclientuxrender.exe",
    "riotclientcrashhandler.exe",
    "vgc.exe",
    "vgtray.exe",
    "galaxyclient.exe",
    "galaxyclientservice.exe",
    "playnite.desktopapp.exe",
    "lutris",
    "heroic",
    "bottles",
    "gamemoded",
    "wineserver",
    "wineboot.exe",
    "services.exe",
    "winedevice.exe",
    "plugplay.exe",
    "svchost.exe",
    "explorer.exe",
    "rpcss.exe",
    "tabtip.exe",
    "conhost.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "rundll32.exe",
    "msiexec.exe",
    "start.exe",
    "winecfg.exe",
    "crashpad_handler",
    "crashpad_handler.exe",
    "crashreporter.exe",
    "unitycrashhandler64.exe",
    "unitycrashhandler32.exe",
    "unrealcefsubprocess.exe",
    "easyanticheat_eos.exe",
    "easyanticheat.exe",
    "beservice.exe",
    "beclient_x64.exe",
    "wallpaper32.exe",
    "wallpaper64.exe",
    "ui32.exe",
    "losslessscaling.exe",
    "soundpad.exe",
    "obs64.exe",
    "obs",
    "discord",
    "discord.exe",
    "chrome",
    "chrome.exe",
    "chromium",
    "firefox",
    "firefox.exe",
    "msedge.exe",
    "brave",
    "brave.exe",
    "atk-status",
    "atk-status.exe",
    "minecraft-launcher",
    "minecraftlauncher.exe",
    "python",
    "python3",
    "bash",
    "sh",
    "zsh",
    "fish",
];

/// Non-game utility folders inside Steam/game directories.
const IGNORED_PATH_SEGMENTS: &[&str] = &[
    "steamworks shared",
    "steamlinuxruntime",
    "/proton",
    "\\proton",
    "wallpaper_engine",
    "lossless scaling",
    "soundpad",
    "controller companion",
    "obs studio",
    "blender",
    "aseprite",
    "riot client",
    "windows/system32",
    "windows\\system32",
    "windows/syswow64",
    "windows\\syswow64",
    "easyanticheat",
    "battleye",
];

/// Curated standalone game executable stems (lowercase, without `.exe`).
const KNOWN_GAME_STEMS: &[&str] = &[
    "cs2",
    "csgo",
    "dota2",
    "deadlock",
    "hl2",
    "hl2_linux",
    "tf_linux64",
    "tf_win64",
    "valorant",
    "valorant-win64-shipping",
    "league of legends",
    "r5apex",
    "r5apex_dx12",
    "fortniteclient-win64-shipping",
    "overwatch",
    "wow",
    "wowclassic",
    "diablo iv",
    "diablo iii64",
    "hearthstone",
    "eldenring",
    "darksoulsiii",
    "sekiro",
    "armoredcore6",
    "cyberpunk2077",
    "witcher3",
    "gta5",
    "gta5_enhanced",
    "gtav",
    "rdr2",
    "bg3",
    "bg3_dx11",
    "helldivers2",
    "tslgame",
    "cod",
    "modernwarfare",
    "blackops6",
    "bf2042",
    "bf1",
    "bfv",
    "rustclient",
    "destiny2",
    "warframe.x64",
    "warframe",
    "pathofexile",
    "pathofexile_x64",
    "pathofexilesteam",
    "pathofexile2",
    "genshinimpact",
    "starrail",
    "zenlesszonezero",
    "robloxplayerbeta",
    "rocketleague",
    "rainbowsix",
    "rainbowsix_vulkan",
    "rainbowsix_dx11",
    "palworld-win64-shipping",
    "marvel-win64-shipping",
    "escapefromtarkov",
    "forzahorizon5",
    "f1_24",
    "f1_25",
    "fc24",
    "fc25",
    "osu!",
    "factorio",
    "satisfactory",
    "terraria",
    "stardew valley",
    "stardewvalley",
    "hades",
    "hades2",
    "hollow_knight",
    "celeste",
    "balatro",
    "vampiresurvivors",
    "subnautica",
    "valheim",
    "dayz_x64",
    "arma3_x64",
    "squadgame",
    "huntgame",
    "deadbydaylight-win64-shipping",
    "thefinals",
    "discovery",
    "arcraiders",
    "minecraft",
];

/// Game library path indicators (lowercase, normalized to forward slashes).
const GAME_LIBRARY_PATHS: &[&str] = &[
    "/steamapps/common/",
    "/epic games/",
    "/riot games/",
    "/xboxgames/",
    "/gog games/",
    "/gog galaxy/games/",
    "/ubisoft game launcher/games/",
    "/ea games/",
    "/origin games/",
    "/heroic/games/",
    "/lutris/",
];

pub fn normalize_proc_name(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

pub fn proc_stem(name: &str) -> String {
    let lower = normalize_proc_name(name);
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

pub fn process_matches_rule(proc_name: &str, rule_name: &str) -> bool {
    let p_full = normalize_proc_name(proc_name);
    let r_full = normalize_proc_name(rule_name);
    if r_full.is_empty() {
        return false;
    }
    if p_full == r_full {
        return true;
    }
    proc_stem(&p_full) == proc_stem(&r_full)
}

pub fn is_auto_detected_game(name: &str, path: &str) -> bool {
    let lower_name = normalize_proc_name(name);
    let stem = proc_stem(&lower_name);
    if lower_name.is_empty()
        || IGNORED_GAME_NAMES.contains(&lower_name.as_str())
        || IGNORED_GAME_NAMES.contains(&stem.as_str())
    {
        return false;
    }

    let norm_path = path.replace('\\', "/").to_ascii_lowercase();
    if IGNORED_PATH_SEGMENTS
        .iter()
        .any(|seg| norm_path.contains(&seg.replace('\\', "/")))
    {
        return false;
    }

    // Unreal Engine shipping executables
    if stem.ends_with("-win64-shipping")
        || stem.ends_with("-win32-shipping")
        || stem.ends_with("-linux-shipping")
    {
        return true;
    }

    // Known standalone games
    if KNOWN_GAME_STEMS.contains(&stem.as_str()) {
        return true;
    }

    // Known game library installation paths
    if GAME_LIBRARY_PATHS.iter().any(|p| norm_path.contains(p)) {
        // Ignore obvious crash handlers / redistributables / updaters inside game folders
        if lower_name.contains("crash")
            || lower_name.contains("updater")
            || lower_name.contains("launcher")
            || lower_name.contains("redist")
            || lower_name.contains("vcredist")
            || lower_name.contains("dxsetup")
            || lower_name.contains("uninstall")
            || lower_name.contains("helper")
            || lower_name.contains("anticheat")
        {
            return false;
        }
        return true;
    }

    // Minecraft running under Java
    if (stem == "java" || stem == "javaw")
        && (norm_path.contains("minecraft") || norm_path.contains("prismlauncher"))
    {
        return true;
    }

    false
}

pub fn evaluate_rules(config: &AppConfig, processes: &[RunningProcess]) -> Option<ActiveAutoMatch> {
    if !config.auto_switch_enabled {
        return None;
    }

    // 1. User-defined custom rules take highest priority (in declaration order)
    for rule in &config.app_rules {
        if !rule.enabled || rule.process_name.trim().is_empty() {
            continue;
        }
        if let Some(proc) = processes
            .iter()
            .find(|p| process_matches_rule(&p.name, &rule.process_name))
        {
            let target_profile = rule.profile.unwrap_or(config.game_profile);
            let display = if rule.display_name.trim().is_empty() {
                proc.name.clone()
            } else {
                rule.display_name.clone()
            };
            return Some(ActiveAutoMatch {
                process_name: proc.name.clone(),
                display_name: display,
                target_profile,
                is_custom_rule: true,
            });
        }
    }

    // 2. Automatic game detection
    if config.auto_detect_games {
        for proc in processes {
            if !proc.is_auto_game {
                continue;
            }
            let ignored = config
                .ignored_processes
                .iter()
                .any(|ign| process_matches_rule(&proc.name, ign));
            if ignored {
                continue;
            }
            return Some(ActiveAutoMatch {
                process_name: proc.name.clone(),
                display_name: proc.name.clone(),
                target_profile: config.game_profile,
                is_custom_rule: false,
            });
        }
    }

    None
}

/// Returns a deduplicated list of currently running user-space processes.
pub fn list_running_processes() -> Vec<RunningProcess> {
    let raw = list_raw_processes();
    let mut map: HashMap<String, RunningProcess> = HashMap::new();
    for p in raw {
        let key = normalize_proc_name(&p.name);
        if key.is_empty() {
            continue;
        }
        match map.get_mut(&key) {
            Some(existing) => {
                if !existing.is_auto_game && p.is_auto_game {
                    *existing = p;
                } else if existing.path.is_empty() && !p.path.is_empty() {
                    existing.path = p.path;
                }
            }
            None => {
                map.insert(key, p);
            }
        }
    }
    let mut out: Vec<RunningProcess> = map.into_values().collect();
    out.sort_by(|a, b| {
        b.is_auto_game
            .cmp(&a.is_auto_game)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    out
}

/// Filters noisy low-level OS daemons out of the "Add running app" picker list in the GUI.
pub fn is_noisy_system_process(name: &str) -> bool {
    let lower = normalize_proc_name(name);
    const NOISY: &[&str] = &[
        "systemd",
        "dbus-daemon",
        "dbus-broker",
        "dbus-broker-launch",
        "pipewire",
        "pipewire-pulse",
        "wireplumber",
        "kwin_wayland",
        "kwin_x11",
        "plasmashell",
        "kded6",
        "kded5",
        "ksmserver",
        "kwalletd6",
        "kglobalacceld",
        "xdg-desktop-portal",
        "xdg-desktop-portal-kde",
        "xdg-document-portal",
        "xdg-permission-store",
        "at-spi-bus-launcher",
        "at-spi2-registryd",
        "gvfsd",
        "polkitd",
        "udisksd",
        "upowerd",
        "rtkit-daemon",
        "networkmanager",
        "wpa_supplicant",
        "bluetoothd",
        "avahi-daemon",
        "cupsd",
        "sshd",
        "agetty",
        "login",
        "sddm",
        "sddm-helper",
        "svchost.exe",
        "csrss.exe",
        "wininit.exe",
        "winlogon.exe",
        "services.exe",
        "lsass.exe",
        "smss.exe",
        "dwm.exe",
        "fontdrvhost.exe",
        "sihost.exe",
        "taskhostw.exe",
        "runtimebroker.exe",
        "searchhost.exe",
        "startmenuexperiencehost.exe",
        "ctfmon.exe",
        "dllhost.exe",
        "conhost.exe",
        "audiodg.exe",
        "spoolsv.exe",
        "registry",
        "system",
        "idle",
        "memory compression",
        "atk-status",
        "atk-status.exe",
    ];
    NOISY.contains(&lower.as_str())
        || lower.starts_with("kworker")
        || lower.starts_with("ksoftirqd")
        || lower.starts_with("systemd-")
        || lower.starts_with("xdg-")
        || lower.starts_with("gvfs")
        || lower.starts_with("baloo")
}

// ============================================================================
// Linux `/proc` process scanner (zero external dependencies)
// ============================================================================

#[cfg(target_os = "linux")]
fn list_raw_processes() -> Vec<RunningProcess> {
    use std::fs;
    use std::path::Path;

    let mut out = Vec::with_capacity(128);
    let Ok(entries) = fs::read_dir("/proc") else {
        return out;
    };

    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(pid_str) = fname.to_str() else {
            continue;
        };
        if !pid_str.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let proc_dir = entry.path();

        // Skip kernel threads (empty cmdline)
        let Ok(cmdline_bytes) = fs::read(proc_dir.join("cmdline")) else {
            continue;
        };
        if cmdline_bytes.is_empty() {
            continue;
        }

        let args: Vec<&str> = cmdline_bytes
            .split(|&b| b == 0)
            .filter(|s| !s.is_empty())
            .filter_map(|s| std::str::from_utf8(s).ok())
            .collect();
        if args.is_empty() {
            continue;
        }

        let exe_path = fs::read_link(proc_dir.join("exe"))
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        // Check if Wine/Proton launched a Windows `.exe` in argv
        let wine_exe_arg = args.iter().find(|a| {
            let low = a.to_ascii_lowercase();
            low.ends_with(".exe")
                && !low.ends_with("wine-preloader")
                && !low.ends_with("wine64-preloader")
        });

        let (name, path) = if let Some(w_arg) = wine_exe_arg {
            let basename = w_arg
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(w_arg)
                .to_string();
            (basename, (*w_arg).to_string())
        } else if !exe_path.is_empty() {
            let basename = Path::new(&exe_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            // For Java (Minecraft), include full cmdline in path check
            let full_context = if basename == "java" {
                args.join(" ")
            } else {
                exe_path.clone()
            };
            (basename, full_context)
        } else {
            let comm = fs::read_to_string(proc_dir.join("comm"))
                .unwrap_or_default()
                .trim()
                .to_string();
            (comm, args[0].to_string())
        };

        if name.is_empty() {
            continue;
        }

        let is_auto_game = is_auto_detected_game(&name, &path);
        out.push(RunningProcess {
            name,
            path,
            is_auto_game,
        });
    }

    out
}

// ============================================================================
// Windows ToolHelp32 process scanner (zero external dependencies)
// ============================================================================

#[cfg(target_os = "windows")]
fn list_raw_processes() -> Vec<RunningProcess> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let mut out = Vec::with_capacity(128);
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return out;
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);

                let mut path = String::new();
                let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                if !hproc.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut buf_len = buf.len() as u32;
                    if QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut buf_len) != 0 {
                        path = String::from_utf16_lossy(&buf[..buf_len as usize]);
                    }
                    CloseHandle(hproc);
                }

                if !name.is_empty() {
                    let is_auto_game = is_auto_detected_game(&name, &path);
                    out.push(RunningProcess {
                        name,
                        path,
                        is_auto_game,
                    });
                }

                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppRule;

    #[test]
    fn detects_steam_and_unreal_games_but_ignores_launchers() {
        assert!(is_auto_detected_game(
            "cs2.exe",
            r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe"
        ));
        assert!(is_auto_detected_game(
            "MyGame-Win64-Shipping.exe",
            r"D:\Games\MyGame\Binaries\Win64\MyGame-Win64-Shipping.exe"
        ));
        assert!(!is_auto_detected_game(
            "steamwebhelper.exe",
            r"C:\Program Files (x86)\Steam\bin\cef\steamwebhelper.exe"
        ));
        assert!(!is_auto_detected_game(
            "RiotClientServices.exe",
            r"C:\Riot Games\Riot Client\RiotClientServices.exe"
        ));
        assert!(!is_auto_detected_game(
            "wallpaper64.exe",
            r"C:\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe"
        ));
    }

    #[test]
    fn custom_rule_overrides_auto_detection() {
        let mut cfg = AppConfig::default();
        cfg.desktop_profile = 0;
        cfg.game_profile = 1;
        cfg.app_rules.push(AppRule {
            process_name: "blender".into(),
            display_name: "Blender".into(),
            profile: Some(2),
            enabled: true,
        });

        let procs = vec![
            RunningProcess {
                name: "blender".into(),
                path: "/usr/bin/blender".into(),
                is_auto_game: false,
            },
            RunningProcess {
                name: "cs2".into(),
                path: "/home/u/.steam/steamapps/common/cs2/cs2".into(),
                is_auto_game: true,
            },
        ];

        let m = evaluate_rules(&cfg, &procs).unwrap();
        assert_eq!(m.target_profile, 2);
        assert!(m.is_custom_rule);
    }
}
