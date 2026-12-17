use serde::Deserialize;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "muriloscolari/atk-status";
const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/muriloscolari/atk-status/releases/latest";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    #[allow(dead_code)]
    pub release_url: String,
    pub asset_name: String,
    pub download_url: String,
    pub notes: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub fn parse_semver(tag: &str) -> Option<(u32, u32, u32)> {
    let clean = tag.trim().trim_start_matches(['v', 'V']);
    let main_part = clean.split('-').next()?;
    let mut parts = main_part.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(c), Some(n)) => n > c,
        _ => false,
    }
}

fn select_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    #[cfg(target_os = "linux")]
    {
        assets
            .iter()
            .find(|a| a.name == "atk-status-linux-x86_64")
            .or_else(|| assets.iter().find(|a| a.name.contains("linux")))
    }

    #[cfg(target_os = "windows")]
    {
        // Prefer Inno Setup installer so Program Files upgrades cleanly and silently
        assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("ATK-Status-Setup.exe"))
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().contains("setup") && a.name.ends_with(".exe"))
            })
            .or_else(|| assets.iter().find(|a| a.name == "atk-status-windows-x86_64.exe"))
    }
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .user_agent(&format!("atk-status/{CURRENT_VERSION}"))
        .build()
}

/// Checks GitHub Releases API for a newer version.
/// Returns `Ok(Some(UpdateInfo))` if an update is available, `Ok(None)` if already up to date.
pub fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let agent = http_agent();
    let resp = agent
        .get(LATEST_RELEASE_API)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Falha ao consultar GitHub: {e}"))?;

    let release: GhRelease = resp
        .into_json()
        .map_err(|e| format!("Resposta inválida da API do GitHub: {e}"))?;

    if !is_newer_version(CURRENT_VERSION, &release.tag_name) {
        return Ok(None);
    }

    let asset = select_asset(&release.assets)
        .ok_or_else(|| format!("Release {} sem binário compatível.", release.tag_name))?;

    Ok(Some(UpdateInfo {
        version: release.tag_name.trim_start_matches(['v', 'V']).to_string(),
        release_url: release.html_url.unwrap_or_default(),
        asset_name: asset.name.clone(),
        download_url: asset.browser_download_url.clone(),
        notes: release.body.unwrap_or_default(),
    }))
}

fn download_to_temp(info: &UpdateInfo) -> Result<PathBuf, String> {
    let agent = http_agent();
    let resp = agent
        .get(&info.download_url)
        .call()
        .map_err(|e| format!("Falha ao baixar {}: {e}", info.asset_name))?;

    let mut bytes = Vec::with_capacity(8 * 1024 * 1024);
    resp.into_reader()
        .take(128 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Erro lendo download: {e}"))?;

    if bytes.len() < 64 * 1024 {
        return Err("Arquivo baixado parece corrompido ou incompleto.".into());
    }

    #[cfg(target_os = "linux")]
    if !bytes.starts_with(b"\x7fELF") {
        return Err("Arquivo baixado não é um binário Linux ELF válido.".into());
    }

    #[cfg(target_os = "windows")]
    if !bytes.starts_with(b"MZ") {
        return Err("Arquivo baixado não é um executável Windows válido.".into());
    }

    let dest = std::env::temp_dir().join(format!(
        "atk-status-update-{}-{}",
        info.version, info.asset_name
    ));
    fs::write(&dest, &bytes).map_err(|e| format!("Falha ao salvar atualização temporária: {e}"))?;
    Ok(dest)
}

/// Downloads and installs the update, returning `Ok(true)` if the caller should exit so the updated
/// instance takes over.
pub fn download_and_install(info: &UpdateInfo) -> Result<bool, String> {
    let tmp_path = download_to_temp(info)?;
    apply_downloaded_update(&tmp_path, info)
}

#[cfg(target_os = "linux")]
fn apply_downloaded_update(tmp_path: &PathBuf, _info: &UpdateInfo) -> Result<bool, String> {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let current_exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let parent = current_exe
        .parent()
        .ok_or_else(|| "Diretório do executável inválido.".to_string())?;

    let _ = fs::set_permissions(tmp_path, fs::Permissions::from_mode(0o755));

    // Try direct atomic replacement first (works for ~/.local/bin or user-owned /opt/atk-status)
    let staged = parent.join(".atk-status.new");
    let direct_ok = fs::copy(tmp_path, &staged)
        .and_then(|_| fs::set_permissions(&staged, fs::Permissions::from_mode(0o755)))
        .and_then(|_| fs::rename(&staged, &current_exe))
        .is_ok();

    if !direct_ok {
        let _ = fs::remove_file(&staged);
        // Fallback to graphical privilege elevation (KDE polkit via pkexec) for root-owned /opt or /usr/local
        let status = Command::new("pkexec")
            .args([
                "install",
                "-m",
                "0755",
                &tmp_path.to_string_lossy(),
                &current_exe.to_string_lossy(),
            ])
            .status()
            .map_err(|e| format!("Falha ao elevar privilégios via pkexec: {e}"))?;
        if !status.success() {
            let _ = fs::remove_file(tmp_path);
            return Err("Atualização cancelada ou sem permissão de escrita.".into());
        }
    }

    let _ = fs::remove_file(tmp_path);

    // Relaunch updated tray app cleanly
    let _ = Command::new(&current_exe)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();

    Ok(true)
}

#[cfg(target_os = "windows")]
fn apply_downloaded_update(tmp_path: &PathBuf, info: &UpdateInfo) -> Result<bool, String> {
    use std::process::Command;

    let current_exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let install_dir = current_exe
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let is_installer = info.asset_name.to_ascii_lowercase().contains("setup");

    if is_installer {
        // Launch Inno Setup silently preserving current install directory; UAC elevates if needed.
        let params = format!(
            "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS /DIR=\"{install_dir}\""
        );
        crate::platform::shell_execute_windows(
            "runas",
            &tmp_path.to_string_lossy(),
            &params,
        )?;
        return Ok(true);
    }

    // Portable `.exe` fallback: rename running exe to `.old` (allowed on Windows) and place new one.
    let backup = current_exe.with_extension("exe.old");
    let _ = fs::remove_file(&backup);
    fs::rename(&current_exe, &backup)
        .map_err(|e| format!("Sem permissão para substituir executável: {e}"))?;
    if let Err(e) = fs::copy(tmp_path, &current_exe) {
        let _ = fs::rename(&backup, &current_exe);
        return Err(format!("Falha ao copiar novo executável: {e}"));
    }
    let _ = fs::remove_file(tmp_path);
    let _ = Command::new(&current_exe).spawn();
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("0.2.0", "v0.3.0"));
        assert!(is_newer_version("0.3.0", "v0.3.1"));
        assert!(is_newer_version("0.3.9", "1.0.0"));
        assert!(!is_newer_version("0.3.0", "v0.3.0"));
        assert!(!is_newer_version("0.4.0", "v0.3.9"));
    }

    #[test]
    fn parses_github_release_with_null_body() {
        let json = r#"{
            "tag_name": "v0.3.1",
            "html_url": null,
            "body": null,
            "assets": [
                {"name": "atk-status-linux-x86_64", "browser_download_url": "https://example.com/linux"}
            ]
        }"#;
        let parsed: GhRelease = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.tag_name, "v0.3.1");
        assert!(parsed.body.is_none());
        assert_eq!(parsed.assets.len(), 1);
    }
}
