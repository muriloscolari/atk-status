use crate::config::{AppConfig, ColorRgb};
use crate::i18n::{tr, Lang};
#[cfg(target_os = "windows")]
use crate::icon::{render_tray_ico, render_tray_rgba};
#[cfg(target_os = "linux")]
use crate::protocol::BatteryInfo;
use crate::protocol::MouseState;
use std::process::Command;

pub fn active_profile_visual(config: &AppConfig, state: &MouseState) -> (ColorRgb, char, bool) {
    if !state.connected {
        return (ColorRgb::new(100, 116, 139), '?', true);
    }
    let idx = state.profile.unwrap_or(0);
    let color = config.profile_color(idx);
    let glyph = char::from_digit((idx as u32) + 1, 10).unwrap_or('?');
    let dimmed = !state.online;
    (color, glyph, dimmed)
}

#[cfg(target_os = "windows")]
pub fn render_state_icon_rgba(config: &AppConfig, state: &MouseState, size: u32) -> Vec<u8> {
    let (color, glyph, dimmed) = active_profile_visual(config, state);
    render_tray_rgba(
        config.icon_style,
        color,
        glyph,
        state.connected,
        dimmed,
        state.battery,
        config.show_battery_ring,
        size,
    )
}

#[cfg(target_os = "windows")]
pub fn render_state_icon_ico(
    config: &AppConfig,
    state: &MouseState,
    sizes: &[u32],
) -> Result<Vec<u8>, String> {
    let (color, glyph, dimmed) = active_profile_visual(config, state);
    render_tray_ico(
        config.icon_style,
        color,
        glyph,
        state.connected,
        dimmed,
        state.battery,
        config.show_battery_ring,
        sizes,
    )
}

#[cfg(target_os = "linux")]
pub fn render_state_icon_argb32(config: &AppConfig, state: &MouseState, size: u32) -> Vec<u8> {
    let (color, glyph, dimmed) = active_profile_visual(config, state);
    crate::icon::render_tray_argb32(
        config.icon_style,
        color,
        glyph,
        state.connected,
        dimmed,
        state.battery,
        config.show_battery_ring,
        size,
    )
}

#[cfg(target_os = "linux")]
pub fn battery_breeze_icon(battery: Option<BatteryInfo>, connected: bool) -> &'static str {
    if !connected {
        return "battery-missing";
    }
    let Some(bat) = battery else {
        return "battery-missing";
    };
    if bat.charging {
        return match bat.level {
            95..=100 => "battery-full-charging",
            60..=94 => "battery-good-charging",
            25..=59 => "battery-low-charging",
            _ => "battery-caution-charging",
        };
    }
    match bat.level {
        90..=100 => "battery-full",
        50..=89 => "battery-good",
        21..=49 => "battery-low",
        _ => "battery-caution",
    }
}

pub fn format_tooltip(config: &AppConfig, state: &MouseState) -> (String, String) {
    let lang = config.lang();
    if !state.connected {
        return (
            "ATK A9 Ultra Max 2.0".into(),
            tr(lang, "Mouse / Dongle desconectado", "Mouse / Dongle disconnected").into(),
        );
    }

    let profile_text = match state.profile {
        Some(idx) => config.profile_name(idx),
        None => tr(lang, "Sincronizando perfil...", "Syncing profile...").into(),
    };

    let battery_text = match state.battery {
        Some(b) if b.charging => match lang {
            Lang::Pt => format!("Bateria: {}% • Carregando ({} mV)", b.level, b.voltage_mv),
            Lang::En => format!("Battery: {}% • Charging ({} mV)", b.level, b.voltage_mv),
        },
        Some(b) => match lang {
            Lang::Pt => format!("Bateria: {}% ({} mV)", b.level, b.voltage_mv),
            Lang::En => format!("Battery: {}% ({} mV)", b.level, b.voltage_mv),
        },
        None => tr(lang, "Bateria: aguardando leitura", "Battery: waiting for reading").into(),
    };

    let mode_text = if state.online {
        state
            .connection_mode
            .map(|m| m.label_for(lang))
            .unwrap_or_else(|| tr(lang, "Conectado", "Connected"))
    } else {
        tr(lang, "Em repouso (Sleep)", "Sleeping")
    };

    let title = format!("ATK A9 Ultra Max 2.0 — {profile_text}");
    let auto_line = match &state.active_auto_app {
        Some(app) => format!("\n{}: {app}", tr(lang, "Modo auto", "Auto mode")),
        None => String::new(),
    };
    let conn_label = tr(lang, "Conexão", "Connection");
    let desc = format!("{battery_text}\n{conn_label}: {mode_text}{auto_line}");
    (title, desc)
}

pub fn format_device_header(state: &MouseState, lang: Lang) -> String {
    if !state.connected {
        return format!(
            "ATK A9 Ultra Max 2.0 • {}",
            tr(lang, "Desconectado", "Disconnected")
        );
    }
    let mode = if state.online {
        state
            .connection_mode
            .map(|m| m.label_for(lang))
            .unwrap_or_else(|| tr(lang, "Conectado", "Connected"))
    } else {
        tr(lang, "Em repouso (Sleep)", "Sleeping")
    };
    format!("ATK A9 Ultra Max 2.0 • {mode}")
}

pub fn format_battery_row(state: &MouseState, lang: Lang) -> String {
    if !state.connected {
        return tr(lang, "Bateria: indisponível", "Battery: unavailable").into();
    }
    match state.battery {
        Some(b) if b.charging => match lang {
            Lang::Pt => format!("Bateria: {}% — Carregando ({} mV)", b.level, b.voltage_mv),
            Lang::En => format!("Battery: {}% — Charging ({} mV)", b.level, b.voltage_mv),
        },
        Some(b) => match lang {
            Lang::Pt => format!("Bateria: {}% ({} mV)", b.level, b.voltage_mv),
            Lang::En => format!("Battery: {}% ({} mV)", b.level, b.voltage_mv),
        },
        None if !state.online => tr(
            lang,
            "Bateria: mova o mouse para acordar",
            "Battery: move mouse to wake",
        )
        .into(),
        None => tr(lang, "Bateria: lendo...", "Battery: reading...").into(),
    }
}

#[cfg(target_os = "linux")]
pub fn format_osd_text(config: &AppConfig, state: &MouseState) -> String {
    let prof = state
        .profile
        .map(|i| config.profile_name(i))
        .unwrap_or_else(|| "ATK A9".into());
    match state.battery {
        Some(b) if b.charging => format!("{prof}  •  {}% ⚡", b.level),
        Some(b) => format!("{prof}  •  {}%", b.level),
        None if !state.online => format!("{prof}  •  Sleep"),
        None => prof,
    }
}

pub fn open_config_folder() {
    let dir = AppConfig::config_dir();
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open").arg(&dir).spawn();
    #[cfg(target_os = "windows")]
    let _ = Command::new("explorer").arg(&dir).spawn();
}
