use crate::config::{AppConfig, ColorRgb, IconStyle, PRESET_COLORS};
use crate::i18n::{preset_color_name, tr, Lang};
use crate::icon::{render_color_swatch_png, MULTI_DPI_SIZES, TOOLTIP_ICON_SIZE};
use crate::platform::{
    is_autostart_enabled, launch_settings_window, notify_info, notify_low_battery,
    pick_custom_color, prompt_rename_profile, set_autostart, show_kde_osd,
};
use crate::protocol::MouseState;
use crate::ui_shared::{
    battery_breeze_icon, format_battery_row, format_device_header, format_osd_text, format_tooltip,
    open_config_folder, render_state_icon_argb32,
};
use crate::worker::{spawn_hid_worker, WorkerCommand, WorkerEvent};
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{Category, Icon, MenuItem, Status, ToolTip, Tray};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};

struct AtkTray {
    config: AppConfig,
    state: MouseState,
    cached_icons: Vec<Icon>,
    cached_tooltip_icon: Vec<Icon>,
    autostart: bool,
    low_battery_notified: bool,
    worker_tx: Sender<WorkerCommand>,
    handle: Option<Handle<Self>>,
    quit_signal: Arc<(Mutex<bool>, Condvar)>,
}

impl AtkTray {
    fn new(
        config: AppConfig,
        worker_tx: Sender<WorkerCommand>,
        quit_signal: Arc<(Mutex<bool>, Condvar)>,
    ) -> Self {
        let state = MouseState::default();
        let mut tray = Self {
            config,
            state,
            cached_icons: Vec::new(),
            cached_tooltip_icon: Vec::new(),
            autostart: is_autostart_enabled(),
            low_battery_notified: false,
            worker_tx,
            handle: None,
            quit_signal,
        };
        tray.refresh_icons();
        tray
    }

    fn refresh_icons(&mut self) {
        self.cached_icons = MULTI_DPI_SIZES
            .iter()
            .map(|&size| Icon {
                width: size as i32,
                height: size as i32,
                data: render_state_icon_argb32(&self.config, &self.state, size),
            })
            .collect();

        self.cached_tooltip_icon = vec![Icon {
            width: TOOLTIP_ICON_SIZE as i32,
            height: TOOLTIP_ICON_SIZE as i32,
            data: render_state_icon_argb32(&self.config, &self.state, TOOLTIP_ICON_SIZE),
        }];
    }

    fn active_profile(&self) -> u8 {
        self.state.profile.unwrap_or(0)
    }

    fn apply_mouse_update(&mut self, new_state: MouseState) {
        let prev_profile = self.state.profile;
        let prev_connected = self.state.connected;
        self.state = new_state;
        self.refresh_icons();

        if self.config.show_osd && prev_connected && self.state.connected {
            if let (Some(old_p), Some(new_p)) = (prev_profile, self.state.profile) {
                if old_p != new_p {
                    let osd_text = format_osd_text(&self.config, &self.state);
                    show_kde_osd("input-mouse", &osd_text);
                }
            }
        }

        if let Some(bat) = self.state.battery {
            if bat.charging || bat.level > 20 {
                self.low_battery_notified = false;
            } else if self.config.low_battery_notify
                && bat.level <= 15
                && !self.low_battery_notified
            {
                self.low_battery_notified = true;
                notify_low_battery(bat.level, self.config.lang());
            }
        }
    }

    fn apply_reloaded_config(&mut self, new_cfg: AppConfig) {
        self.config = new_cfg;
        self.autostart = is_autostart_enabled();
        self.refresh_icons();
    }
}

impl Tray for AtkTray {
    fn id(&self) -> String {
        "atk-status".into()
    }

    fn category(&self) -> Category {
        Category::Hardware
    }

    fn status(&self) -> Status {
        Status::Active
    }

    fn title(&self) -> String {
        "ATK A9 Ultra Max 2.0".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        self.cached_icons.clone()
    }

    fn tool_tip(&self) -> ToolTip {
        let (title, description) = format_tooltip(&self.config, &self.state);
        ToolTip {
            icon_name: String::new(),
            icon_pixmap: self.cached_tooltip_icon.clone(),
            title,
            description,
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.worker_tx.send(WorkerCommand::RefreshNow);
        if self.config.show_osd {
            let text = format_osd_text(&self.config, &self.state);
            show_kde_osd("input-mouse", &text);
        }
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        if !self.state.connected {
            return;
        }
        let count = self.config.profile_count() as u8;
        let next = (self.active_profile() + 1) % count;
        let _ = self.worker_tx.send(WorkerCommand::SetProfile(next));
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let lang = self.config.lang();
        let header = MenuItem::Standard(StandardItem {
            label: format_device_header(&self.state, lang),
            icon_name: "input-mouse".into(),
            enabled: false,
            ..Default::default()
        });

        let battery_row = MenuItem::Standard(StandardItem {
            label: format_battery_row(&self.state, lang),
            icon_name: battery_breeze_icon(self.state.battery, self.state.connected).into(),
            enabled: false,
            ..Default::default()
        });

        let active_idx = self.active_profile();
        let profile_count = self.config.profile_count();
        let mut items: Vec<MenuItem<Self>> = vec![header, battery_row];

        if let Some(ref app_name) = self.state.active_auto_app {
            items.push(MenuItem::Standard(StandardItem {
                label: format!("{}: {app_name}", tr(lang, "Modo auto ativo", "Auto mode active")),
                icon_name: "applications-games".into(),
                enabled: false,
                ..Default::default()
            }));
        }

        items.push(MenuItem::Separator);

        // Profile selector items with crisp colored circular swatch PNGs
        for i in 0..profile_count {
            let idx = i as u8;
            let is_active = self.state.profile == Some(idx);
            let color = self.config.profile_color(idx);
            let name = self.config.profile_name(idx);
            let mut tags = Vec::new();
            if self.config.desktop_profile == idx {
                tags.push("Desktop");
            }
            if self.config.game_profile == idx {
                tags.push("Games");
            }
            let tag_str = if tags.is_empty() {
                String::new()
            } else {
                format!(" [{}]", tags.join("/"))
            };
            let label = if is_active {
                format!("{name}{tag_str}  •  {}", tr(lang, "Ativo", "Active"))
            } else {
                format!("{name}{tag_str}")
            };
            items.push(MenuItem::Standard(StandardItem {
                label,
                icon_data: render_color_swatch_png(color, is_active),
                enabled: self.state.connected,
                activate: Box::new(move |this: &mut Self| {
                    let _ = this.worker_tx.send(WorkerCommand::SetProfile(idx));
                }),
                ..Default::default()
            }));
        }

        items.push(MenuItem::Separator);

        items.push(MenuItem::Standard(StandardItem {
            label: tr(
                lang,
                "Configurações (Perfis, Jogos, Bateria)...",
                "Settings (Profiles, Games, Battery)...",
            )
            .into(),
            icon_name: "configure".into(),
            activate: Box::new(|_this: &mut Self| {
                launch_settings_window();
            }),
            ..Default::default()
        }));

        items.push(MenuItem::Checkmark(CheckmarkItem {
            label: tr(lang, "Troca automática para jogos", "Auto-switch for games").into(),
            checked: self.config.auto_switch_enabled,
            activate: Box::new(|this: &mut Self| {
                this.config.auto_switch_enabled = !this.config.auto_switch_enabled;
                let _ = this.config.save();
                let _ = this
                    .worker_tx
                    .send(WorkerCommand::UpdateConfig(this.config.clone()));
            }),
            ..Default::default()
        }));

        // Customize current profile submenu
        let active_color = self.config.profile_color(active_idx);
        let active_hex = active_color.to_hex();
        let mut color_submenu_items: Vec<MenuItem<Self>> = PRESET_COLORS
            .iter()
            .map(|&(_name, hex)| {
                let hex_owned = hex.to_string();
                let swatch_rgb = ColorRgb::from_hex(hex).unwrap_or(active_color);
                let selected = active_hex.eq_ignore_ascii_case(hex);
                MenuItem::Standard(StandardItem {
                    label: preset_color_name(lang, hex).into(),
                    icon_data: render_color_swatch_png(swatch_rgb, selected),
                    activate: Box::new(move |this: &mut Self| {
                        let p = this.active_profile();
                        this.config.set_profile_color(p, &hex_owned);
                        let _ = this.config.save();
                        this.refresh_icons();
                        let _ = this
                            .worker_tx
                            .send(WorkerCommand::UpdateConfig(this.config.clone()));
                    }),
                    ..Default::default()
                })
            })
            .collect();

        color_submenu_items.push(MenuItem::Separator);

        color_submenu_items.push(MenuItem::Standard(StandardItem {
            label: tr(lang, "Escolher cor personalizada...", "Pick custom color...").into(),
            icon_name: "color-picker".into(),
            activate: Box::new(|this: &mut Self| {
                let Some(handle) = this.handle.clone() else {
                    return;
                };
                let p = this.active_profile();
                let current = this.config.profile_color(p);
                let title = format!(
                    "{} — {}",
                    tr(this.config.lang(), "Cor", "Color"),
                    this.config.profile_name(p)
                );
                std::thread::spawn(move || {
                    if let Some(chosen) = pick_custom_color(current, &title) {
                        let hex = chosen.to_hex();
                        let _ = handle.update(move |tray: &mut AtkTray| {
                            tray.config.set_profile_color(p, &hex);
                            let _ = tray.config.save();
                            tray.refresh_icons();
                            let _ = tray
                                .worker_tx
                                .send(WorkerCommand::UpdateConfig(tray.config.clone()));
                        });
                    }
                });
            }),
            ..Default::default()
        }));

        color_submenu_items.push(MenuItem::Standard(StandardItem {
            label: tr(lang, "Renomear perfil...", "Rename profile...").into(),
            icon_name: "edit-rename".into(),
            activate: Box::new(|this: &mut Self| {
                let Some(handle) = this.handle.clone() else {
                    return;
                };
                let p = this.active_profile();
                let current_name = this.config.profile_name(p);
                let lang = this.config.lang();
                std::thread::spawn(move || {
                    if let Some(new_name) = prompt_rename_profile(&current_name, p + 1, lang) {
                        let _ = handle.update(move |tray: &mut AtkTray| {
                            tray.config.set_profile_name(p, new_name);
                            let _ = tray.config.save();
                            let _ = tray
                                .worker_tx
                                .send(WorkerCommand::UpdateConfig(tray.config.clone()));
                        });
                    }
                });
            }),
            ..Default::default()
        }));

        items.push(MenuItem::SubMenu(SubMenu {
            label: format!(
                "{} ({})",
                tr(lang, "Cor e nome", "Color & name"),
                self.config.profile_name(active_idx)
            ),
            icon_name: "preferences-desktop-color".into(),
            submenu: color_submenu_items,
            ..Default::default()
        }));

        // Appearance & preferences submenu
        let style_selected = match self.config.icon_style {
            IconStyle::MouseRing => 0,
            IconStyle::MinimalBadge => 1,
        };
        let prefs_submenu = vec![
            MenuItem::RadioGroup(RadioGroup {
                selected: style_selected,
                select: Box::new(|this: &mut Self, idx| {
                    this.config.icon_style = if idx == 0 {
                        IconStyle::MouseRing
                    } else {
                        IconStyle::MinimalBadge
                    };
                    let _ = this.config.save();
                    this.refresh_icons();
                }),
                options: vec![
                    RadioItem {
                        label: tr(
                            lang,
                            "Ícone: Mouse ATK + Anel de Bateria",
                            "Icon: ATK Mouse + Battery Ring",
                        )
                        .into(),
                        ..Default::default()
                    },
                    RadioItem {
                        label: tr(lang, "Ícone: Badge Minimalista", "Icon: Minimal Badge").into(),
                        ..Default::default()
                    },
                ],
            }),
            MenuItem::Separator,
            MenuItem::Checkmark(CheckmarkItem {
                label: tr(lang, "Anel de bateria no ícone", "Battery ring on icon").into(),
                checked: self.config.show_battery_ring,
                activate: Box::new(|this: &mut Self| {
                    this.config.show_battery_ring = !this.config.show_battery_ring;
                    let _ = this.config.save();
                    this.refresh_icons();
                }),
                ..Default::default()
            }),
            MenuItem::Checkmark(CheckmarkItem {
                label: tr(lang, "OSD do KDE ao trocar perfil", "KDE OSD on profile switch").into(),
                checked: self.config.show_osd,
                activate: Box::new(|this: &mut Self| {
                    this.config.show_osd = !this.config.show_osd;
                    let _ = this.config.save();
                }),
                ..Default::default()
            }),
            MenuItem::Checkmark(CheckmarkItem {
                label: tr(lang, "Alertar bateria baixa (≤ 15%)", "Low battery alert (≤ 15%)")
                    .into(),
                checked: self.config.low_battery_notify,
                activate: Box::new(|this: &mut Self| {
                    this.config.low_battery_notify = !this.config.low_battery_notify;
                    let _ = this.config.save();
                }),
                ..Default::default()
            }),
            MenuItem::Checkmark(CheckmarkItem {
                label: tr(lang, "Atualização automática (GitHub)", "Auto-update (GitHub)").into(),
                checked: self.config.auto_update,
                activate: Box::new(|this: &mut Self| {
                    this.config.auto_update = !this.config.auto_update;
                    let _ = this.config.save();
                    let _ = this
                        .worker_tx
                        .send(WorkerCommand::UpdateConfig(this.config.clone()));
                }),
                ..Default::default()
            }),
            MenuItem::Checkmark(CheckmarkItem {
                label: tr(lang, "Iniciar com o sistema", "Start on login").into(),
                checked: self.autostart,
                activate: Box::new(|this: &mut Self| {
                    let target = !this.autostart;
                    if set_autostart(target).is_ok() {
                        this.autostart = target;
                    }
                }),
                ..Default::default()
            }),
            MenuItem::Separator,
            MenuItem::Standard(StandardItem {
                label: tr(lang, "Verificar atualizações agora", "Check for updates now").into(),
                icon_name: "system-software-update".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.worker_tx.send(WorkerCommand::CheckUpdateNow);
                }),
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: tr(lang, "Abrir pasta de configuração", "Open config folder").into(),
                icon_name: "document-edit".into(),
                activate: Box::new(|_this: &mut Self| {
                    open_config_folder();
                }),
                ..Default::default()
            }),
        ];

        items.push(MenuItem::SubMenu(SubMenu {
            label: tr(lang, "Aparência e preferências", "Appearance & preferences").into(),
            icon_name: "preferences-system".into(),
            submenu: prefs_submenu,
            ..Default::default()
        }));

        items.push(MenuItem::Standard(StandardItem {
            label: tr(lang, "Atualizar agora", "Refresh now").into(),
            icon_name: "view-refresh".into(),
            activate: Box::new(|this: &mut Self| {
                let _ = this.worker_tx.send(WorkerCommand::RefreshNow);
            }),
            ..Default::default()
        }));

        items.push(MenuItem::Separator);

        items.push(MenuItem::Standard(StandardItem {
            label: tr(lang, "Sair", "Quit").into(),
            icon_name: "application-exit".into(),
            activate: Box::new(|this: &mut Self| {
                let _ = this.worker_tx.send(WorkerCommand::Shutdown);
                let (lock, cvar) = &*this.quit_signal;
                let mut done = lock.lock().unwrap();
                *done = true;
                cvar.notify_all();
            }),
            ..Default::default()
        }));

        items
    }
}

pub fn run(config: AppConfig) -> Result<(), String> {
    let quit_signal = Arc::new((Mutex::new(false), Condvar::new()));
    let (tx_placeholder, _rx_unused) = std::sync::mpsc::channel::<WorkerCommand>();

    let tray = AtkTray::new(config.clone(), tx_placeholder, Arc::clone(&quit_signal));
    let handle = tray
        .spawn()
        .map_err(|e| format!("Falha ao registrar StatusNotifierItem no KDE/D-Bus: {e}"))?;

    let handle_for_worker = handle.clone();
    let quit_for_worker = Arc::clone(&quit_signal);
    let config_lang = config.lang();
    let worker_tx = spawn_hid_worker(config, move |ev| match ev {
        WorkerEvent::MouseUpdated(new_state) => {
            let _ = handle_for_worker.update(move |tray: &mut AtkTray| {
                tray.apply_mouse_update(new_state);
            });
        }
        WorkerEvent::ConfigReloaded(new_cfg) => {
            let _ = handle_for_worker.update(move |tray: &mut AtkTray| {
                tray.apply_reloaded_config(new_cfg);
            });
        }
        WorkerEvent::UpdateStatus(msg) => {
            notify_info(
                match config_lang {
                    Lang::Pt => "ATK Status — Atualização",
                    Lang::En => "ATK Status — Update",
                },
                &msg,
            );
        }
        WorkerEvent::ExitForUpdate => {
            let (lock, cvar) = &*quit_for_worker;
            let mut done = lock.lock().unwrap();
            *done = true;
            cvar.notify_all();
        }
    });

    let worker_tx_clone = worker_tx.clone();
    let handle_for_tray = handle.clone();
    let _ = handle.update(move |tray: &mut AtkTray| {
        tray.worker_tx = worker_tx_clone;
        tray.handle = Some(handle_for_tray);
    });

    let (lock, cvar) = &*quit_signal;
    let mut done = lock.lock().unwrap();
    while !*done {
        done = cvar.wait(done).unwrap();
    }

    let _ = worker_tx.send(WorkerCommand::Shutdown);
    handle.shutdown();
    Ok(())
}
