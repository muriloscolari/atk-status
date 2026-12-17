use crate::i18n::{Lang, LanguagePreference};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorRgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl ColorRgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        Self {
            r: (self.r as f32 * inv + other.r as f32 * t).round() as u8,
            g: (self.g as f32 * inv + other.g as f32 * t).round() as u8,
            b: (self.b as f32 * inv + other.b as f32 * t).round() as u8,
        }
    }

    pub fn lighten(self, amount: f32) -> Self {
        self.mix(Self::new(255, 255, 255), amount)
    }

    pub fn darken(self, amount: f32) -> Self {
        self.mix(Self::new(12, 16, 24), amount)
    }
}

pub const PRESET_COLORS: &[(&str, &str)] = &[
    ("Azul Elétrico", "#3B82F6"),
    ("Vermelho Crimson", "#EF4444"),
    ("Verde Esmeralda", "#10B981"),
    ("Roxo Neon", "#A855F7"),
    ("Ciano", "#06B6D4"),
    ("Laranja", "#F97316"),
    ("Âmbar", "#F59E0B"),
    ("Rosa", "#EC4899"),
    ("Branco Gelo", "#F1F5F9"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IconStyle {
    #[default]
    MouseRing,
    MinimalBadge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileConfig {
    pub name: String,
    pub color: String,
}

/// Custom rule binding a running process/executable name to a specific mouse profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRule {
    /// Executable or process name matched case-insensitively (e.g. `cs2.exe`, `blender`, `valorant`).
    pub process_name: String,
    /// Optional friendly label shown in UI.
    #[serde(default)]
    pub display_name: String,
    /// Target profile index (`None` = use global `game_profile`, `Some(idx)` = specific profile).
    #[serde(default)]
    pub profile: Option<u8>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub battery_poll_secs: u64,
    pub icon_style: IconStyle,
    pub show_battery_ring: bool,
    pub show_osd: bool,
    pub low_battery_notify: bool,
    pub auto_update: bool,
    pub auto_switch_enabled: bool,
    pub auto_detect_games: bool,
    /// Default profile index restored when no games/rules are running (0 = Perfil 1).
    pub desktop_profile: u8,
    /// Default profile index activated when an auto-detected game is running (1 = Perfil 2).
    pub game_profile: u8,
    pub app_rules: Vec<AppRule>,
    pub ignored_processes: Vec<String>,
    pub custom_pids: Vec<u16>,
    /// Optional custom path (file or directory) for shared Linux/Windows `battery_history.jsonl`.
    #[serde(default)]
    pub battery_sync_path: Option<String>,
    /// UI language preference (`auto`, `pt`, `en`).
    #[serde(default)]
    pub language: LanguagePreference,
    pub profiles: Vec<ProfileConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            battery_poll_secs: 60,
            icon_style: IconStyle::MouseRing,
            show_battery_ring: true,
            show_osd: true,
            low_battery_notify: true,
            auto_update: true,
            auto_switch_enabled: true,
            auto_detect_games: true,
            desktop_profile: 0,
            game_profile: 1,
            app_rules: Vec::new(),
            ignored_processes: Vec::new(),
            custom_pids: Vec::new(),
            battery_sync_path: None,
            language: LanguagePreference::Auto,
            profiles: vec![
                ProfileConfig {
                    name: "Perfil 1".into(),
                    color: "#3B82F6".into(),
                },
                ProfileConfig {
                    name: "Perfil 2".into(),
                    color: "#EF4444".into(),
                },
                ProfileConfig {
                    name: "Perfil 3".into(),
                    color: "#10B981".into(),
                },
                ProfileConfig {
                    name: "Perfil 4".into(),
                    color: "#A855F7".into(),
                },
            ],
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("atk-status")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    pub fn config_mtime() -> Option<SystemTime> {
        fs::metadata(Self::config_path()).ok()?.modified().ok()
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(content) => toml::from_str(&content).unwrap_or_default(),
            Err(_) => {
                let cfg = Self::default();
                let _ = cfg.save();
                cfg
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = Self::config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
        let data =
            toml::to_string_pretty(self).map_err(|e| format!("Failed to serialize config: {e}"))?;
        let target = Self::config_path();
        let tmp = dir.join("config.toml.tmp");
        fs::write(&tmp, data).map_err(|e| format!("Failed to write temp config: {e}"))?;
        fs::rename(&tmp, &target).or_else(|_| {
            let content = fs::read(&tmp).map_err(|e| format!("read tmp: {e}"))?;
            let _ = fs::remove_file(&tmp);
            fs::write(&target, content).map_err(|e| format!("Failed to write config: {e}"))
        })
    }

    pub fn profile_color(&self, profile_idx: u8) -> ColorRgb {
        let idx = profile_idx as usize;
        if let Some(p) = self.profiles.get(idx) {
            if let Some(c) = ColorRgb::from_hex(&p.color) {
                return c;
            }
        }
        let (_, hex) = PRESET_COLORS[idx % PRESET_COLORS.len()];
        ColorRgb::from_hex(hex).unwrap_or(ColorRgb::new(59, 130, 246))
    }

    pub fn profile_name(&self, profile_idx: u8) -> String {
        let idx = profile_idx as usize;
        if let Some(p) = self.profiles.get(idx) {
            if !p.name.trim().is_empty() {
                return p.name.clone();
            }
        }
        format!("Perfil {}", profile_idx + 1)
    }

    fn ensure_profile_slot(&mut self, profile_idx: u8) {
        let idx = profile_idx as usize;
        while self.profiles.len() <= idx {
            let n = self.profiles.len() + 1;
            let (_, default_hex) = PRESET_COLORS[(n - 1) % PRESET_COLORS.len()];
            self.profiles.push(ProfileConfig {
                name: format!("Perfil {n}"),
                color: default_hex.to_string(),
            });
        }
    }

    pub fn set_profile_color(&mut self, profile_idx: u8, hex: &str) {
        self.ensure_profile_slot(profile_idx);
        self.profiles[profile_idx as usize].color = hex.to_string();
    }

    pub fn set_profile_name(&mut self, profile_idx: u8, name: String) {
        self.ensure_profile_slot(profile_idx);
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            self.profiles[profile_idx as usize].name = trimmed.to_string();
        }
    }

    pub fn lang(&self) -> Lang {
        self.language.resolve()
    }

    pub fn profile_count(&self) -> usize {
        self.profiles.len().max(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let c = ColorRgb::from_hex("#3b82f6").unwrap();
        assert_eq!(c, ColorRgb::new(59, 130, 246));
        assert_eq!(c.to_hex(), "#3B82F6");
        assert!(ColorRgb::from_hex("invalid").is_none());
    }

    #[test]
    fn config_roundtrip_with_rules() {
        let mut cfg = AppConfig::default();
        cfg.desktop_profile = 0;
        cfg.game_profile = 2;
        cfg.app_rules.push(AppRule {
            process_name: "cs2.exe".into(),
            display_name: "Counter-Strike 2".into(),
            profile: Some(1),
            enabled: true,
        });
        let raw = toml::to_string_pretty(&cfg).unwrap();
        let parsed: AppConfig = toml::from_str(&raw).unwrap();
        assert_eq!(parsed, cfg);
    }
}
