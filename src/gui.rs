use crate::config::{AppConfig, AppRule, ColorRgb, IconStyle, PRESET_COLORS};
use crate::detector::{
    evaluate_rules, is_noisy_system_process, list_running_processes, process_matches_rule,
    RunningProcess,
};
use crate::icon::render_tray_rgba;
use crate::platform::{is_autostart_enabled, set_autostart};
use crate::ui_shared::open_config_folder;
use crate::updater::{
    check_for_update, download_and_install, UpdateInfo, CURRENT_VERSION, GITHUB_REPO,
};
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Profiles,
    GamesAndApps,
    Updates,
}

enum UpdateMsg {
    Checked(Result<Option<UpdateInfo>, String>),
    Installed(Result<bool, String>),
}

struct SettingsApp {
    config: AppConfig,
    tab: Tab,
    autostart: bool,
    status_toast: Option<(String, Instant)>,

    // Games & Apps tab state
    running_procs: Vec<RunningProcess>,
    last_proc_scan: Instant,
    proc_filter: String,
    show_system_procs: bool,
    manual_proc_input: String,
    manual_rule_profile: Option<u8>,

    // Updates tab state
    update_busy: bool,
    update_info: Option<UpdateInfo>,
    update_message: String,
    update_rx: Option<Receiver<UpdateMsg>>,
}

impl SettingsApp {
    fn new(config: AppConfig) -> Self {
        let running_procs = list_running_processes();
        Self {
            config,
            tab: Tab::Profiles,
            autostart: is_autostart_enabled(),
            status_toast: None,
            running_procs,
            last_proc_scan: Instant::now(),
            proc_filter: String::new(),
            show_system_procs: false,
            manual_proc_input: String::new(),
            manual_rule_profile: None,
            update_busy: false,
            update_info: None,
            update_message: "Clique para verificar atualizações no GitHub.".into(),
            update_rx: None,
        }
    }

    fn save_config(&mut self) {
        if let Err(e) = self.config.save() {
            self.set_toast(format!("Erro ao salvar: {e}"));
        } else {
            self.set_toast("Configurações salvas".into());
        }
    }

    fn set_toast(&mut self, msg: String) {
        self.status_toast = Some((msg, Instant::now()));
    }

    fn refresh_processes(&mut self) {
        self.running_procs = list_running_processes();
        self.last_proc_scan = Instant::now();
    }

    fn start_update_check(&mut self) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_message = "Consultando GitHub Releases...".into();
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let res = check_for_update();
            let _ = tx.send(UpdateMsg::Checked(res));
        });
    }

    fn start_update_install(&mut self, info: UpdateInfo) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_message = format!("Baixando e instalando v{}...", info.version);
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let res = download_and_install(&info);
            let _ = tx.send(UpdateMsg::Installed(res));
        });
    }

    fn poll_update_channel(&mut self, ctx: &egui::Context) {
        let mut finished = false;
        let mut should_exit = false;
        if let Some(ref rx) = self.update_rx {
            if let Ok(msg) = rx.try_recv() {
                finished = true;
                self.update_busy = false;
                match msg {
                    UpdateMsg::Checked(Ok(Some(info))) => {
                        self.update_message = format!("Nova versão disponível: v{}!", info.version);
                        self.update_info = Some(info);
                    }
                    UpdateMsg::Checked(Ok(None)) => {
                        self.update_message =
                            format!("Você já está na versão mais recente (v{CURRENT_VERSION}).");
                        self.update_info = None;
                    }
                    UpdateMsg::Checked(Err(e)) => {
                        self.update_message = format!("Erro ao verificar: {e}");
                    }
                    UpdateMsg::Installed(Ok(restart)) => {
                        self.update_message =
                            "Atualização iniciada! O aplicativo será reiniciado.".into();
                        should_exit = restart;
                    }
                    UpdateMsg::Installed(Err(e)) => {
                        self.update_message = format!("Erro ao instalar atualização: {e}");
                    }
                }
            }
        }
        if finished {
            self.update_rx = None;
        }
        if should_exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn profile_label(&self, idx: u8) -> String {
        format!("{} (#{})", self.config.profile_name(idx), idx + 1)
    }

    fn draw_profile_selector(
        ui: &mut egui::Ui,
        id: &str,
        config: &AppConfig,
        selected: &mut u8,
    ) -> bool {
        let mut changed = false;
        let current_color = to_color32(config.profile_color(*selected));
        let current_label = format!("{} (Perfil {})", config.profile_name(*selected), *selected + 1);

        ui.horizontal(|ui| {
            draw_color_dot(ui, current_color, 10.0);
            egui::ComboBox::from_id_salt(id)
                .selected_text(current_label)
                .width(195.0)
                .show_ui(ui, |ui| {
                    for i in 0..config.profile_count() {
                        let idx = i as u8;
                        let name = format!("{} (Perfil {})", config.profile_name(idx), idx + 1);
                        if ui.selectable_value(selected, idx, name).changed() {
                            changed = true;
                        }
                    }
                });
        });
        changed
    }

    fn render_profiles_tab(&mut self, ui: &mut egui::Ui) {
        let mut dirty = false;

        // Card 1: Desktop & Games default profiles
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Perfis Padrão da Automação")
                    .size(14.5)
                    .strong()
                    .color(Color32::from_rgb(241, 245, 249)),
            );
            ui.label(
                RichText::new("Escolha qual perfil é usado normalmente no Desktop e qual assume automaticamente quando um jogo abrir.")
                    .size(12.0)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
            ui.add_space(10.0);

            egui::Grid::new("default_profiles_grid")
                .num_columns(2)
                .spacing([24.0, 10.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Perfil para Desktop:").strong());
                    let mut desktop = self.config.desktop_profile;
                    if Self::draw_profile_selector(ui, "desktop_prof_cb", &self.config, &mut desktop)
                    {
                        self.config.desktop_profile = desktop;
                        dirty = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Perfil para Games:").strong());
                    let mut game = self.config.game_profile;
                    if Self::draw_profile_selector(ui, "game_prof_cb", &self.config, &mut game) {
                        self.config.game_profile = game;
                        dirty = true;
                    }
                    ui.end_row();
                });
        });

        ui.add_space(10.0);

        // Card 2: Profiles list (name + color)
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Personalizar Perfis e Cores")
                    .size(14.5)
                    .strong()
                    .color(Color32::from_rgb(241, 245, 249)),
            );
            ui.add_space(8.0);

            let count = self.config.profile_count();
            for i in 0..count {
                let idx = i as u8;
                let c = self.config.profile_color(idx);
                let mut rgb = [c.r, c.g, c.b];
                let mut name = self.config.profile_name(idx);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("#{}", idx + 1))
                            .strong()
                            .color(Color32::from_rgb(148, 163, 184)),
                    );

                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        let new_hex = ColorRgb::new(rgb[0], rgb[1], rgb[2]).to_hex();
                        self.config.set_profile_color(idx, &new_hex);
                        dirty = true;
                    }

                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut name)
                            .desired_width(155.0)
                            .hint_text(format!("Perfil {}", idx + 1)),
                    );
                    if resp.changed() {
                        self.config.set_profile_name(idx, name);
                        dirty = true;
                    }

                    // Compact preset color dots
                    for &(_, hex) in PRESET_COLORS.iter().take(7) {
                        if let Some(p_col) = ColorRgb::from_hex(hex) {
                            let is_sel = p_col == c;
                            if color_swatch_button(ui, to_color32(p_col), is_sel).clicked() {
                                self.config.set_profile_color(idx, hex);
                                dirty = true;
                            }
                        }
                    }

                    // Role pills
                    if self.config.desktop_profile == idx {
                        badge_pill(ui, "Desktop", Color32::from_rgb(30, 58, 138), Color32::from_rgb(147, 197, 253));
                    }
                    if self.config.game_profile == idx {
                        badge_pill(ui, "Games", Color32::from_rgb(127, 29, 29), Color32::from_rgb(252, 165, 165));
                    }
                });
                if i + 1 < count {
                    ui.add_space(5.0);
                }
            }
        });

        ui.add_space(10.0);

        // Card 3: Appearance & System
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Aparência e Sistema")
                    .size(14.5)
                    .strong()
                    .color(Color32::from_rgb(241, 245, 249)),
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label("Estilo do ícone:");
                if ui
                    .selectable_value(
                        &mut self.config.icon_style,
                        IconStyle::MouseRing,
                        "Mouse ATK + Anel",
                    )
                    .changed()
                {
                    dirty = true;
                }
                if ui
                    .selectable_value(
                        &mut self.config.icon_style,
                        IconStyle::MinimalBadge,
                        "Badge Minimalista",
                    )
                    .changed()
                {
                    dirty = true;
                }
            });

            ui.add_space(6.0);
            if ui
                .checkbox(&mut self.config.show_battery_ring, "Exibir anel circular de bateria no ícone")
                .changed()
            {
                dirty = true;
            }

            #[cfg(target_os = "linux")]
            {
                if ui
                    .checkbox(&mut self.config.show_osd, "Mostrar OSD nativo do KDE ao trocar de perfil")
                    .changed()
                {
                    dirty = true;
                }
                if ui
                    .checkbox(&mut self.config.low_battery_notify, "Notificar quando a bateria atingir ≤ 15%")
                    .changed()
                {
                    dirty = true;
                }
            }

            if ui
                .checkbox(&mut self.autostart, "Iniciar automaticamente com o sistema")
                .changed()
            {
                if let Err(e) = set_autostart(self.autostart) {
                    self.autostart = is_autostart_enabled();
                    self.set_toast(format!("Autostart: {e}"));
                } else {
                    self.set_toast("Autostart atualizado".into());
                }
            }
        });

        if dirty {
            self.save_config();
        }
    }

    fn render_games_tab(&mut self, ui: &mut egui::Ui) {
        let mut dirty = false;

        // Auto-refresh running processes every 4s while on this tab
        if self.last_proc_scan.elapsed() >= Duration::from_secs(4) {
            self.refresh_processes();
        }

        // Card 1: Master switches & live detection status
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Troca Automática por Jogo / Aplicativo")
                        .size(14.5)
                        .strong()
                        .color(Color32::from_rgb(241, 245, 249)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻ Atualizar").clicked() {
                        self.refresh_processes();
                    }
                });
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                if ui
                    .checkbox(
                        &mut self.config.auto_switch_enabled,
                        "Ativar troca automática de perfil",
                    )
                    .changed()
                {
                    dirty = true;
                }
                ui.add_space(16.0);
                ui.add_enabled_ui(self.config.auto_switch_enabled, |ui| {
                    if ui
                        .checkbox(
                            &mut self.config.auto_detect_games,
                            "Detectar jogos automaticamente (Steam, Epic, Riot, Wine/Proton...)",
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                });
            });

            ui.add_space(6.0);
            match evaluate_rules(&self.config, &self.running_procs) {
                Some(m) => {
                    let target_name = self.profile_label(m.target_profile);
                    let kind = if m.is_custom_rule {
                        "Regra personalizada"
                    } else {
                        "Jogo detectado"
                    };
                    ui.horizontal(|ui| {
                        badge_pill(
                            ui,
                            "ATIVO",
                            Color32::from_rgb(20, 83, 45),
                            Color32::from_rgb(134, 239, 172),
                        );
                        ui.label(
                            RichText::new(format!("{kind}: {}  →  {target_name}", m.display_name))
                                .color(Color32::from_rgb(226, 232, 240)),
                        );
                    });
                }
                None => {
                    let desktop_name = self.profile_label(self.config.desktop_profile);
                    ui.horizontal(|ui| {
                        badge_pill(
                            ui,
                            "DESKTOP",
                            Color32::from_rgb(30, 41, 59),
                            Color32::from_rgb(148, 163, 184),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Nenhum jogo/regra aberto agora  →  {desktop_name}"
                            ))
                            .color(Color32::from_rgb(148, 163, 184)),
                        );
                    });
                }
            }
        });

        ui.add_space(10.0);

        // Card 2: Custom Rules
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Regras Personalizadas (Jogos ou Programas Específicos)")
                    .size(14.0)
                    .strong()
                    .color(Color32::from_rgb(241, 245, 249)),
            );
            ui.add_space(6.0);

            // Manual add row
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.manual_proc_input)
                        .desired_width(210.0)
                        .hint_text("ex: cs2.exe, valorant, blender..."),
                );

                let selected_text = match self.manual_rule_profile {
                    None => format!(
                        "Perfil para Games ({})",
                        self.config.profile_name(self.config.game_profile)
                    ),
                    Some(idx) => self.profile_label(idx),
                };
                egui::ComboBox::from_id_salt("manual_rule_profile_cb")
                    .selected_text(selected_text)
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.manual_rule_profile,
                            None,
                            format!(
                                "Perfil para Games ({})",
                                self.config.profile_name(self.config.game_profile)
                            ),
                        );
                        for i in 0..self.config.profile_count() {
                            let idx = i as u8;
                            let label = self.profile_label(idx);
                            ui.selectable_value(&mut self.manual_rule_profile, Some(idx), label);
                        }
                    });

                let can_add = !self.manual_proc_input.trim().is_empty();
                if ui
                    .add_enabled(can_add, egui::Button::new("+ Adicionar"))
                    .clicked()
                {
                    let proc_name = self.manual_proc_input.trim().to_string();
                    if !self
                        .config
                        .app_rules
                        .iter()
                        .any(|r| process_matches_rule(&r.process_name, &proc_name))
                    {
                        self.config.app_rules.push(AppRule {
                            display_name: proc_name.clone(),
                            process_name: proc_name,
                            profile: self.manual_rule_profile,
                            enabled: true,
                        });
                        self.manual_proc_input.clear();
                        dirty = true;
                    }
                }
            });

            ui.add_space(6.0);

            if self.config.app_rules.is_empty() {
                ui.label(
                    RichText::new("Nenhuma regra personalizada ainda. Adicione acima ou escolha um programa aberto abaixo.")
                        .size(12.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
            } else {
                let mut remove_idx: Option<usize> = None;
                let profile_count = self.config.profile_count();
                let game_prof_name = self.config.profile_name(self.config.game_profile);
                let prof_names: Vec<String> = (0..profile_count)
                    .map(|i| self.profile_label(i as u8))
                    .collect();

                egui::ScrollArea::vertical()
                    .id_salt("custom_rules_scroll")
                    .max_height(120.0)
                    .show(ui, |ui| {
                        for (idx, rule) in self.config.app_rules.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut rule.enabled, "").changed() {
                                    dirty = true;
                                }
                                ui.label(RichText::new(&rule.process_name).strong());

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("✕").clicked() {
                                            remove_idx = Some(idx);
                                        }

                                        let cur_txt = match rule.profile {
                                            None => format!("Perfil Games ({game_prof_name})"),
                                            Some(p) => prof_names
                                                .get(p as usize)
                                                .cloned()
                                                .unwrap_or_else(|| format!("Perfil {}", p + 1)),
                                        };
                                        egui::ComboBox::from_id_salt(("rule_prof", idx))
                                            .selected_text(cur_txt)
                                            .width(175.0)
                                            .show_ui(ui, |ui| {
                                                if ui
                                                    .selectable_value(
                                                        &mut rule.profile,
                                                        None,
                                                        format!("Perfil Games ({game_prof_name})"),
                                                    )
                                                    .changed()
                                                {
                                                    dirty = true;
                                                }
                                                for (pi, pname) in prof_names.iter().enumerate() {
                                                    if ui
                                                        .selectable_value(
                                                            &mut rule.profile,
                                                            Some(pi as u8),
                                                            pname,
                                                        )
                                                        .changed()
                                                    {
                                                        dirty = true;
                                                    }
                                                }
                                            });
                                    },
                                );
                            });
                        }
                    });

                if let Some(rm) = remove_idx {
                    self.config.app_rules.remove(rm);
                    dirty = true;
                }
            }
        });

        ui.add_space(10.0);

        // Card 3: Running programs picker
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Programas Abertos Agora")
                        .size(14.0)
                        .strong()
                        .color(Color32::from_rgb(241, 245, 249)),
                );
                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.proc_filter)
                        .desired_width(180.0)
                        .hint_text("Filtrar por nome..."),
                );
                ui.checkbox(&mut self.show_system_procs, "Sistema");
            });
            ui.add_space(6.0);

            let filter = self.proc_filter.trim().to_ascii_lowercase();
            let procs_snapshot = self.running_procs.clone();

            egui::ScrollArea::vertical()
                .id_salt("running_procs_scroll")
                .max_height(155.0)
                .show(ui, |ui| {
                    let mut shown = 0usize;
                    for proc in &procs_snapshot {
                        if !self.show_system_procs
                            && !proc.is_auto_game
                            && is_noisy_system_process(&proc.name)
                        {
                            continue;
                        }
                        if !filter.is_empty()
                            && !proc.name.to_ascii_lowercase().contains(&filter)
                            && !proc.path.to_ascii_lowercase().contains(&filter)
                        {
                            continue;
                        }
                        shown += 1;

                        let already_rule = self
                            .config
                            .app_rules
                            .iter()
                            .any(|r| process_matches_rule(&r.process_name, &proc.name));
                        let already_ignored = self
                            .config
                            .ignored_processes
                            .iter()
                            .any(|i| process_matches_rule(i, &proc.name));

                        ui.horizontal(|ui| {
                            if proc.is_auto_game && !already_ignored {
                                badge_pill(
                                    ui,
                                    "JOGO",
                                    Color32::from_rgb(20, 83, 45),
                                    Color32::from_rgb(134, 239, 172),
                                );
                            }
                            let label = ui.label(RichText::new(&proc.name).color(
                                if already_rule {
                                    Color32::from_rgb(147, 197, 253)
                                } else {
                                    Color32::from_rgb(226, 232, 240)
                                },
                            ));
                            if !proc.path.is_empty() {
                                label.on_hover_text(&proc.path);
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if already_rule {
                                        ui.label(
                                            RichText::new("Adicionado")
                                                .size(11.5)
                                                .color(Color32::from_rgb(96, 165, 250)),
                                        );
                                    } else if ui.small_button("+ Regra").clicked() {
                                        self.config.app_rules.push(AppRule {
                                            process_name: proc.name.clone(),
                                            display_name: proc.name.clone(),
                                            profile: None,
                                            enabled: true,
                                        });
                                        dirty = true;
                                    }

                                    if proc.is_auto_game && !already_ignored {
                                        if ui.small_button("Ignorar").clicked() {
                                            self.config.ignored_processes.push(proc.name.clone());
                                            dirty = true;
                                        }
                                    } else if already_ignored {
                                        if ui.small_button("Restaurar").clicked() {
                                            self.config
                                                .ignored_processes
                                                .retain(|i| !process_matches_rule(i, &proc.name));
                                            dirty = true;
                                        }
                                    }
                                },
                            );
                        });
                    }
                    if shown == 0 {
                        ui.label(
                            RichText::new("Nenhum processo encontrado com este filtro.")
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                    }
                });
        });

        if dirty {
            self.save_config();
        }
    }

    fn render_updates_tab(&mut self, ui: &mut egui::Ui) {
        let mut dirty = false;

        card_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("Atualização Automática (GitHub Releases)")
                    .size(14.5)
                    .strong()
                    .color(Color32::from_rgb(241, 245, 249)),
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label("Versão instalada:");
                badge_pill(
                    ui,
                    &format!("v{CURRENT_VERSION}"),
                    Color32::from_rgb(30, 58, 138),
                    Color32::from_rgb(191, 219, 254),
                );
            });

            ui.add_space(6.0);
            if ui
                .checkbox(
                    &mut self.config.auto_update,
                    "Baixar e instalar atualizações automaticamente quando disponíveis",
                )
                .changed()
            {
                dirty = true;
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !self.update_busy,
                        egui::Button::new("Verificar atualizações agora"),
                    )
                    .clicked()
                {
                    self.start_update_check();
                }

                if let Some(info) = self.update_info.clone() {
                    if ui
                        .add_enabled(
                            !self.update_busy,
                            egui::Button::new(
                                RichText::new(format!("⬇ Instalar v{}", info.version))
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(Color32::from_rgb(37, 99, 235)),
                        )
                        .clicked()
                    {
                        self.start_update_install(info);
                    }
                }
            });

            ui.add_space(8.0);
            ui.label(
                RichText::new(&self.update_message)
                    .size(12.5)
                    .color(Color32::from_rgb(148, 163, 184)),
            );

            if let Some(ref info) = self.update_info {
                if !info.notes.trim().is_empty() {
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgb(12, 17, 27))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(info.notes.trim())
                                    .size(12.0)
                                    .color(Color32::from_rgb(203, 213, 225)),
                            );
                        });
                }
            }
        });

        ui.add_space(10.0);

        card_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("Instalação & Arquivos")
                    .size(14.5)
                    .strong()
                    .color(Color32::from_rgb(241, 245, 249)),
            );
            ui.add_space(8.0);

            let exe_path = std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "Desconhecido".into());
            let cfg_path = AppConfig::config_path().display().to_string();

            ui.label(
                RichText::new(format!("Executável: {exe_path}"))
                    .size(12.0)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
            ui.label(
                RichText::new(format!("Configuração: {cfg_path}"))
                    .size(12.0)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
            ui.label(
                RichText::new(format!("Repositório: https://github.com/{GITHUB_REPO}"))
                    .size(12.0)
                    .color(Color32::from_rgb(148, 163, 184)),
            );

            ui.add_space(8.0);
            if ui.button("Abrir pasta de configuração").clicked() {
                open_config_folder();
            }
        });

        if dirty {
            self.save_config();
        }
    }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_update_channel(ctx);

        // Request gentle periodic repaint only while waiting on async update check
        if self.update_busy {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        // Top navigation bar
        egui::TopBottomPanel::top("top_bar")
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(14, 19, 30))
                    .inner_margin(Margin::symmetric(16, 12))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 59))),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("ATK Status")
                                    .size(18.0)
                                    .strong()
                                    .color(Color32::from_rgb(248, 250, 252)),
                            );
                            badge_pill(
                                ui,
                                &format!("v{CURRENT_VERSION}"),
                                Color32::from_rgb(30, 41, 59),
                                Color32::from_rgb(148, 163, 184),
                            );
                        });
                        ui.label(
                            RichText::new("ATK A9 Ultra Max 2.0 • Perfis, Jogos e Atualizações")
                                .size(11.5)
                                .color(Color32::from_rgb(100, 116, 139)),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        tab_button(ui, &mut self.tab, Tab::Updates, "Atualizações");
                        tab_button(ui, &mut self.tab, Tab::GamesAndApps, "Jogos & Apps");
                        tab_button(ui, &mut self.tab, Tab::Profiles, "Perfis & Cores");
                    });
                });
            });

        // Subtle footer toast bar
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(12, 16, 26))
                    .inner_margin(Margin::symmetric(16, 7))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(26, 34, 50))),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let toast_txt = self
                        .status_toast
                        .as_ref()
                        .filter(|(_, t)| t.elapsed() < Duration::from_secs(4))
                        .map(|(s, _)| s.as_str())
                        .unwrap_or("Alterações aplicadas automaticamente ao ícone da bandeja.");
                    ui.label(
                        RichText::new(toast_txt)
                            .size(11.5)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Fechar").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(15, 20, 30))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Profiles => self.render_profiles_tab(ui),
                    Tab::GamesAndApps => self.render_games_tab(ui),
                    Tab::Updates => self.render_updates_tab(ui),
                });
            });
    }
}

fn to_color32(c: ColorRgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

fn card_frame() -> Frame {
    Frame::new()
        .fill(Color32::from_rgb(22, 29, 43))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 49, 71)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
}

fn badge_pill(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

fn tab_button(ui: &mut egui::Ui, current: &mut Tab, target: Tab, label: &str) {
    let active = *current == target;
    let fill = if active {
        Color32::from_rgb(37, 99, 235)
    } else {
        Color32::from_rgb(24, 32, 48)
    };
    let text_col = if active {
        Color32::WHITE
    } else {
        Color32::from_rgb(148, 163, 184)
    };
    let btn = egui::Button::new(RichText::new(label).size(12.5).color(text_col))
        .fill(fill)
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(98.0, 28.0));
    if ui.add(btn).clicked() {
        *current = target;
    }
}

fn draw_color_dot(ui: &mut egui::Ui, color: Color32, diameter: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), egui::Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), diameter * 0.5, color);
}

fn color_swatch_button(ui: &mut egui::Ui, color: Color32, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::click());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 7.5, color);
    if selected {
        painter.circle_stroke(rect.center(), 8.2, Stroke::new(1.8_f32, Color32::WHITE));
    } else if resp.hovered() {
        painter.circle_stroke(
            rect.center(),
            8.2,
            Stroke::new(1.2_f32, Color32::from_rgb(203, 213, 225)),
        );
    }
    resp
}

pub fn run_settings_gui(config: AppConfig) -> Result<(), String> {
    let icon_rgba = render_tray_rgba(
        config.icon_style,
        config.profile_color(config.desktop_profile),
        '1',
        true,
        false,
        None,
        false,
        64,
    );
    let app_icon = egui::IconData {
        rgba: icon_rgba,
        width: 64,
        height: 64,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("atk-status")
            .with_title("ATK Status — Configurações")
            .with_inner_size([740.0, 560.0])
            .with_min_inner_size([620.0, 460.0])
            .with_icon(app_icon),
        ..Default::default()
    };

    eframe::run_native(
        "ATK Status",
        options,
        Box::new(move |cc| {
            let mut visuals = egui::Visuals::dark();
            visuals.window_fill = Color32::from_rgb(15, 20, 30);
            visuals.panel_fill = Color32::from_rgb(15, 20, 30);
            visuals.selection.bg_fill = Color32::from_rgb(37, 99, 235);
            cc.egui_ctx.set_visuals(visuals);
            Ok(Box::new(SettingsApp::new(config)))
        }),
    )
    .map_err(|e| format!("Falha ao abrir janela de configurações: {e}"))
}
