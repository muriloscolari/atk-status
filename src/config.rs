use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileConfig {
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub battery_poll_secs: u64,
    pub icon_style: IconStyle,
    pub show_battery_ring: bool,
    pub show_osd: bool,
    pub low_battery_notify: bool,
    pub custom_pids: Vec<u16>,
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
            custom_pids: Vec::new(),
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
        fs::write(Self::config_path(), data).map_err(|e| format!("Failed to write config: {e}"))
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

    #[allow(dead_code)]
    pub fn set_profile_name(&mut self, profile_idx: u8, name: String) {
        self.ensure_profile_slot(profile_idx);
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            self.profiles[profile_idx as usize].name = trimmed.to_string();
        }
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
}
