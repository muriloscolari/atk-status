use crate::config::AppConfig;
use crate::protocol::{AtkDevice, MouseState, PendingEvents};
use hidapi::HidApi;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum WorkerCommand {
    SetProfile(u8),
    RefreshNow,
    UpdateConfig(AppConfig),
    Shutdown,
}

pub fn spawn_hid_worker<F>(initial_config: AppConfig, on_update: F) -> Sender<WorkerCommand>
where
    F: Fn(MouseState) + Send + 'static,
{
    let (tx, rx): (Sender<WorkerCommand>, Receiver<WorkerCommand>) = mpsc::channel();

    thread::Builder::new()
        .name("atk-hid-worker".into())
        .spawn(move || run_worker(initial_config, rx, on_update))
        .expect("Failed to spawn HID worker thread");

    tx
}

fn run_worker<F>(mut config: AppConfig, rx: Receiver<WorkerCommand>, on_update: F)
where
    F: Fn(MouseState) + Send + 'static,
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

    loop {
        // Process pending UI commands
        let mut force_refresh = false;
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                WorkerCommand::Shutdown => return,
                WorkerCommand::UpdateConfig(new_cfg) => {
                    config = new_cfg;
                }
                WorkerCommand::RefreshNow => {
                    force_refresh = true;
                }
                WorkerCommand::SetProfile(profile_idx) => {
                    if let Some(ref d) = dev {
                        let mut pending = PendingEvents::default();
                        if d.set_current_profile(profile_idx, &mut pending).is_ok() {
                            state.profile = Some(profile_idx);
                            if let Ok(p) = d.query_current_profile(&mut pending) {
                                state.profile = Some(p);
                            }
                            if pending.battery_changed {
                                if let Ok(b) = d.query_battery(&mut pending) {
                                    state.battery = Some(b);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Try connecting if disconnected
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

        // Query state if connected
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
                        }
                        if online {
                            if let Ok(b) = d.query_battery(&mut pending) {
                                state.battery = Some(b);
                            }
                        }
                    }
                    Err(_) => {
                        // Device may have been unplugged
                        dev = None;
                        state.connected = false;
                        state.online = false;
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

            // Handle any asynchronous 0x0A events collected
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
            on_update(state.clone());
        }
    }
}
