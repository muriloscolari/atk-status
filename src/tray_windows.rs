use crate::config::{AppConfig, ColorRgb, IconStyle, PRESET_COLORS};
use crate::i18n::{preset_color_name, tr};
use crate::icon::{render_color_swatch_rgba, SWATCH_SIZE};
use crate::platform::{
    apply_dark_mode_to_tray_windows, enable_windows_dark_menus, is_autostart_enabled,
    launch_settings_window, pick_custom_color, set_autostart, windows_small_icon_size,
};
use crate::protocol::MouseState;
use crate::ui_shared::{
    format_battery_row, format_device_header, format_tooltip, open_config_folder,
    render_state_icon_ico, render_state_icon_rgba,
};
use crate::worker::{spawn_hid_worker, WorkerCommand, WorkerEvent};
use std::sync::mpsc::Sender;
use tray_icon::menu::{
    CheckMenuItem, Icon as MenuIcon, IconMenuItem, Menu, MenuEvent, MenuId, MenuItem,
    PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

#[derive(Debug)]
enum UserEvent {
    MouseUpdated(MouseState),
    ConfigReloaded(AppConfig),
    ExitForUpdate,
    MenuAction(MenuEvent),
    CustomColorPicked { profile: u8, color: ColorRgb },
}

struct MenuHandles {
    menu: Menu,
    profile_ids: Vec<(u8, MenuId)>,
    color_ids: Vec<(String, MenuId)>,
    settings_id: MenuId,
    auto_switch_id: MenuId,
    custom_color_id: MenuId,
    style_mouse_id: MenuId,
    style_minimal_id: MenuId,
    toggle_ring_id: MenuId,
    auto_update_id: MenuId,
    check_update_id: MenuId,
    autostart_id: MenuId,
    open_cfg_id: MenuId,
    refresh_id: MenuId,
    quit_id: MenuId,
}

fn swatch_menu_icon(color: ColorRgb, selected: bool) -> Option<MenuIcon> {
    let rgba = render_color_swatch_rgba(color, selected);
    MenuIcon::from_rgba(rgba, SWATCH_SIZE, SWATCH_SIZE).ok()
}

fn build_menu(config: &AppConfig, state: &MouseState, autostart: bool) -> MenuHandles {
    let lang = config.lang();
    let menu = Menu::new();

    let header = MenuItem::new(format_device_header(state, lang), false, None);
    let battery = MenuItem::new(format_battery_row(state, lang), false, None);
    let _ = menu.append(&header);
    let _ = menu.append(&battery);
    if let Some(ref app_name) = state.active_auto_app {
        let auto_row = MenuItem::new(
            format!("{}: {app_name}", tr(lang, "Modo auto ativo", "Auto mode active")),
            false,
            None,
        );
        let _ = menu.append(&auto_row);
    }
    let _ = menu.append(&PredefinedMenuItem::separator());

    let profile_count = config.profile_count();
    let mut profile_ids = Vec::with_capacity(profile_count);
    for i in 0..profile_count {
        let idx = i as u8;
        let is_active = state.profile == Some(idx);
        let color = config.profile_color(idx);
        let name = config.profile_name(idx);
        let mut tags = Vec::new();
        if config.desktop_profile == idx {
            tags.push("Desktop");
        }
        if config.game_profile == idx {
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
        let item = IconMenuItem::new(
            label,
            state.connected,
            swatch_menu_icon(color, is_active),
            None,
        );
        profile_ids.push((idx, item.id().clone()));
        let _ = menu.append(&item);
    }

    let _ = menu.append(&PredefinedMenuItem::separator());

    let settings_item = MenuItem::new(
        tr(
            lang,
            "Configurações (Perfis, Jogos, Bateria)...",
            "Settings (Profiles, Games, Battery)...",
        ),
        true,
        None,
    );
    let settings_id = settings_item.id().clone();
    let _ = menu.append(&settings_item);

    let auto_switch_item = CheckMenuItem::new(
        tr(lang, "Troca automática para jogos", "Auto-switch for games"),
        true,
        config.auto_switch_enabled,
        None,
    );
    let auto_switch_id = auto_switch_item.id().clone();
    let _ = menu.append(&auto_switch_item);

    // Color customization submenu
    let active_idx = state.profile.unwrap_or(0);
    let active_color = config.profile_color(active_idx);
    let active_hex = active_color.to_hex();
    let color_submenu = Submenu::new(
        format!(
            "{} {}",
            tr(lang, "Cor do", "Color for"),
            config.profile_name(active_idx)
        ),
        true,
    );
    let mut color_ids = Vec::new();
    for &(_name, hex) in PRESET_COLORS {
        let rgb = ColorRgb::from_hex(hex).unwrap_or(active_color);
        let selected = active_hex.eq_ignore_ascii_case(hex);
        let item = IconMenuItem::new(
            preset_color_name(lang, hex),
            true,
            swatch_menu_icon(rgb, selected),
            None,
        );
        color_ids.push((hex.to_string(), item.id().clone()));
        let _ = color_submenu.append(&item);
    }
    let _ = color_submenu.append(&PredefinedMenuItem::separator());
    let custom_color = MenuItem::new(
        tr(lang, "Escolher cor personalizada...", "Pick custom color..."),
        true,
        None,
    );
    let custom_color_id = custom_color.id().clone();
    let _ = color_submenu.append(&custom_color);
    let _ = menu.append(&color_submenu);

    // Appearance & preferences submenu
    let prefs_submenu = Submenu::new(
        tr(lang, "Aparência e preferências", "Appearance & preferences"),
        true,
    );
    let style_mouse = CheckMenuItem::new(
        tr(
            lang,
            "Ícone: Mouse ATK + Anel de Bateria",
            "Icon: ATK Mouse + Battery Ring",
        ),
        true,
        config.icon_style == IconStyle::MouseRing,
        None,
    );
    let style_mouse_id = style_mouse.id().clone();
    let style_minimal = CheckMenuItem::new(
        tr(lang, "Ícone: Badge Minimalista", "Icon: Minimal Badge"),
        true,
        config.icon_style == IconStyle::MinimalBadge,
        None,
    );
    let style_minimal_id = style_minimal.id().clone();
    let _ = prefs_submenu.append(&style_mouse);
    let _ = prefs_submenu.append(&style_minimal);
    let _ = prefs_submenu.append(&PredefinedMenuItem::separator());

    let toggle_ring = CheckMenuItem::new(
        tr(lang, "Anel de bateria no ícone", "Battery ring on icon"),
        true,
        config.show_battery_ring,
        None,
    );
    let toggle_ring_id = toggle_ring.id().clone();
    let _ = prefs_submenu.append(&toggle_ring);

    let auto_update_item = CheckMenuItem::new(
        tr(lang, "Atualização automática (GitHub)", "Auto-update (GitHub)"),
        true,
        config.auto_update,
        None,
    );
    let auto_update_id = auto_update_item.id().clone();
    let _ = prefs_submenu.append(&auto_update_item);

    let autostart_item = CheckMenuItem::new(
        tr(lang, "Iniciar com o Windows", "Start with Windows"),
        true,
        autostart,
        None,
    );
    let autostart_id = autostart_item.id().clone();
    let _ = prefs_submenu.append(&autostart_item);

    let _ = prefs_submenu.append(&PredefinedMenuItem::separator());
    let check_update = MenuItem::new(
        tr(lang, "Verificar atualizações agora", "Check for updates now"),
        true,
        None,
    );
    let check_update_id = check_update.id().clone();
    let _ = prefs_submenu.append(&check_update);

    let open_cfg = MenuItem::new(
        tr(lang, "Abrir pasta de configuração", "Open config folder"),
        true,
        None,
    );
    let open_cfg_id = open_cfg.id().clone();
    let _ = prefs_submenu.append(&open_cfg);
    let _ = menu.append(&prefs_submenu);

    let refresh = MenuItem::new(tr(lang, "Atualizar agora", "Refresh now"), true, None);
    let refresh_id = refresh.id().clone();
    let _ = menu.append(&refresh);

    let _ = menu.append(&PredefinedMenuItem::separator());

    let quit = MenuItem::new(tr(lang, "Sair", "Quit"), true, None);
    let quit_id = quit.id().clone();
    let _ = menu.append(&quit);

    MenuHandles {
        menu,
        profile_ids,
        color_ids,
        settings_id,
        auto_switch_id,
        custom_color_id,
        style_mouse_id,
        style_minimal_id,
        toggle_ring_id,
        auto_update_id,
        check_update_id,
        autostart_id,
        open_cfg_id,
        refresh_id,
        quit_id,
    }
}

struct WindowsTrayApp {
    config: AppConfig,
    state: MouseState,
    autostart: bool,
    worker_tx: Sender<WorkerCommand>,
    proxy: EventLoopProxy<UserEvent>,
    tray_icon: Option<TrayIcon>,
    handles: Option<MenuHandles>,
}

fn build_tray_icon(config: &AppConfig, state: &MouseState) -> Option<Icon> {
    let (sm_cx, sm_cy) = windows_small_icon_size();
    let mut sizes = vec![16, 20, 24, 32, 48, 64];
    if !sizes.contains(&sm_cx) {
        sizes.push(sm_cx);
        sizes.sort_unstable();
    }

    // Load via native multi-size PNG-in-ICO (`LoadImageW`) to get exact SM_CXSMICON pixels
    // with lossless 32-bit alpha and bypass `tray-icon::Icon::from_rgba`'s CreateIcon AND-mask bug.
    if let Ok(ico_bytes) = render_state_icon_ico(config, state, &sizes) {
        let tmp_path = std::env::temp_dir().join(format!("atk-status-{}.ico", std::process::id()));
        if std::fs::write(&tmp_path, &ico_bytes).is_ok() {
            let loaded = Icon::from_path(&tmp_path, Some((sm_cx, sm_cy))).ok();
            let _ = std::fs::remove_file(&tmp_path);
            if loaded.is_some() {
                return loaded;
            }
        }
    }

    let rgba = render_state_icon_rgba(config, state, sm_cx);
    Icon::from_rgba(rgba, sm_cx, sm_cy).ok()
}

impl WindowsTrayApp {
    fn sync_tray(&mut self) {
        let icon = build_tray_icon(&self.config, &self.state);
        let (title, desc) = format_tooltip(&self.config, &self.state);
        let tooltip = format!("{title}\n{desc}");
        let handles = build_menu(&self.config, &self.state, self.autostart);

        if let Some(ref tray) = self.tray_icon {
            if let Some(ic) = icon {
                let _ = tray.set_icon(Some(ic));
            }
            let _ = tray.set_tooltip(Some(&tooltip));
            tray.set_menu(Some(Box::new(handles.menu.clone())));
        } else if let Some(ic) = icon {
            if let Ok(tray) = TrayIconBuilder::new()
                .with_menu(Box::new(handles.menu.clone()))
                .with_tooltip(&tooltip)
                .with_icon(ic)
                .build()
            {
                apply_dark_mode_to_tray_windows();
                self.tray_icon = Some(tray);
            }
        }
        self.handles = Some(handles);
    }
}

impl ApplicationHandler<UserEvent> for WindowsTrayApp {
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {
        if self.tray_icon.is_none() {
            self.sync_tray();
        }
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, _event: WindowEvent) {}

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::MouseUpdated(new_state) => {
                self.state = new_state;
                self.sync_tray();
            }
            UserEvent::ConfigReloaded(new_cfg) => {
                self.config = new_cfg;
                self.autostart = is_autostart_enabled();
                self.sync_tray();
            }
            UserEvent::ExitForUpdate => {
                let _ = self.worker_tx.send(WorkerCommand::Shutdown);
                self.tray_icon = None;
                event_loop.exit();
            }
            UserEvent::CustomColorPicked { profile, color } => {
                self.config.set_profile_color(profile, &color.to_hex());
                let _ = self.config.save();
                let _ = self
                    .worker_tx
                    .send(WorkerCommand::UpdateConfig(self.config.clone()));
                self.sync_tray();
            }
            UserEvent::MenuAction(ev) => {
                let Some(ref handles) = self.handles else {
                    return;
                };
                if ev.id == handles.quit_id {
                    let _ = self.worker_tx.send(WorkerCommand::Shutdown);
                    self.tray_icon = None;
                    event_loop.exit();
                    return;
                }
                if ev.id == handles.settings_id {
                    launch_settings_window();
                    return;
                }
                if ev.id == handles.auto_switch_id {
                    self.config.auto_switch_enabled = !self.config.auto_switch_enabled;
                    let _ = self.config.save();
                    let _ = self
                        .worker_tx
                        .send(WorkerCommand::UpdateConfig(self.config.clone()));
                    self.sync_tray();
                    return;
                }
                if ev.id == handles.auto_update_id {
                    self.config.auto_update = !self.config.auto_update;
                    let _ = self.config.save();
                    let _ = self
                        .worker_tx
                        .send(WorkerCommand::UpdateConfig(self.config.clone()));
                    self.sync_tray();
                    return;
                }
                if ev.id == handles.check_update_id {
                    let _ = self.worker_tx.send(WorkerCommand::CheckUpdateNow);
                    return;
                }
                if ev.id == handles.refresh_id {
                    let _ = self.worker_tx.send(WorkerCommand::RefreshNow);
                    return;
                }
                if ev.id == handles.open_cfg_id {
                    open_config_folder();
                    return;
                }
                if ev.id == handles.custom_color_id {
                    let p = self.state.profile.unwrap_or(0);
                    let current = self.config.profile_color(p);
                    let title = format!("Cor — {}", self.config.profile_name(p));
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        if let Some(color) = pick_custom_color(current, &title) {
                            let _ = proxy.send_event(UserEvent::CustomColorPicked {
                                profile: p,
                                color,
                            });
                        }
                    });
                    return;
                }
                if ev.id == handles.style_mouse_id {
                    self.config.icon_style = IconStyle::MouseRing;
                    let _ = self.config.save();
                    self.sync_tray();
                    return;
                }
                if ev.id == handles.style_minimal_id {
                    self.config.icon_style = IconStyle::MinimalBadge;
                    let _ = self.config.save();
                    self.sync_tray();
                    return;
                }
                if ev.id == handles.toggle_ring_id {
                    self.config.show_battery_ring = !self.config.show_battery_ring;
                    let _ = self.config.save();
                    self.sync_tray();
                    return;
                }
                if ev.id == handles.autostart_id {
                    let target = !self.autostart;
                    if set_autostart(target).is_ok() {
                        self.autostart = target;
                        self.sync_tray();
                    }
                    return;
                }
                if let Some(&(idx, _)) = handles
                    .profile_ids
                    .iter()
                    .find(|(_, id)| id == &ev.id)
                {
                    let _ = self.worker_tx.send(WorkerCommand::SetProfile(idx));
                    return;
                }
                if let Some((hex, _)) = handles.color_ids.iter().find(|(_, id)| id == &ev.id) {
                    let p = self.state.profile.unwrap_or(0);
                    self.config.set_profile_color(p, hex);
                    let _ = self.config.save();
                    let _ = self
                        .worker_tx
                        .send(WorkerCommand::UpdateConfig(self.config.clone()));
                    self.sync_tray();
                }
            }
        }
    }
}

pub fn run(config: AppConfig) -> Result<(), String> {
    enable_windows_dark_menus();

    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| format!("Falha ao criar event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);

    let proxy_hid = event_loop.create_proxy();
    let worker_tx = spawn_hid_worker(config.clone(), move |ev| match ev {
        WorkerEvent::MouseUpdated(state) => {
            let _ = proxy_hid.send_event(UserEvent::MouseUpdated(state));
        }
        WorkerEvent::ConfigReloaded(cfg) => {
            let _ = proxy_hid.send_event(UserEvent::ConfigReloaded(cfg));
        }
        WorkerEvent::ExitForUpdate => {
            let _ = proxy_hid.send_event(UserEvent::ExitForUpdate);
        }
        WorkerEvent::UpdateStatus(_) => {}
    });

    let proxy_menu = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(move |ev| {
        let _ = proxy_menu.send_event(UserEvent::MenuAction(ev));
    }));

    let mut app = WindowsTrayApp {
        config,
        state: MouseState::default(),
        autostart: is_autostart_enabled(),
        worker_tx,
        proxy: event_loop.create_proxy(),
        tray_icon: None,
        handles: None,
    };

    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("Erro no event loop: {e}"))
}
