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
pub fn prompt_rename_profile(
    current: &str,
    profile_num: u8,
    lang: crate::i18n::Lang,
) -> Option<String> {
    let prompt = match lang {
        crate::i18n::Lang::Pt => format!("Nome personalizado para o Perfil {profile_num}:"),
        crate::i18n::Lang::En => format!("Custom name for Profile {profile_num}:"),
    };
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
pub fn notify_low_battery(level: u8, lang: crate::i18n::Lang) {
    let (title, body) = match lang {
        crate::i18n::Lang::Pt => (
            "Bateria baixa — ATK A9",
            format!("Bateria do ATK A9 em {level}%. Conecte o cabo para carregar."),
        ),
        crate::i18n::Lang::En => (
            "Low Battery — ATK A9",
            format!("ATK A9 battery at {level}%. Plug in the USB cable to charge."),
        ),
    };
    let res = Command::new("notify-send")
        .args([
            "-a",
            "ATK Status",
            "-i",
            "battery-caution",
            "-u",
            "normal",
            title,
            &body,
        ])
        .spawn();
    if res.is_err() {
        let _ = Command::new("kdialog")
            .args(["--title", "ATK Status", "--passivepopup", &body, "6"])
            .spawn();
    }
}

#[cfg(target_os = "linux")]
pub fn notify_info(title: &str, body: &str) {
    let res = Command::new("notify-send")
        .args(["-a", "ATK Status", "-i", "input-mouse", "-u", "normal", title, body])
        .spawn();
    if res.is_err() {
        let _ = Command::new("kdialog")
            .args(["--title", title, "--passivepopup", body, "6"])
            .spawn();
    }
}

pub fn launch_settings_window() {
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("--settings")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(target_os = "linux")]
        cmd.env("MANGOHUD", "0");
        if let Ok(mut child) = cmd.spawn() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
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
fn read_personalize_dword(value_name: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    };

    let subkey = to_wide_null("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let val = to_wide_null(value_name);
    let mut hkey: HKEY = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut data: u32 = 0;
        let mut data_type: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            val.as_ptr(),
            std::ptr::null_mut(),
            &mut data_type,
            &mut data as *mut u32 as *mut u8,
            &mut size,
        ) == 0;
        RegCloseKey(hkey);
        if ok && data_type == REG_DWORD {
            Some(data)
        } else {
            None
        }
    }
}

#[cfg(target_os = "windows")]
pub fn is_windows_dark_theme() -> bool {
    // SystemUsesLightTheme controls the taskbar & tray menus; fall back to AppsUseLightTheme.
    let system_dark = read_personalize_dword("SystemUsesLightTheme") == Some(0);
    let apps_dark = read_personalize_dword("AppsUseLightTheme") == Some(0);
    system_dark || apps_dark
}

/// Enable native Windows 10/11 dark mode for Win32 popup context menus (`TrackPopupMenu`).
#[cfg(target_os = "windows")]
pub fn enable_windows_dark_menus() {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    unsafe {
        let uxtheme = LoadLibraryA(b"uxtheme.dll\0".as_ptr());
        if uxtheme.is_null() {
            return;
        }
        // Ordinal 135: SetPreferredAppMode (1 = AllowDark, 2 = ForceDark)
        if let Some(proc) = GetProcAddress(uxtheme, 135usize as *const u8) {
            let set_preferred_app_mode: unsafe extern "system" fn(i32) -> i32 =
                std::mem::transmute(proc);
            let mode = if is_windows_dark_theme() { 2 } else { 1 };
            set_preferred_app_mode(mode);
        }
        // Ordinal 136: FlushMenuThemes
        if let Some(proc) = GetProcAddress(uxtheme, 136usize as *const u8) {
            let flush_menu_themes: unsafe extern "system" fn() = std::mem::transmute(proc);
            flush_menu_themes();
        }
    }
}

/// Apply `AllowDarkModeForWindow` to `tray-icon`'s hidden message window(s) owned by this process.
#[cfg(target_os = "windows")]
pub fn apply_dark_mode_to_tray_windows() {
    use windows_sys::Win32::Foundation::{BOOL, HWND};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};

    let dark = is_windows_dark_theme();
    unsafe {
        let uxtheme = LoadLibraryA(b"uxtheme.dll\0".as_ptr());
        if uxtheme.is_null() {
            return;
        }
        let allow_for_window: Option<unsafe extern "system" fn(HWND, BOOL) -> BOOL> =
            GetProcAddress(uxtheme, 133usize as *const u8).map(|p| std::mem::transmute(p));
        let flush_menu_themes: Option<unsafe extern "system" fn()> =
            GetProcAddress(uxtheme, 136usize as *const u8).map(|p| std::mem::transmute(p));

        if let Some(allow_fn) = allow_for_window {
            let class_name = to_wide_null("tray_icon_app");
            let current_pid = GetCurrentProcessId();
            let mut hwnd: HWND = std::ptr::null_mut();
            loop {
                hwnd = FindWindowExW(
                    std::ptr::null_mut(),
                    hwnd,
                    class_name.as_ptr(),
                    std::ptr::null(),
                );
                if hwnd.is_null() {
                    break;
                }
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid == current_pid {
                    allow_fn(hwnd, if dark { 1 } else { 0 });
                }
            }
        }
        if let Some(flush_fn) = flush_menu_themes {
            flush_fn();
        }
    }
}

/// Native physical pixel size of a Windows taskbar small icon (`SM_CXSMICON` x `SM_CYSMICON`).
#[cfg(target_os = "windows")]
pub fn windows_small_icon_size() -> (u32, u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON, SM_CYSMICON};

    unsafe {
        let cx = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) as u32;
        let cy = GetSystemMetrics(SM_CYSMICON).clamp(16, 64) as u32;
        (cx, cy)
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

#[cfg(target_os = "windows")]
pub fn shell_execute_windows(verb: &str, file: &str, params: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let v = to_wide_null(verb);
    let f = to_wide_null(file);
    let p = to_wide_null(params);
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            v.as_ptr(),
            f.as_ptr(),
            p.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize
    };
    if rc > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecuteW falhou (código {rc})"))
    }
}
