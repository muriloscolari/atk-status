use crate::config::AppConfig;
use crate::i18n::{tr, weekday_label, Lang};
use crate::protocol::{ConnectionMode, MouseState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const HISTORY_FILENAME: &str = "battery_history.jsonl";
/// Active heartbeat interval while the mouse is online (2 minutes).
const ACTIVE_HEARTBEAT_SECS: i64 = 120;
/// Max gap between two samples that still counts as continuous active mouse use (5 minutes).
const MAX_ACTIVE_GAP_SECS: i64 = 300;
/// Ignore single-step drops larger than this as sensor/reconnect glitches.
const MAX_PLAUSIBLE_STEP_DROP: u8 = 25;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatterySample {
    /// Unix timestamp in seconds (UTC).
    pub ts: i64,
    /// `"linux"` or `"windows"`.
    pub os: String,
    /// Battery percentage `0..=100`.
    pub level: u8,
    /// True when charging.
    pub charging: bool,
    /// Battery voltage in mV (0 if unavailable).
    #[serde(default)]
    pub mv: u16,
    /// True when mouse is actively awake/online (false = sleeping/offline).
    pub online: bool,
    /// `"wireless"`, `"wired"`, or `"unknown"`.
    #[serde(default)]
    pub mode: String,
    /// Active profile index (`0..3`) if known.
    #[serde(default)]
    pub profile: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncSource {
    /// User configured a custom shared path.
    Custom,
    /// Linux automatically found the mounted Windows `%APPDATA%\atk-status` folder.
    AutoWindowsDualBoot,
    /// Windows native `%APPDATA%\atk-status` (automatically picked up by Linux in dual-boot).
    #[allow(dead_code)]
    WindowsAppDataShared,
    /// Local OS folder only (no shared partition detected).
    LocalOnly,
}

#[derive(Debug, Clone)]
pub struct BatteryStorageInfo {
    pub active_path: PathBuf,
    pub local_path: PathBuf,
    pub shared_path: Option<PathBuf>,
    pub shared_writable: bool,
    pub source: SyncSource,
}

impl BatteryStorageInfo {
    pub fn status_label(&self, lang: Lang) -> &'static str {
        match self.source {
            SyncSource::Custom if self.shared_writable => tr(
                lang,
                "Sincronizado (caminho personalizado)",
                "Synced (custom shared path)",
            ),
            SyncSource::Custom => tr(
                lang,
                "Caminho personalizado indisponível (usando local)",
                "Custom path unavailable (using local fallback)",
            ),
            SyncSource::AutoWindowsDualBoot if self.shared_writable => tr(
                lang,
                "Sincronizado automaticamente (Linux + Windows)",
                "Auto-synced (Linux + Windows dual-boot)",
            ),
            SyncSource::AutoWindowsDualBoot => tr(
                lang,
                "Windows detectado (somente leitura — gravando local)",
                "Windows detected (read-only — saving locally)",
            ),
            SyncSource::WindowsAppDataShared => tr(
                lang,
                "Pasta padrão Windows (auto-detectada pelo Linux)",
                "Default Windows folder (auto-detected by Linux)",
            ),
            SyncSource::LocalOnly => tr(
                lang,
                "Apenas local (defina uma pasta compartilhada para dual-boot)",
                "Local only (set a shared folder for dual-boot sync)",
            ),
        }
    }

    pub fn is_synced(&self) -> bool {
        matches!(
            self.source,
            SyncSource::Custom | SyncSource::AutoWindowsDualBoot | SyncSource::WindowsAppDataShared
        ) && (self.shared_writable || matches!(self.source, SyncSource::WindowsAppDataShared))
    }
}

#[derive(Debug, Clone, Default)]
pub struct WeekdayStat {
    /// 0 = Mon/Seg, 1 = Tue/Ter, ..., 6 = Sun/Dom
    pub weekday_idx: usize,
    pub active_secs: u64,
    pub drain_pct: u32,
    pub days_observed: u32,
}

impl WeekdayStat {
    pub fn label(&self, lang: Lang) -> &'static str {
        weekday_label(lang, self.weekday_idx)
    }
}

#[derive(Debug, Clone)]
pub struct DailyStat {
    pub date_label: String,
    pub weekday_idx: usize,
    pub active_secs: u64,
    pub drain_pct: u32,
    pub linux_secs: u64,
    pub windows_secs: u64,
}

impl DailyStat {
    pub fn weekday_label(&self, lang: Lang) -> &'static str {
        weekday_label(lang, self.weekday_idx)
    }
}

#[derive(Debug, Clone, Default)]
pub struct BatteryStats {
    pub total_samples: usize,
    pub current_level: Option<u8>,
    pub current_mv: Option<u16>,
    pub is_charging: bool,
    pub last_os: Option<String>,

    // Current discharge cycle (since last charge / unplug)
    pub cycle_start_level: Option<u8>,
    pub cycle_drain_pct: u8,
    pub cycle_active_secs: u64,
    pub cycle_elapsed_secs: u64,
    #[allow(dead_code)]
    pub cycle_linux_secs: u64,
    #[allow(dead_code)]
    pub cycle_windows_secs: u64,

    // Drain & runtime estimates
    pub drain_per_hour_active: Option<f64>,
    pub est_remaining_hours: Option<f64>,
    pub est_full_charge_hours: Option<f64>,

    // Lifetime totals
    pub total_active_secs: u64,
    pub total_linux_secs: u64,
    pub total_windows_secs: u64,
    pub completed_cycles: u32,

    // Breakdowns
    pub weekday_stats: Vec<WeekdayStat>,
    pub daily_stats: Vec<DailyStat>,
    pub today_weekday_idx: usize,
}

pub fn current_os_tag() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "windows"
    }
    #[cfg(target_os = "linux")]
    {
        "linux"
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        "other"
    }
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn normalize_sync_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    let p = PathBuf::from(trimmed);
    if trimmed.ends_with(".jsonl") {
        p
    } else {
        p.join(HISTORY_FILENAME)
    }
}

fn is_path_writable(file_path: &Path) -> bool {
    if file_path.exists() {
        return OpenOptions::new().append(true).open(file_path).is_ok();
    }
    if let Some(parent) = file_path.parent() {
        if !parent.exists() && fs::create_dir_all(parent).is_err() {
            return false;
        }
        let probe = parent.join(".atk-write-probe");
        if fs::write(&probe, b"").is_ok() {
            let _ = fs::remove_file(&probe);
            return true;
        }
    }
    false
}

/// On Linux, scan mounted Windows NTFS/exFAT partitions for `Users/*/AppData/Roaming/atk-status`.
#[cfg(target_os = "linux")]
fn detect_windows_dualboot_history() -> Option<(PathBuf, bool)> {
    let mut candidate_roots: BTreeSet<PathBuf> = BTreeSet::new();

    if let Ok(mounts) = fs::read_to_string("/proc/mounts") {
        for line in mounts.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 3 {
                continue;
            }
            let mount_point = parts[1].replace("\\040", " ");
            let fs_type = parts[2];
            if matches!(fs_type, "ntfs" | "ntfs3" | "fuseblk" | "exfat" | "vfat") {
                if !mount_point.starts_with("/boot") {
                    candidate_roots.insert(PathBuf::from(mount_point));
                }
            }
        }
    }

    // Fallback common mount roots
    for base in ["/mnt", "/media", "/run/media"] {
        if let Ok(entries) = fs::read_dir(base) {
            for e in entries.flatten() {
                candidate_roots.insert(e.path());
            }
        }
    }

    let mut best: Option<(PathBuf, bool, u8)> = None;

    for root in candidate_roots {
        let users_dir = root.join("Users");
        let Ok(users) = fs::read_dir(&users_dir) else {
            continue;
        };
        for entry in users.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if matches!(
                name.as_str(),
                "Public" | "Default" | "Default User" | "All Users" | "Todos os Usuários" | "Usuário Padrão"
            ) {
                continue;
            }
            let atk_dir = entry
                .path()
                .join("AppData")
                .join("Roaming")
                .join("atk-status");
            if !atk_dir.is_dir() {
                continue;
            }
            let hist_file = atk_dir.join(HISTORY_FILENAME);
            let writable = is_path_writable(&hist_file);
            let score = (if hist_file.exists() { 4 } else { 0 })
                + (if writable { 2 } else { 0 })
                + (if atk_dir.join("config.toml").exists() { 1 } else { 0 });

            if best.as_ref().is_none_or(|(_, _, s)| score > *s) {
                best = Some((hist_file, writable, score));
            }
        }
    }

    best.map(|(path, writable, _)| (path, writable))
}

#[cfg(not(target_os = "linux"))]
fn detect_windows_dualboot_history() -> Option<(PathBuf, bool)> {
    None
}

pub fn resolve_storage(config: &AppConfig) -> BatteryStorageInfo {
    let local_path = AppConfig::config_dir().join(HISTORY_FILENAME);

    if let Some(ref raw) = config.battery_sync_path {
        if !raw.trim().is_empty() {
            let shared = normalize_sync_path(raw);
            let writable = is_path_writable(&shared);
            let active_path = if writable {
                shared.clone()
            } else {
                local_path.clone()
            };
            return BatteryStorageInfo {
                active_path,
                local_path,
                shared_path: Some(shared),
                shared_writable: writable,
                source: SyncSource::Custom,
            };
        }
    }

    #[cfg(target_os = "windows")]
    {
        return BatteryStorageInfo {
            active_path: local_path.clone(),
            local_path: local_path.clone(),
            shared_path: Some(local_path),
            shared_writable: true,
            source: SyncSource::WindowsAppDataShared,
        };
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Some((shared, writable)) = detect_windows_dualboot_history() {
            let active_path = if writable {
                shared.clone()
            } else {
                local_path.clone()
            };
            return BatteryStorageInfo {
                active_path,
                local_path,
                shared_path: Some(shared),
                shared_writable: writable,
                source: SyncSource::AutoWindowsDualBoot,
            };
        }

        BatteryStorageInfo {
            active_path: local_path.clone(),
            local_path,
            shared_path: None,
            shared_writable: false,
            source: SyncSource::LocalOnly,
        }
    }
}

fn read_jsonl_file(path: &Path) -> Vec<BatterySample> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    content
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                None
            } else {
                serde_json::from_str::<BatterySample>(trimmed).ok()
            }
        })
        .collect()
}

fn append_jsonl_line(path: &Path, sample: &BatterySample) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let mut line =
        serde_json::to_string(sample).map_err(|e| format!("serialize battery sample: {e}"))?;
    line.push('\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("open {}: {e}", path.display()))?;
    file.write_all(line.as_bytes())
        .map_err(|e| format!("write {}: {e}", path.display()))
}

fn sort_and_dedup(samples: &mut Vec<BatterySample>) {
    samples.sort_by(|a, b| a.ts.cmp(&b.ts).then_with(|| a.os.cmp(&b.os)));
    samples.dedup_by(|a, b| {
        a.ts == b.ts
            && a.os == b.os
            && a.level == b.level
            && a.charging == b.charging
            && a.online == b.online
    });
}

/// Load merged battery history from shared dual-boot storage + local fallback.
pub fn load_samples(config: &AppConfig) -> (BatteryStorageInfo, Vec<BatterySample>) {
    let info = resolve_storage(config);
    let mut samples = Vec::new();
    if let Some(ref shared) = info.shared_path {
        samples.extend(read_jsonl_file(shared));
    }
    if info.shared_path.as_ref() != Some(&info.local_path) {
        samples.extend(read_jsonl_file(&info.local_path));
    }
    sort_and_dedup(&mut samples);
    (info, samples)
}

/// Append a sample using an already-resolved storage target (zero mount-scanning overhead).
fn append_sample_with_info(info: &BatteryStorageInfo, sample: &BatterySample) -> Result<(), String> {
    if let Some(ref shared) = info.shared_path {
        if info.shared_writable && shared != &info.local_path {
            // Merge any offline local fallback file once when shared storage is writable again.
            if info.local_path.exists() {
                let local_samples = read_jsonl_file(&info.local_path);
                if !local_samples.is_empty() {
                    let mut merged = read_jsonl_file(shared);
                    merged.extend(local_samples);
                    merged.push(sample.clone());
                    sort_and_dedup(&mut merged);
                    if write_all_jsonl(shared, &merged).is_ok() {
                        let _ = fs::remove_file(&info.local_path);
                        return Ok(());
                    }
                } else {
                    let _ = fs::remove_file(&info.local_path);
                }
            }
            if append_jsonl_line(shared, sample).is_ok() {
                return Ok(());
            }
        }
    }

    append_jsonl_line(&info.local_path, sample)
}

fn write_all_jsonl(path: &Path, samples: &[BatterySample]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let mut buf = String::with_capacity(samples.len() * 110);
    for s in samples {
        if let Ok(line) = serde_json::to_string(s) {
            buf.push_str(&line);
            buf.push('\n');
        }
    }
    let tmp = path.with_extension("jsonl.tmp");
    fs::write(&tmp, &buf).map_err(|e| format!("write tmp: {e}"))?;
    fs::rename(&tmp, path).or_else(|_| {
        let _ = fs::remove_file(&tmp);
        fs::write(path, &buf).map_err(|e| format!("write {}: {e}", path.display()))
    })
}

pub fn clear_history(config: &AppConfig) -> Result<(), String> {
    let info = resolve_storage(config);
    if info.local_path.exists() {
        fs::remove_file(&info.local_path)
            .map_err(|e| format!("Falha ao limpar histórico local: {e}"))?;
    }
    if let Some(ref shared) = info.shared_path {
        if info.shared_writable && shared != &info.local_path && shared.exists() {
            fs::remove_file(shared)
                .map_err(|e| format!("Falha ao limpar histórico compartilhado: {e}"))?;
        }
    }
    Ok(())
}

/// Stateful, ultra-low-overhead recorder used inside the background HID worker.
/// Caches storage resolution so gameplay incurs zero mount/filesystem probes.
#[derive(Default)]
pub struct BatteryRecorder {
    last_logged: Option<BatterySample>,
    cached_storage: Option<BatteryStorageInfo>,
    cached_sync_cfg: Option<String>,
    last_resolve_ts: i64,
}

impl BatteryRecorder {
    fn storage_for(&mut self, config: &AppConfig, now: i64) -> &BatteryStorageInfo {
        let cfg_changed = self.cached_sync_cfg != config.battery_sync_path;
        let retry_needed = self
            .cached_storage
            .as_ref()
            .is_some_and(|s| !s.shared_writable && (now - self.last_resolve_ts) >= 600);
        if self.cached_storage.is_none() || cfg_changed || retry_needed {
            self.cached_storage = Some(resolve_storage(config));
            self.cached_sync_cfg = config.battery_sync_path.clone();
            self.last_resolve_ts = now;
        }
        self.cached_storage.as_ref().unwrap()
    }

    pub fn maybe_record(&mut self, config: &AppConfig, state: &MouseState) {
        let Some(bat) = state.battery else {
            return;
        };
        if !state.connected {
            return;
        }

        let now = unix_now();
        let level = bat.level.min(100);
        let charging = bat.charging;
        let online = state.online;

        // Fast-path: integer-only check (0 allocations, 0 syscalls on 99.9% of ticks)
        let should_log = match &self.last_logged {
            None => true,
            Some(prev) => {
                prev.level != level
                    || prev.charging != charging
                    || prev.online != online
                    || (online && (now - prev.ts) >= ACTIVE_HEARTBEAT_SECS)
            }
        };

        if !should_log {
            return;
        }

        let mode = match state.connection_mode {
            Some(ConnectionMode::WirelessDongle) => "wireless",
            Some(ConnectionMode::WiredUsb) => "wired",
            None => "unknown",
        };

        let candidate = BatterySample {
            ts: now,
            os: current_os_tag().to_string(),
            level,
            charging,
            mv: bat.voltage_mv,
            online,
            mode: mode.to_string(),
            profile: state.profile,
        };

        let storage = self.storage_for(config, now).clone();
        if let Err(e) = append_sample_with_info(&storage, &candidate) {
            // Re-resolve on next attempt in case a shared partition was unmounted
            self.cached_storage = None;
            eprintln!("[atk-status] Falha ao gravar telemetria de bateria: {e}");
        } else {
            self.last_logged = Some(candidate);
        }
    }
}

/// Returns current local timezone offset from UTC in seconds (e.g., `-10800` for UTC-3).
pub fn local_utc_offset_secs() -> i64 {
    #[cfg(target_os = "linux")]
    {
        unsafe {
            let now = unix_now() as libc::time_t;
            let mut tm: libc::tm = std::mem::zeroed();
            if !libc::localtime_r(&now, &mut tm).is_null() {
                return tm.tm_gmtoff as i64;
            }
        }
        0
    }

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
        unsafe {
            let mut tzi: TIME_ZONE_INFORMATION = std::mem::zeroed();
            let state = GetTimeZoneInformation(&mut tzi);
            let extra = match state {
                2 => tzi.DaylightBias,
                1 => tzi.StandardBias,
                _ => 0,
            };
            -((tzi.Bias + extra) as i64 * 60)
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        0
    }
}

/// Convert Unix days since 1970-01-01 into `(year, month 1..=12, day 1..=31)`.
/// Howard Hinnant's civil-from-days algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

/// Local day index (days since 1970-01-01 in local time) and weekday index (`0 = Seg .. 6 = Dom`).
fn local_day_and_weekday(ts: i64, tz_offset_secs: i64) -> (i64, usize) {
    let local_secs = ts + tz_offset_secs;
    let day_num = local_secs.div_euclid(86_400);
    // 1970-01-01 was Thursday (index 3 in Mon=0..Sun=6)
    let weekday = (day_num + 3).rem_euclid(7) as usize;
    (day_num, weekday)
}

pub fn compute_battery_stats(
    samples: &[BatterySample],
    now_ts: i64,
    tz_offset_secs: i64,
) -> BatteryStats {
    let (today_day, today_weekday_idx) = local_day_and_weekday(now_ts, tz_offset_secs);

    let mut weekday_stats: Vec<WeekdayStat> = (0..7)
        .map(|i| WeekdayStat {
            weekday_idx: i,
            active_secs: 0,
            drain_pct: 0,
            days_observed: 0,
        })
        .collect();

    if samples.is_empty() {
        let daily_stats = build_recent_7_days(today_day, &BTreeMap::new());
        return BatteryStats {
            weekday_stats,
            daily_stats,
            today_weekday_idx,
            ..Default::default()
        };
    }

    let last = samples.last().unwrap();

    // Detect cycle boundaries: a new discharge cycle begins right after charging stops
    // or when battery level jumps upward by >= 4%.
    let mut cycle_starts: Vec<usize> = vec![0];
    let mut completed_cycles: u32 = 0;

    for i in 1..samples.len() {
        let prev = &samples[i - 1];
        let curr = &samples[i];
        let finished_charging = prev.charging && !curr.charging;
        let jumped_up = !curr.charging && curr.level >= prev.level.saturating_add(4);
        if finished_charging || jumped_up {
            if let Some(&prev_start) = cycle_starts.last() {
                if i > prev_start + 1 {
                    let prev_slice = &samples[prev_start..i];
                    if let (Some(first_dis), Some(min_dis)) = (
                        prev_slice.iter().find(|s| !s.charging).map(|s| s.level),
                        prev_slice
                            .iter()
                            .filter(|s| !s.charging)
                            .map(|s| s.level)
                            .min(),
                    ) {
                        if first_dis.saturating_sub(min_dis) >= 10 {
                            completed_cycles += 1;
                        }
                    }
                }
            }
            cycle_starts.push(i);
        }
    }

    let current_cycle_start_idx = *cycle_starts.last().unwrap_or(&0);
    let current_cycle_start = &samples[current_cycle_start_idx];

    let mut total_active_secs: u64 = 0;
    let mut total_linux_secs: u64 = 0;
    let mut total_windows_secs: u64 = 0;

    let mut cycle_active_secs: u64 = 0;
    let mut cycle_linux_secs: u64 = 0;
    let mut cycle_windows_secs: u64 = 0;

    // Distinct local day numbers observed per weekday
    let mut weekday_days: [BTreeSet<i64>; 7] = Default::default();
    // Per local day: (active_secs, drain_pct, linux_secs, windows_secs)
    let mut day_buckets: BTreeMap<i64, (u64, u32, u64, u64)> = BTreeMap::new();

    for s in samples {
        let (day, wd) = local_day_and_weekday(s.ts, tz_offset_secs);
        weekday_days[wd].insert(day);
    }

    for i in 1..samples.len() {
        let prev = &samples[i - 1];
        let curr = &samples[i];
        let dt = curr.ts - prev.ts;
        let (curr_day, curr_wd) = local_day_and_weekday(curr.ts, tz_offset_secs);

        // Count active awake time when discharging and gap is within continuous threshold
        if dt > 0 && dt <= MAX_ACTIVE_GAP_SECS && prev.online && !prev.charging {
            let secs = dt as u64;
            total_active_secs += secs;
            let is_win = prev.os == "windows";
            if is_win {
                total_windows_secs += secs;
            } else {
                total_linux_secs += secs;
            }

            if i > current_cycle_start_idx {
                cycle_active_secs += secs;
                if is_win {
                    cycle_windows_secs += secs;
                } else {
                    cycle_linux_secs += secs;
                }
            }

            weekday_stats[curr_wd].active_secs += secs;
            let entry = day_buckets.entry(curr_day).or_insert((0, 0, 0, 0));
            entry.0 += secs;
            if is_win {
                entry.3 += secs;
            } else {
                entry.2 += secs;
            }
        }

        // Count battery % drain when discharging
        if !prev.charging && !curr.charging && curr.level < prev.level {
            let drop = prev.level - curr.level;
            if drop <= MAX_PLAUSIBLE_STEP_DROP {
                weekday_stats[curr_wd].drain_pct += drop as u32;
                let entry = day_buckets.entry(curr_day).or_insert((0, 0, 0, 0));
                entry.1 += drop as u32;
            }
        }
    }

    for wd in 0..7 {
        weekday_stats[wd].days_observed = weekday_days[wd].len() as u32;
    }

    // Estimate active drain rate (%/hour) across all valid discharging cycles
    let mut rate_drop_sum: u64 = 0;
    let mut rate_active_secs: u64 = 0;

    for (ci, &start_idx) in cycle_starts.iter().enumerate() {
        let end_idx = cycle_starts
            .get(ci + 1)
            .copied()
            .unwrap_or(samples.len());
        if end_idx <= start_idx + 1 {
            continue;
        }
        let slice = &samples[start_idx..end_idx];
        // Find first non-charging sample and last non-charging sample in this cycle
        let Some(first_dis) = slice.iter().position(|s| !s.charging) else {
            continue;
        };
        let Some(last_dis) = slice.iter().rposition(|s| !s.charging) else {
            continue;
        };
        if last_dis <= first_dis {
            continue;
        }
        let sub = &slice[first_dis..=last_dis];
        let drop = sub.first().unwrap().level.saturating_sub(sub.last().unwrap().level);
        let mut sub_active: u64 = 0;
        for w in sub.windows(2) {
            let dt = w[1].ts - w[0].ts;
            if dt > 0 && dt <= MAX_ACTIVE_GAP_SECS && w[0].online && !w[0].charging {
                sub_active += dt as u64;
            }
        }
        if drop >= 1 && sub_active >= 180 {
            rate_drop_sum += drop as u64;
            rate_active_secs += sub_active;
        }
    }

    let drain_per_hour_active = if rate_drop_sum >= 1 && rate_active_secs >= 300 {
        let rate = rate_drop_sum as f64 / (rate_active_secs as f64 / 3600.0);
        Some(rate.clamp(0.05, 50.0))
    } else {
        None
    };

    let est_full_charge_hours = drain_per_hour_active.map(|r| 100.0 / r);
    let est_remaining_hours = drain_per_hour_active.map(|r| last.level as f64 / r);

    let cycle_elapsed_secs = now_ts.saturating_sub(current_cycle_start.ts).max(0) as u64;
    let cycle_drain_pct = current_cycle_start.level.saturating_sub(last.level);

    let daily_stats = build_recent_7_days(today_day, &day_buckets);

    BatteryStats {
        total_samples: samples.len(),
        current_level: Some(last.level),
        current_mv: if last.mv > 0 { Some(last.mv) } else { None },
        is_charging: last.charging,
        last_os: Some(last.os.clone()),
        cycle_start_level: Some(current_cycle_start.level),
        cycle_drain_pct,
        cycle_active_secs,
        cycle_elapsed_secs,
        cycle_linux_secs,
        cycle_windows_secs,
        drain_per_hour_active,
        est_remaining_hours,
        est_full_charge_hours,
        total_active_secs,
        total_linux_secs,
        total_windows_secs,
        completed_cycles,
        weekday_stats,
        daily_stats,
        today_weekday_idx,
    }
}

fn build_recent_7_days(
    today_day: i64,
    day_buckets: &BTreeMap<i64, (u64, u32, u64, u64)>,
) -> Vec<DailyStat> {
    let mut out = Vec::with_capacity(7);
    for offset in (0..7).rev() {
        let day = today_day - offset;
        let (_, m, d) = civil_from_days(day);
        let wd = (day + 3).rem_euclid(7) as usize;
        let &(active_secs, drain_pct, linux_secs, windows_secs) =
            day_buckets.get(&day).unwrap_or(&(0, 0, 0, 0));
        out.push(DailyStat {
            date_label: format!("{d:02}/{m:02}"),
            weekday_idx: wd,
            active_secs,
            drain_pct,
            linux_secs,
            windows_secs,
        });
    }
    out
}

pub fn format_duration_hm(secs: u64) -> String {
    let total_mins = secs / 60;
    let hours = total_mins / 60;
    let mins = total_mins % 60;
    if hours >= 48 {
        let days = hours / 24;
        let rem_h = hours % 24;
        format!("{days}d {rem_h}h")
    } else if hours > 0 {
        format!("{hours}h {mins:02}m")
    } else {
        format!("{mins}m")
    }
}

pub fn format_hours_estimate(hours: f64) -> String {
    if hours >= 100.0 {
        format!("{:.0}h", hours)
    } else if hours >= 10.0 {
        format!("{:.1}h", hours)
    } else {
        let h = hours.floor() as u64;
        let m = ((hours - hours.floor()) * 60.0).round() as u64;
        format!("{h}h {m:02}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(ts: i64, os: &str, level: u8, charging: bool, online: bool) -> BatterySample {
        BatterySample {
            ts,
            os: os.into(),
            level,
            charging,
            mv: 4000,
            online,
            mode: "wireless".into(),
            profile: Some(0),
        }
    }

    #[test]
    fn tracks_cross_os_active_time_and_drain_rate_ignoring_reboot_gaps() {
        // Base time: 2026-12-14 12:00:00 UTC (Monday)
        let base = 1_797_249_600_i64;
        let mut samples = Vec::new();
        // 1 hour on Linux: 100% -> 98% (2% drop in 1h, 2-min heartbeats)
        for step in 0..=30 {
            let lvl = if step < 15 {
                100
            } else if step < 30 {
                99
            } else {
                98
            };
            samples.push(mk(base + step * 120, "linux", lvl, false, true));
        }
        // 4 hour PC-off / reboot gap (must NOT count as active time!)
        let win_base = base + 3600 + 4 * 3600;
        // 1 hour on Windows: 98% -> 96% (2% drop in 1h)
        for step in 0..=30 {
            let lvl = if step < 15 {
                98
            } else if step < 30 {
                97
            } else {
                96
            };
            samples.push(mk(win_base + step * 120, "windows", lvl, false, true));
        }

        let stats = compute_battery_stats(&samples, win_base + 3600, 0);
        assert_eq!(stats.total_active_secs, 7200);
        assert_eq!(stats.total_linux_secs, 3600);
        assert_eq!(stats.total_windows_secs, 3600);
        assert_eq!(stats.cycle_drain_pct, 4);

        let rate = stats.drain_per_hour_active.expect("should compute rate");
        assert!((rate - 2.0).abs() < 0.05, "expected ~2.0%/h, got {rate}");
        let rem = stats.est_remaining_hours.expect("remaining hours");
        assert!((rem - 48.0).abs() < 1.0, "expected ~48h, got {rem}");

        // Monday is index 0
        assert_eq!(stats.weekday_stats[0].label(Lang::Pt), "Seg");
        assert_eq!(stats.weekday_stats[0].label(Lang::En), "Mon");
        assert_eq!(stats.weekday_stats[0].active_secs, 7200);
        assert_eq!(stats.weekday_stats[0].drain_pct, 4);
        assert_eq!(stats.weekday_stats[0].days_observed, 1);
    }

    #[test]
    fn charge_event_resets_current_cycle() {
        let base = 1_797_249_600_i64;
        let samples = vec![
            mk(base, "linux", 50, false, true),
            mk(base + 120, "linux", 35, false, true),
            mk(base + 240, "linux", 80, true, true),
            mk(base + 360, "linux", 100, true, true),
            mk(base + 480, "windows", 100, false, true),
            mk(base + 600, "windows", 99, false, true),
        ];
        let stats = compute_battery_stats(&samples, base + 600, 0);
        assert_eq!(stats.completed_cycles, 1);
        assert_eq!(stats.cycle_start_level, Some(100));
        assert_eq!(stats.cycle_drain_pct, 1);
        assert_eq!(stats.cycle_active_secs, 120);
        assert_eq!(stats.cycle_windows_secs, 120);
        assert_eq!(stats.cycle_linux_secs, 0);
    }

    #[test]
    fn dedup_merges_overlapping_records_cleanly() {
        let mut s = vec![
            mk(200, "windows", 80, false, true),
            mk(100, "linux", 81, false, true),
            mk(100, "linux", 81, false, true),
        ];
        sort_and_dedup(&mut s);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].ts, 100);
        assert_eq!(s[1].ts, 200);
    }
}
