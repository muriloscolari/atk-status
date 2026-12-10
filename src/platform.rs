use crate::config::ColorRgb;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::process::Command;

#[cfg(target_os = "linux")]
fn autostart_desktop_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("autostart")
        .join("atk-status.desktop")
}

#[cfg(target_os = "linux")]
pub fn is_autostart_enabled() -> bool {
    autostart_desktop_path().exists()
}

#[cfg(target_os = "linux")]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let path = autostart_desktop_path();
    if !enabled {
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("Falha ao remover autostart: {e}"))?;
        }
        return Ok(());
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar pasta autostart: {e}"))?;
    }
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let exe_str = exe.to_string_lossy();
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=ATK Status\n\
         Comment=Monitor de perfil e bateria para ATK A9 Ultra Max 2.0\n\
         Exec=\"{exe_str}\"\n\
         Icon=input-mouse\n\
         Terminal=false\n\
         Categories=Utility;HardwareSettings;\n\
         X-KDE-autostart-phase=2\n\
         X-GNOME-Autostart-enabled=true\n"
    );
    fs::write(&path, content).map_err(|e| format!("Falha ao salvar autostart: {e}"))
}

#[cfg(target_os = "linux")]
pub fn pick_custom_color(current: ColorRgb, title: &str) -> Option<ColorRgb> {
    let out = Command::new("kdialog")
        .args(["--getcolor", &current.to_hex(), "--title", title])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    ColorRgb::from_hex(stdout.trim())
}

#[cfg(target_os = "linux")]
pub fn prompt_rename_profile(current: &str, profile_num: u8) -> Option<String> {
    let prompt = format!("Nome personalizado para o Perfil {profile_num}:");
    let out = Command::new("kdialog")
        .args(["--title", "ATK Status", "--inputbox", &prompt, current])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

#[cfg(target_os = "linux")]
pub fn show_kde_osd(icon_name: &str, text: &str) {
    let _ = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.kde.plasmashell",
            "/org/kde/osdService",
            "org.kde.osdService",
            "showText",
            "ss",
            icon_name,
            text,
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(target_os = "linux")]
pub fn notify_low_battery(level: u8) {
    let body = format!("Bateria do ATK A9 em {level}%. Conecte o cabo para carregar.");
    let res = Command::new("notify-send")
        .args([
            "-a",
            "ATK Status",
            "-i",
            "battery-caution",
            "-u",
            "normal",
            "Bateria baixa — ATK A9",
            &body,
        ])
        .spawn();
    if res.is_err() {
        let _ = Command::new("kdialog")
            .args(["--title", "ATK Status", "--passivepopup", &body, "6"])
            .spawn();
    }
}

// ============================================================================
// Windows native implementations (Win32 Registry & ChooseColorW)
// ============================================================================

#[cfg(target_os = "windows")]
fn to_wide_null(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(target_os = "windows")]
pub fn is_autostart_enabled() -> bool {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };

    let subkey = to_wide_null("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide_null("AtkStatus");
    let mut hkey: HKEY = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut size: u32 = 0;
        let ok = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        ) == 0;
        RegCloseKey(hkey);
        ok && size > 0
    }
}

#[cfg(target_os = "windows")]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };

    let subkey = to_wide_null("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide_null("AtkStatus");
    let mut hkey: HKEY = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        ) != 0
        {
            return Err("Falha ao abrir chave Run do Registro".into());
        }

        let res = if enabled {
            let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
            let quoted = format!("\"{}\"", exe.to_string_lossy());
            let wide = to_wide_null(&quoted);
            let bytes = (wide.len() * 2) as u32;
            RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr() as *const u8,
                bytes,
            )
        } else {
            RegDeleteValueW(hkey, value_name.as_ptr())
        };
        RegCloseKey(hkey);
        if res == 0 || !enabled {
            Ok(())
        } else {
            Err(format!("Erro no Registro Windows: {res}"))
        }
    }
}

#[cfg(target_os = "windows")]
pub fn pick_custom_color(current: ColorRgb, _title: &str) -> Option<ColorRgb> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW,
    };

    let mut custom_colors = [0x00FFFFFFu32; 16];
    let rgb_init =
        (current.r as u32) | ((current.g as u32) << 8) | ((current.b as u32) << 16);

    let mut cc = CHOOSECOLORW {
        lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: std::ptr::null_mut(),
        hInstance: std::ptr::null_mut(),
        rgbResult: rgb_init,
        lpCustColors: custom_colors.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN,
        lCustData: 0,
        lpfnHook: None,
        lpTemplateName: std::ptr::null(),
    };

    unsafe {
        if ChooseColorW(&mut cc) != 0 {
            let c = cc.rgbResult;
            let r = (c & 0xFF) as u8;
            let g = ((c >> 8) & 0xFF) as u8;
            let b = ((c >> 16) & 0xFF) as u8;
            return Some(ColorRgb::new(r, g, b));
        }
    }
    None
}
