#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod battery;
mod config;
mod detector;
mod gui;
mod i18n;
mod icon;
mod platform;
mod protocol;
mod ui_shared;
mod updater;
mod worker;

#[cfg(target_os = "linux")]
mod tray_linux;

#[cfg(target_os = "windows")]
mod tray_windows;

use config::{AppConfig, ColorRgb, IconStyle};
use hidapi::HidApi;
use protocol::{AtkDevice, BatteryInfo, PendingEvents, ATK_VID};
use std::path::Path;

fn run_probe(config: &AppConfig) -> Result<(), String> {
    let api = HidApi::new().map_err(|e| format!("HidApi init error: {e}"))?;
    println!("Dispositivos HID 0x{ATK_VID:04X} encontrados:");
    for d in api.device_list().filter(|d| d.vendor_id() == ATK_VID) {
        println!(
            "  PID=0x{:04X} iface={} usage_page=0x{:04X} usage=0x{:04X} name={:?}",
            d.product_id(),
            d.interface_number(),
            d.usage_page(),
            d.usage(),
            d.product_string().unwrap_or("")
        );
    }

    let dev = AtkDevice::open(&api, &config.custom_pids)
        .ok_or_else(|| "Nenhum mouse/dongle ATK compatível encontrado.".to_string())?;
    println!(
        "\nConectado: {} (PID=0x{:04X}, modo={})",
        dev.product_name,
        dev.pid,
        dev.connection_mode.label()
    );

    let mut pending = PendingEvents::default();
    let online = dev.query_online(&mut pending)?;
    println!("Online: {online}");

    if online {
        let profile = dev.query_current_profile(&mut pending)?;
        let color = config.profile_color(profile).to_hex();
        println!(
            "Perfil ativo: {} ({}, cor={color})",
            profile + 1,
            config.profile_name(profile)
        );

        let bat = dev.query_battery(&mut pending)?;
        println!(
            "Bateria: {}% (carregando={}, {} mV)",
            bat.level, bat.charging, bat.voltage_mv
        );
    } else {
        println!("Mouse em repouso (sleep). Mova o mouse e tente novamente.");
    }

    let procs = detector::list_running_processes();
    let games: Vec<&str> = procs
        .iter()
        .filter(|p| p.is_auto_game)
        .map(|p| p.name.as_str())
        .collect();
    println!(
        "\nProcessos escaneados: {} (jogos auto-detectados: {:?})",
        procs.len(),
        games
    );
    if let Some(m) = detector::evaluate_rules(config, &procs) {
        println!(
            "Regra ativa: {} -> Perfil {} (custom={})",
            m.display_name,
            m.target_profile + 1,
            m.is_custom_rule
        );
    } else {
        println!(
            "Nenhuma regra/jogo ativo -> Perfil Desktop ({})",
            config.desktop_profile + 1
        );
    }

    Ok(())
}

fn render_previews(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir: {e}"))?;
    let cases = [
        (
            "mouse_p1_blue_85.png",
            IconStyle::MouseRing,
            ColorRgb::new(59, 130, 246),
            '1',
            true,
            false,
            Some(BatteryInfo {
                level: 85,
                charging: false,
                voltage_mv: 4060,
            }),
        ),
        (
            "mouse_p2_red_35.png",
            IconStyle::MouseRing,
            ColorRgb::new(239, 68, 68),
            '2',
            true,
            false,
            Some(BatteryInfo {
                level: 35,
                charging: false,
                voltage_mv: 3780,
            }),
        ),
        (
            "mouse_p3_green_charging.png",
            IconStyle::MouseRing,
            ColorRgb::new(16, 185, 129),
            '3',
            true,
            false,
            Some(BatteryInfo {
                level: 68,
                charging: true,
                voltage_mv: 4120,
            }),
        ),
        (
            "mouse_p4_purple_low.png",
            IconStyle::MouseRing,
            ColorRgb::new(168, 85, 247),
            '4',
            true,
            false,
            Some(BatteryInfo {
                level: 14,
                charging: false,
                voltage_mv: 3560,
            }),
        ),
        (
            "mouse_sleep.png",
            IconStyle::MouseRing,
            ColorRgb::new(59, 130, 246),
            '1',
            true,
            true,
            Some(BatteryInfo {
                level: 72,
                charging: false,
                voltage_mv: 3980,
            }),
        ),
        (
            "minimal_p1_blue_85.png",
            IconStyle::MinimalBadge,
            ColorRgb::new(59, 130, 246),
            '1',
            true,
            false,
            Some(BatteryInfo {
                level: 85,
                charging: false,
                voltage_mv: 4060,
            }),
        ),
    ];

    for (name, style, color, glyph, connected, dimmed, bat) in cases {
        let png = icon::render_tray_png(style, color, glyph, connected, dimmed, bat, true, 128)?;
        std::fs::write(dir.join(name), png).map_err(|e| format!("write {name}: {e}"))?;
    }
    println!("Previews gerados em {}", dir.display());
    Ok(())
}

fn render_app_ico(out_path: &Path) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
    }
    let ico = icon::render_tray_ico(
        IconStyle::MouseRing,
        ColorRgb::new(59, 130, 246),
        '1',
        true,
        false,
        Some(BatteryInfo {
            level: 90,
            charging: false,
            voltage_mv: 4100,
        }),
        true,
        &[16, 24, 32, 48, 64, 128, 256],
    )?;
    std::fs::write(out_path, ico).map_err(|e| format!("write ico: {e}"))?;
    println!("ICO gerado em {}", out_path.display());
    Ok(())
}

#[cfg(target_os = "windows")]
fn attach_parent_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() {
    let config = AppConfig::load();
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--settings") {
        let initial_tab = args
            .iter()
            .position(|a| a == "--tab")
            .and_then(|i| args.get(i + 1))
            .map(|s| s.as_str());
        if let Err(e) = gui::run_settings_gui(config, initial_tab) {
            eprintln!("[atk-status] {e}");
            std::process::exit(1);
        }
        return;
    }

    if args.iter().any(|a| a == "--probe") {
        #[cfg(target_os = "windows")]
        attach_parent_console();
        if let Err(e) = run_probe(&config) {
            eprintln!("Erro: {e}");
            std::process::exit(1);
        }
        return;
    }

    if args.iter().any(|a| a == "--battery-stats") {
        #[cfg(target_os = "windows")]
        attach_parent_console();
        let (storage, samples) = battery::load_samples(&config);
        let stats = battery::compute_battery_stats(
            &samples,
            battery::unix_now(),
            battery::local_utc_offset_secs(),
        );
        println!(
            "Armazenamento: {} ({})",
            storage.active_path.display(),
            storage.status_label(config.lang())
        );
        println!("Amostras: {}", stats.total_samples);
        if let Some(lvl) = stats.current_level {
            println!("Bateria atual: {lvl}% (carregando={})", stats.is_charging);
        }
        println!(
            "Tempo ativo total: {} (Linux: {}, Windows: {})",
            battery::format_duration_hm(stats.total_active_secs),
            battery::format_duration_hm(stats.total_linux_secs),
            battery::format_duration_hm(stats.total_windows_secs)
        );
        if let Some(rate) = stats.drain_per_hour_active {
            println!("Consumo estimado: {rate:.2}%/h");
        }
        if let Some(rem) = stats.est_remaining_hours {
            println!("Autonomia restante: {}", battery::format_hours_estimate(rem));
        }
        return;
    }

    if args.iter().any(|a| a == "--check-update") {
        #[cfg(target_os = "windows")]
        attach_parent_console();
        match updater::check_for_update() {
            Ok(Some(info)) => println!("Atualização disponível: v{} ({})", info.version, info.asset_name),
            Ok(None) => println!("ATK Status v{} já está atualizado.", updater::CURRENT_VERSION),
            Err(e) => {
                eprintln!("Erro: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--render-ico") {
        #[cfg(target_os = "windows")]
        attach_parent_console();
        let out = args
            .get(pos + 1)
            .map(Path::new)
            .unwrap_or_else(|| Path::new("atk-status.ico"));
        if let Err(e) = render_app_ico(out) {
            eprintln!("Erro: {e}");
            std::process::exit(1);
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--render-preview") {
        #[cfg(target_os = "windows")]
        attach_parent_console();
        let dir = args
            .get(pos + 1)
            .map(Path::new)
            .unwrap_or_else(|| Path::new("."));
        if let Err(e) = render_previews(dir) {
            eprintln!("Erro: {e}");
            std::process::exit(1);
        }
        return;
    }

    #[cfg(target_os = "linux")]
    {
        if let Err(e) = tray_linux::run(config) {
            eprintln!("[atk-status] {e}");
            std::process::exit(1);
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Err(e) = tray_windows::run(config) {
            eprintln!("[atk-status] {e}");
            std::process::exit(1);
        }
    }
}
