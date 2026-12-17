use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LanguagePreference {
    #[default]
    Auto,
    Pt,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Pt,
    En,
}

impl LanguagePreference {
    pub fn resolve(self) -> Lang {
        match self {
            Self::Auto => detect_system_lang(),
            Self::Pt => Lang::Pt,
            Self::En => Lang::En,
        }
    }
}

/// Automatically detects the OS UI language (Portuguese -> `Lang::Pt`, otherwise `Lang::En`).
pub fn detect_system_lang() -> Lang {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        // Primary language identifier is in the lower 10 bits; LANG_PORTUGUESE = 0x16
        if (lang_id & 0x03FF) == 0x16 {
            return Lang::Pt;
        }
        return Lang::En;
    }

    #[cfg(not(target_os = "windows"))]
    {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
            if let Ok(val) = std::env::var(key) {
                let v = val.trim().to_ascii_lowercase();
                if v.is_empty() || v == "c" || v == "posix" {
                    continue;
                }
                if v.starts_with("pt") {
                    return Lang::Pt;
                }
                return Lang::En;
            }
        }
        Lang::En
    }
}

/// Zero-overhead static string selector.
#[inline]
pub const fn tr(lang: Lang, pt: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Pt => pt,
        Lang::En => en,
    }
}

pub const fn weekday_label(lang: Lang, idx: usize) -> &'static str {
    match lang {
        Lang::Pt => match idx {
            0 => "Seg",
            1 => "Ter",
            2 => "Qua",
            3 => "Qui",
            4 => "Sex",
            5 => "Sáb",
            _ => "Dom",
        },
        Lang::En => match idx {
            0 => "Mon",
            1 => "Tue",
            2 => "Wed",
            3 => "Thu",
            4 => "Fri",
            5 => "Sat",
            _ => "Sun",
        },
    }
}

pub fn preset_color_name(lang: Lang, hex: &str) -> &'static str {
    match (lang, hex) {
        (Lang::Pt, "#3B82F6") => "Azul Elétrico",
        (Lang::En, "#3B82F6") => "Electric Blue",
        (Lang::Pt, "#EF4444") => "Vermelho Crimson",
        (Lang::En, "#EF4444") => "Crimson Red",
        (Lang::Pt, "#10B981") => "Verde Esmeralda",
        (Lang::En, "#10B981") => "Emerald Green",
        (Lang::Pt, "#A855F7") => "Roxo Neon",
        (Lang::En, "#A855F7") => "Neon Purple",
        (Lang::Pt, "#06B6D4") => "Ciano",
        (Lang::En, "#06B6D4") => "Cyan",
        (Lang::Pt, "#F97316") => "Laranja",
        (Lang::En, "#F97316") => "Orange",
        (Lang::Pt, "#F59E0B") => "Âmbar",
        (Lang::En, "#F59E0B") => "Amber",
        (Lang::Pt, "#EC4899") => "Rosa",
        (Lang::En, "#EC4899") => "Pink",
        (Lang::Pt, "#F1F5F9") => "Branco Gelo",
        (Lang::En, "#F1F5F9") => "Ice White",
        (_, _) => "Custom",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_explicit_preferences() {
        assert_eq!(LanguagePreference::Pt.resolve(), Lang::Pt);
        assert_eq!(LanguagePreference::En.resolve(), Lang::En);
        assert_eq!(tr(Lang::Pt, "Perfis", "Profiles"), "Perfis");
        assert_eq!(tr(Lang::En, "Perfis", "Profiles"), "Profiles");
        assert_eq!(weekday_label(Lang::En, 0), "Mon");
        assert_eq!(weekday_label(Lang::Pt, 6), "Dom");
    }
}
