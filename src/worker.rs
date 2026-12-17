use crate::battery::BatteryRecorder;
use crate::config::AppConfig;
use crate::i18n::Lang;
use crate::detector::{evaluate_rules, list_running_processes, ActiveAutoMatch};
use crate::protocol::{AtkDevice, MouseState, PendingEvents};
use crate::updater::{check_for_update, download_and_install};
use hidapi::HidApi;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum WorkerCommand {
    SetProfile(u8),
    RefreshNow,
    UpdateConfig(AppConfig),
    CheckUpdateNow,
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum WorkerEvent {
    MouseUpdated(MouseState),
    ConfigReloaded(AppConfig),
    #[allow(dead_code)]
    UpdateStatus(String),
    ExitForUpdate,
}

pub fn spawn_hid_worker<F>(initial_config: AppConfig, on_event: F) -> Sender<WorkerCommand>
where
    F: Fn(WorkerEvent) + Send + Sync + 'static,
{
    let (tx, rx): (Sender<WorkerCommand>, Receiver<WorkerCommand>) = mpsc::channel();
    let on_event = std::sync::Arc::new(on_event);

    thread::Builder::new()
        .name("atk-hid-worker".into())
        .spawn(move || run_worker(initial_config, rx, on_event))
        .expect("Failed to spawn HID worker thread");

    tx
}

fn spawn_update_check_thread<F>(auto_install: bool, lang: Lang, on_event: std::sync::Arc<F>)
where
    F: Fn(WorkerEvent) + Send + Sync + 'static,
{
    let _ = thread::Builder::new()
        .name("atk-updater".into())
        .spawn(move || match check_for_update() {
            Ok(Some(info)) => {
                if auto_install {
                    on_event(WorkerEvent::UpdateStatus(match lang {
                        Lang::Pt => format!("Baixando atualização v{}...", info.version),
                        Lang::En => format!("Downloading update v{}...", info.version),
                    }));
                    match download_and_install(&info) {
                        Ok(true) => {
                            on_event(WorkerEvent::UpdateStatus(match lang {
                                Lang::Pt => format!(
                                    "Atualização v{} instalada! Reiniciando...",
                                    info.version
                                ),
                                Lang::En => {
                                    format!("Update v{} installed! Restarting...", info.version)
                                }
                            }));
                            on_event(WorkerEvent::ExitForUpdate);
                        }
                        Ok(false) => {}
                        Err(e) => {
                            eprintln!("[atk-status] Auto-update failed: {e}");
                            on_event(WorkerEvent::UpdateStatus(match lang {
                                Lang::Pt => format!("Falha ao atualizar para v{}: {e}", info.version),
                                Lang::En => format!("Failed to update to v{}: {e}", info.version),
                            }));
                        }
                    }
                } else {
                    on_event(WorkerEvent::UpdateStatus(match lang {
                        Lang::Pt => format!("Nova versão v{} disponível no GitHub.", info.version),
                        Lang::En => format!("New version v{} available on GitHub.", info.version),
                    }));
                }
            }
            Ok(None) => {
                if !auto_install {
                    on_event(WorkerEvent::UpdateStatus(
                        match lang {
                            Lang::Pt => "Você já está na versão mais recente.",
                            Lang::En => "You are already on the latest version.",
                        }
                        .into(),
                    ));
                }
            }
            Err(e) => {
                if !auto_install {
                    on_event(WorkerEvent::UpdateStatus(match lang {
                        Lang::Pt => format!("Erro ao verificar atualizações: {e}"),
                        Lang::En => format!("Error checking for updates: {e}"),
                    }));
                }
            }
        });
}

fn apply_profile_to_device(
    d: &AtkDevice,
    state: &mut MouseState,
    profile_idx: u8,
) -> Result<(), String> {
    let mut pending = PendingEvents::default();
    d.set_current_profile(profile_idx, &mut pending)?;
    state.profile = Some(profile_idx);
    if let Ok(p) = d.query_current_profile(&mut pending) {
        state.profile = Some(p);
    }
    if pending.battery_changed {
        if let Ok(b) = d.query_battery(&mut pending) {
            state.battery = Some(b);
        }
    }
    Ok(())
}

fn run_worker<F>(mut config: AppConfig, rx: Receiver<WorkerCommand>, on_event: std::sync::Arc<F>)
where
    F: Fn(WorkerEvent) + Send + Sync + 'static,
{
    let mut api = match HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            eprintln!("[atk-status] Falha ao inicializar HidApi: {e}");
            return;
        }
    };

    let mut state = MouseState::default();
    let mut last_published = state.clone();
    let mut dev: Option<AtkDevice> = None;

    let mut last_battery_poll = Instant::now() - Duration::from_secs(3600);
    let mut last_connect_attempt = Instant::now() - Duration::from_secs(10);
    let mut last_proc_scan = Instant::now() - Duration::from_secs(10);
    let mut last_cfg_check = Instant::now();
    let mut last_cfg_mtime = AppConfig::config_mtime();

    let started_at = Instant::now();
    let mut initial_update_checked = false;
    let mut last_update_check = Instant::now();

    let mut active_auto_match: Option<ActiveAutoMatch> = None;
    let mut pending_auto_target: Option<u8> = None;
    let mut battery_recorder = BatteryRecorder::default();

    loop {
        // 1. Process UI commands
        let mut force_refresh = false;
        let mut force_proc_scan = false;
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                WorkerCommand::Shutdown => return,
                WorkerCommand::UpdateConfig(new_cfg) => {
                    config = new_cfg;
                    last_cfg_mtime = AppConfig::config_mtime();
                    force_proc_scan = true;
                }
                WorkerCommand::RefreshNow => {
                    force_refresh = true;
                    force_proc_scan = true;
                }
                WorkerCommand::CheckUpdateNow => {
                    spawn_update_check_thread(true, config.lang(), std::sync::Arc::clone(&on_event));
                }
                WorkerCommand::SetProfile(profile_idx) => {
                    pending_auto_target = None;
                    if let Some(ref d) = dev {
                        let _ = apply_profile_to_device(d, &mut state, profile_idx);
                    }
                }
            }
        }

        // 2. Hot-reload config.toml when edited by the `--settings` GUI subprocess
        if last_cfg_check.elapsed() >= Duration::from_millis(1200) {
            last_cfg_check = Instant::now();
            let cur_mtime = AppConfig::config_mtime();
            if cur_mtime != last_cfg_mtime && cur_mtime.is_some() {
                last_cfg_mtime = cur_mtime;
                let reloaded = AppConfig::load();
                if reloaded != config {
                    config = reloaded.clone();
                    on_event(WorkerEvent::ConfigReloaded(reloaded));
                    force_proc_scan = true;
                }
            }
        }

        // 3. Periodic background auto-update check (12s after start, then every 12h)
        if config.auto_update {
            let due_initial =
                !initial_update_checked && started_at.elapsed() >= Duration::from_secs(12);
            let due_periodic =
                initial_update_checked && last_update_check.elapsed() >= Duration::from_secs(12 * 3600);
            if due_initial || due_periodic {
                initial_update_checked = true;
                last_update_check = Instant::now();
                spawn_update_check_thread(true, config.lang(), std::sync::Arc::clone(&on_event));
            }
        }

        // 4. Automatic game/app process scanning (every 2s, ~0.2ms cost)
        if force_proc_scan || last_proc_scan.elapsed() >= Duration::from_secs(2) {
            last_proc_scan = Instant::now();
            if config.auto_switch_enabled {
                let procs = list_running_processes();
                let new_match = evaluate_rules(&config, &procs);

                match (&active_auto_match, &new_match) {
                    (None, Some(m)) => {
                        pending_auto_target = Some(m.target_profile);
                    }
                    (Some(old), Some(m)) if old.target_profile != m.target_profile => {
                        pending_auto_target = Some(m.target_profile);
                    }
                    (Some(_), None) => {
                        pending_auto_target = Some(config.desktop_profile);
                    }
                    _ => {}
                }

                state.active_auto_app = new_match.as_ref().map(|m| m.display_name.clone());
                active_auto_match = new_match;
            } else {
                if active_auto_match.is_some() {
                    active_auto_match = None;
                }
                state.active_auto_app = None;
                pending_auto_target = None;
            }
        }

        // 5. Connect / reconnect HID device
        if dev.is_none() {
            if last_connect_attempt.elapsed() >= Duration::from_secs(2) {
                last_connect_attempt = Instant::now();
                let _ = api.refresh_devices();
                if let Some(opened) = AtkDevice::open(&api, &config.custom_pids) {
                    state.connected = true;
                    state.pid = opened.pid;
                    state.device_name = opened.product_name.clone();
                    state.connection_mode = Some(opened.connection_mode);
                    dev = Some(opened);
                    force_refresh = true;
                } else if state.connected {
                    state.connected = false;
                    state.online = false;
                }
            } else {
                thread::sleep(Duration::from_millis(250));
            }
        }

        // 6. Query mouse state & apply pending auto-switch profile
        if let Some(ref d) = dev {
            let mut pending = PendingEvents::default();
            let poll_secs = if state.online {
                config.battery_poll_secs.max(10)
            } else {
                3
            };
            let poll_due = last_battery_poll.elapsed() >= Duration::from_secs(poll_secs);

            if force_refresh || poll_due {
                last_battery_poll = Instant::now();
                let was_online = state.online;
                match d.query_online(&mut pending) {
                    Ok(online) => {
                        state.online = online;
                        if online && (force_refresh || !was_online || state.profile.is_none()) {
                            if let Ok(p) = d.query_current_profile(&mut pending) {
                                state.profile = Some(p);
                            }
                            // If a game is currently active when the mouse wakes up, ensure game profile is set
                            if let Some(ref m) = active_auto_match {
                                if state.profile != Some(m.target_profile) {
                                    pending_auto_target = Some(m.target_profile);
                                }
                            }
                        }
                        if online {
                            if let Ok(b) = d.query_battery(&mut pending) {
                                state.battery = Some(b);
                            }
                        }
                    }
                    Err(_) => {
                        dev = None;
                        state.connected = false;
                        state.online = false;
                    }
                }
            }

            // Apply pending auto-switch target as soon as the mouse is online
            if let (Some(ref d), Some(target)) = (&dev, pending_auto_target) {
                if state.online {
                    if state.profile == Some(target) {
                        pending_auto_target = None;
                    } else if apply_profile_to_device(d, &mut state, target).is_ok() {
                        pending_auto_target = None;
                    }
                }
            }

            if let Some(ref d) = dev {
                match d.read_event(250) {
                    Ok(Some(ev)) => {
                        pending.profile_changed |= ev.profile_changed;
                        pending.battery_changed |= ev.battery_changed;
                        state.online = true;
                    }
                    Ok(None) => {}
                    Err(_) => {
                        dev = None;
                        state.connected = false;
                        state.online = false;
                    }
                }
            }

            if let Some(ref d) = dev {
                if pending.profile_changed {
                    let mut p2 = PendingEvents::default();
                    if let Ok(p) = d.query_current_profile(&mut p2) {
                        state.profile = Some(p);
                        state.online = true;
                    }
                    pending.battery_changed |= p2.battery_changed;
                }
                if pending.battery_changed {
                    let mut p2 = PendingEvents::default();
                    if let Ok(b) = d.query_battery(&mut p2) {
                        state.battery = Some(b);
                        state.online = true;
                    }
                }
            }
        }

        if state != last_published {
            last_published = state.clone();
            on_event(WorkerEvent::MouseUpdated(state.clone()));
        }

        battery_recorder.maybe_record(&config, &state);
    }
}
