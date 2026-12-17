use crate::config::{AppConfig, AppRule, ColorRgb, IconStyle, PRESET_COLORS};
use crate::detector::{
    evaluate_rules, is_noisy_system_process, list_running_processes, process_matches_rule,
    RunningProcess,
};
use crate::platform::{is_autostart_enabled, set_autostart};
use crate::ui_shared::open_config_folder;
use crate::updater::{
    check_for_update, download_and_install, UpdateInfo, CURRENT_VERSION, GITHUB_REPO,
};

use gpui::{
    div, prelude::FluentBuilder as _, px, rgb, size, AnyElement, App, AppContext as _, Context,
    Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render, Rgba,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, TitlebarOptions,
    Window, WindowBounds, WindowDecorations, WindowOptions,
};
use gpui_component::{
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState},
    h_flex,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement as _,
    select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState},
    switch::Switch,
    theme::{Theme, ThemeMode},
    v_flex, Disableable as _, Icon, IconName, IndexPath, Root, Sizable as _,
};
use gpui_kit_assets::Assets;
use std::time::{Duration, Instant};

// Deep Slate-Obsidian ATK Palette
const BG_APP: u32 = 0x0B0F17;
const BG_BAR: u32 = 0x0F1522;
const BG_CARD: u32 = 0x141C2B;
const BG_WELL: u32 = 0x0D1320;
const BG_ROW_HOVER: u32 = 0x1A2438;
const BORDER_SUBTLE: u32 = 0x1F2A3E;
const BORDER_CARD: u32 = 0x26344E;
const TEXT_PRIMARY: u32 = 0xF8FAFC;
const TEXT_SECONDARY: u32 = 0xCBD5E1;
const TEXT_MUTED: u32 = 0x94A3B8;
const TEXT_DIM: u32 = 0x64748B;
const ACCENT_BLUE: u32 = 0x3B82F6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Profiles,
    GamesAndApps,
    Updates,
}

impl SettingsTab {
    const ALL: [(Self, &'static str, IconName); 3] = [
        (Self::Profiles, "Perfis & Cores", IconName::Palette),
        (Self::GamesAndApps, "Jogos & Apps", IconName::Cpu),
        (Self::Updates, "Atualizações", IconName::RefreshCw),
    ];
}

#[derive(Clone, Debug, PartialEq)]
struct ProfileChoice {
    value: u8,
    label: SharedString,
    color: Hsla,
}

impl SelectItem for ProfileChoice {
    type Value = u8;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn display_title(&self) -> Option<AnyElement> {
        Some(
            h_flex()
                .items_center()
                .gap_2()
                .child(color_dot(self.color, 9.0))
                .child(div().text_sm().text_color(rgb(TEXT_PRIMARY)).child(self.label.clone()))
                .into_any_element(),
        )
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap_2()
            .child(color_dot(self.color, 9.0))
            .child(div().text_sm().child(self.label.clone()))
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

#[derive(Clone, Debug, PartialEq)]
struct RuleProfileChoice {
    value: Option<u8>,
    label: SharedString,
    color: Hsla,
}

impl SelectItem for RuleProfileChoice {
    type Value = Option<u8>;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn display_title(&self) -> Option<AnyElement> {
        Some(
            h_flex()
                .items_center()
                .gap_2()
                .child(color_dot(self.color, 9.0))
                .child(div().text_sm().text_color(rgb(TEXT_PRIMARY)).child(self.label.clone()))
                .into_any_element(),
        )
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap_2()
            .child(color_dot(self.color, 9.0))
            .child(div().text_sm().child(self.label.clone()))
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UpdateStatusKind {
    Idle,
    Checking,
    UpToDate,
    Available,
    Error,
}

struct SettingsView {
    config: AppConfig,
    tab: SettingsTab,
    autostart: bool,
    status_toast: Option<(SharedString, Instant)>,

    // Profile tab entities
    desktop_select: Entity<SelectState<SearchableVec<ProfileChoice>>>,
    game_select: Entity<SelectState<SearchableVec<ProfileChoice>>>,
    profile_name_inputs: Vec<Entity<InputState>>,
    profile_color_pickers: Vec<Entity<ColorPickerState>>,
    featured_colors: Vec<Hsla>,

    // Games & Apps tab entities
    running_procs: Vec<RunningProcess>,
    show_system_procs: bool,
    proc_filter_input: Entity<InputState>,
    manual_proc_input: Entity<InputState>,
    manual_rule_profile: Option<u8>,
    manual_rule_select: Entity<SelectState<SearchableVec<RuleProfileChoice>>>,
    rule_selects: Vec<Entity<SelectState<SearchableVec<RuleProfileChoice>>>>,
    rule_select_subs: Vec<Subscription>,

    // Updates tab state
    update_busy: bool,
    update_status: UpdateStatusKind,
    update_info: Option<UpdateInfo>,
    update_message: SharedString,

    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    fn new(config: AppConfig, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subscriptions = Vec::new();
        let profile_choices = Self::build_profile_choices(&config);
        let rule_choices = Self::build_rule_choices(&config);

        let desktop_idx = Some(IndexPath::default().row(config.desktop_profile as usize));
        let desktop_select = cx.new(|cx| {
            SelectState::new(SearchableVec::new(profile_choices.clone()), desktop_idx, window, cx)
        });
        subscriptions.push(cx.subscribe_in(
            &desktop_select,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ProfileChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(idx)) = event {
                    if this.config.desktop_profile != *idx {
                        this.config.desktop_profile = *idx;
                        this.save_config();
                        this.refresh_profile_selects(window, cx);
                        cx.notify();
                    }
                }
            },
        ));

        let game_idx = Some(IndexPath::default().row(config.game_profile as usize));
        let game_select = cx.new(|cx| {
            SelectState::new(SearchableVec::new(profile_choices.clone()), game_idx, window, cx)
        });
        subscriptions.push(cx.subscribe_in(
            &game_select,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ProfileChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(idx)) = event {
                    if this.config.game_profile != *idx {
                        this.config.game_profile = *idx;
                        this.save_config();
                        this.refresh_profile_selects(window, cx);
                        cx.notify();
                    }
                }
            },
        ));

        let featured_colors: Vec<Hsla> = PRESET_COLORS
            .iter()
            .filter_map(|&(_, hex)| ColorRgb::from_hex(hex).map(color_rgb_to_hsla))
            .collect();

        let count = config.profile_count();
        let mut profile_name_inputs = Vec::with_capacity(count);
        let mut profile_color_pickers = Vec::with_capacity(count);

        for i in 0..count {
            let idx = i as u8;
            let initial_name = config.profile_name(idx);
            let input_state = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(format!("Perfil {}", idx + 1))
                    .default_value(initial_name)
            });
            subscriptions.push(cx.subscribe_in(
                &input_state,
                window,
                move |this, state, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::Change | InputEvent::Blur | InputEvent::PressEnter { .. }) {
                        let new_name = state.read(cx).value().to_string();
                        if this.config.profile_name(idx) != new_name {
                            this.config.set_profile_name(idx, new_name);
                            this.save_config();
                            this.refresh_profile_selects(window, cx);
                            cx.notify();
                        }
                    }
                },
            ));
            profile_name_inputs.push(input_state);

            let initial_color = color_rgb_to_hsla(config.profile_color(idx));
            let picker_state = cx.new(|cx| ColorPickerState::new(window, cx).default_value(initial_color));
            subscriptions.push(cx.subscribe_in(
                &picker_state,
                window,
                move |this, _, event: &ColorPickerEvent, window, cx| {
                    if let ColorPickerEvent::Change(Some(hsla)) = event {
                        let hex = hsla_to_color_rgb(*hsla).to_hex();
                        if this.config.profile_color(idx).to_hex() != hex {
                            this.config.set_profile_color(idx, &hex);
                            this.save_config();
                            this.refresh_profile_selects(window, cx);
                            cx.notify();
                        }
                    }
                },
            ));
            profile_color_pickers.push(picker_state);
        }

        let proc_filter_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Filtrar por nome ou caminho...")
        });
        subscriptions.push(cx.subscribe_in(
            &proc_filter_input,
            window,
            |_this, _, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        ));

        let manual_proc_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("ex: cs2.exe, valorant, blender...")
        });
        subscriptions.push(cx.subscribe_in(
            &manual_proc_input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    this.add_manual_rule(window, cx);
                }
                _ => {}
            },
        ));

        let manual_rule_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(rule_choices.clone()),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        subscriptions.push(cx.subscribe_in(
            &manual_rule_select,
            window,
            |this, _, event: &SelectEvent<SearchableVec<RuleProfileChoice>>, _window, cx| {
                if let SelectEvent::Confirm(Some(val)) = event {
                    this.manual_rule_profile = *val;
                    cx.notify();
                }
            },
        ));

        let mut view = Self {
            config,
            tab: SettingsTab::Profiles,
            autostart: is_autostart_enabled(),
            status_toast: None,
            desktop_select,
            game_select,
            profile_name_inputs,
            profile_color_pickers,
            featured_colors,
            running_procs: list_running_processes(),
            show_system_procs: false,
            proc_filter_input,
            manual_proc_input,
            manual_rule_profile: None,
            manual_rule_select,
            rule_selects: Vec::new(),
            rule_select_subs: Vec::new(),
            update_busy: false,
            update_status: UpdateStatusKind::Idle,
            update_info: None,
            update_message: "Clique para verificar atualizações no GitHub.".into(),
            _subscriptions: subscriptions,
        };

        view.rebuild_rule_selects(window, cx);

        // Background gentle refresh of running processes every 4s while on Games & Apps tab
        cx.spawn(async move |weak, cx| loop {
            cx.background_executor().timer(Duration::from_secs(4)).await;
            let should_scan = weak
                .read_with(cx, |this, _| this.tab == SettingsTab::GamesAndApps)
                .unwrap_or(false);
            if should_scan {
                let procs = cx
                    .background_executor()
                    .spawn(async move { list_running_processes() })
                    .await;
                let updated = weak.update(cx, |this, cx| {
                    this.running_procs = procs;
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            } else if weak.upgrade().is_none() {
                break;
            }
        })
        .detach();

        view
    }

    fn build_profile_choices(config: &AppConfig) -> Vec<ProfileChoice> {
        (0..config.profile_count())
            .map(|i| {
                let idx = i as u8;
                ProfileChoice {
                    value: idx,
                    label: format!("{} (Perfil {})", config.profile_name(idx), idx + 1).into(),
                    color: color_rgb_to_hsla(config.profile_color(idx)),
                }
            })
            .collect()
    }

    fn build_rule_choices(config: &AppConfig) -> Vec<RuleProfileChoice> {
        let mut items = Vec::with_capacity(config.profile_count() + 1);
        items.push(RuleProfileChoice {
            value: None,
            label: format!(
                "Perfil Games ({})",
                config.profile_name(config.game_profile)
            )
            .into(),
            color: color_rgb_to_hsla(config.profile_color(config.game_profile)),
        });
        for i in 0..config.profile_count() {
            let idx = i as u8;
            items.push(RuleProfileChoice {
                value: Some(idx),
                label: format!("{} (#{})", config.profile_name(idx), idx + 1).into(),
                color: color_rgb_to_hsla(config.profile_color(idx)),
            });
        }
        items
    }

    fn rule_choice_row(val: Option<u8>) -> IndexPath {
        match val {
            None => IndexPath::default().row(0),
            Some(idx) => IndexPath::default().row(idx as usize + 1),
        }
    }

    fn refresh_profile_selects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choices = Self::build_profile_choices(&self.config);
        let rule_choices = Self::build_rule_choices(&self.config);

        let desktop_idx = Some(IndexPath::default().row(self.config.desktop_profile as usize));
        self.desktop_select.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(choices.clone()), window, cx);
            state.set_selected_index(desktop_idx, window, cx);
        });

        let game_idx = Some(IndexPath::default().row(self.config.game_profile as usize));
        self.game_select.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(choices), window, cx);
            state.set_selected_index(game_idx, window, cx);
        });

        let manual_row = Some(Self::rule_choice_row(self.manual_rule_profile));
        self.manual_rule_select.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(rule_choices.clone()), window, cx);
            state.set_selected_index(manual_row, window, cx);
        });

        for (i, select) in self.rule_selects.iter().enumerate() {
            if let Some(rule) = self.config.app_rules.get(i) {
                let row = Some(Self::rule_choice_row(rule.profile));
                select.update(cx, |state, cx| {
                    state.set_items(SearchableVec::new(rule_choices.clone()), window, cx);
                    state.set_selected_index(row, window, cx);
                });
            }
        }
    }

    fn rebuild_rule_selects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rule_selects.clear();
        self.rule_select_subs.clear();
        let rule_choices = Self::build_rule_choices(&self.config);

        for (idx, rule) in self.config.app_rules.iter().enumerate() {
            let row = Some(Self::rule_choice_row(rule.profile));
            let sel = cx.new(|cx| {
                SelectState::new(SearchableVec::new(rule_choices.clone()), row, window, cx)
            });
            let sub = cx.subscribe_in(
                &sel,
                window,
                move |this, _, event: &SelectEvent<SearchableVec<RuleProfileChoice>>, _window, cx| {
                    if let SelectEvent::Confirm(Some(val)) = event {
                        if let Some(r) = this.config.app_rules.get_mut(idx) {
                            if r.profile != *val {
                                r.profile = *val;
                                this.save_config();
                                cx.notify();
                            }
                        }
                    }
                },
            );
            self.rule_selects.push(sel);
            self.rule_select_subs.push(sub);
        }
    }

    fn save_config(&mut self) {
        if let Err(e) = self.config.save() {
            self.set_toast(format!("Erro ao salvar: {e}"));
        } else {
            self.set_toast("Configurações salvas e aplicadas ao ícone da bandeja.");
        }
    }

    fn set_toast(&mut self, msg: impl Into<SharedString>) {
        self.status_toast = Some((msg.into(), Instant::now()));
    }

    fn profile_label(&self, idx: u8) -> String {
        format!("{} (#{})", self.config.profile_name(idx), idx + 1)
    }

    fn refresh_processes(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            let procs = cx
                .background_executor()
                .spawn(async move { list_running_processes() })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.running_procs = procs;
                this.set_toast("Lista de processos atualizada.");
                cx.notify();
            });
        })
        .detach();
    }

    fn add_manual_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let proc_name = self.manual_proc_input.read(cx).value().trim().to_string();
        if proc_name.is_empty() {
            return;
        }
        if self
            .config
            .app_rules
            .iter()
            .any(|r| process_matches_rule(&r.process_name, &proc_name))
        {
            self.set_toast(format!("Já existe uma regra para {proc_name}."));
            cx.notify();
            return;
        }
        self.config.app_rules.push(AppRule {
            display_name: proc_name.clone(),
            process_name: proc_name,
            profile: self.manual_rule_profile,
            enabled: true,
        });
        self.manual_proc_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.rebuild_rule_selects(window, cx);
        self.save_config();
        cx.notify();
    }

    fn add_rule_for_process(&mut self, proc_name: String, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .config
            .app_rules
            .iter()
            .any(|r| process_matches_rule(&r.process_name, &proc_name))
        {
            return;
        }
        self.config.app_rules.push(AppRule {
            display_name: proc_name.clone(),
            process_name: proc_name,
            profile: None,
            enabled: true,
        });
        self.rebuild_rule_selects(window, cx);
        self.save_config();
        cx.notify();
    }

    fn remove_rule(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx < self.config.app_rules.len() {
            self.config.app_rules.remove(idx);
            self.rebuild_rule_selects(window, cx);
            self.save_config();
            cx.notify();
        }
    }

    fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_status = UpdateStatusKind::Checking;
        self.update_message = "Consultando GitHub Releases...".into();
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { check_for_update() })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.update_busy = false;
                match res {
                    Ok(Some(info)) => {
                        this.update_status = UpdateStatusKind::Available;
                        this.update_message =
                            format!("Nova versão disponível: v{}!", info.version).into();
                        this.update_info = Some(info);
                    }
                    Ok(None) => {
                        this.update_status = UpdateStatusKind::UpToDate;
                        this.update_message =
                            format!("Você já está na versão mais recente (v{CURRENT_VERSION}).")
                                .into();
                        this.update_info = None;
                    }
                    Err(e) => {
                        this.update_status = UpdateStatusKind::Error;
                        this.update_message = format!("Erro ao verificar: {e}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start_update_install(&mut self, info: UpdateInfo, cx: &mut Context<Self>) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_status = UpdateStatusKind::Checking;
        self.update_message = format!("Baixando e instalando v{}...", info.version).into();
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { download_and_install(&info) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.update_busy = false;
                match res {
                    Ok(restart) => {
                        this.update_status = UpdateStatusKind::UpToDate;
                        this.update_message =
                            "Atualização iniciada! O aplicativo será reiniciado.".into();
                        cx.notify();
                        if restart {
                            cx.quit();
                        }
                    }
                    Err(e) => {
                        this.update_status = UpdateStatusKind::Error;
                        this.update_message = format!("Erro ao instalar atualização: {e}").into();
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active_color = color_rgb_to_hsla(self.config.profile_color(self.config.desktop_profile));

        h_flex()
            .w_full()
            .px_5()
            .py_3()
            .bg(rgb(BG_BAR))
            .border_b_1()
            .border_color(rgb(BORDER_SUBTLE))
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(34.))
                            .h(px(34.))
                            .rounded(px(9.))
                            .bg(rgb(0x162033))
                            .border_1()
                            .border_color(rgb(BORDER_CARD))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(color_dot(active_color, 14.0)),
                    )
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("ATK Status"),
                                    )
                                    .child(pill_badge(
                                        format!("v{CURRENT_VERSION}"),
                                        0x1E293B,
                                        0x334155,
                                        TEXT_MUTED,
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .child("ATK A9 Ultra Max 2.0 • Perfis, Jogos e Atualizações"),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .p_1()
                    .rounded(px(9.))
                    .bg(rgb(BG_WELL))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .items_center()
                    .gap_1()
                    .children(SettingsTab::ALL.iter().enumerate().map(
                        |(i, &(tab_kind, label, ref icon))| {
                            let active = self.tab == tab_kind;
                            let icon = icon.clone();
                            h_flex()
                                .id(("nav-tab", i))
                                .px_2p5()
                                .py_1p5()
                                .rounded(px(7.))
                                .items_center()
                                .gap_1p5()
                                .cursor_pointer()
                                .bg(if active {
                                    rgb(ACCENT_BLUE)
                                } else {
                                    rgb(BG_WELL)
                                })
                                .when(!active, |el| el.hover(|s| s.bg(rgb(BG_ROW_HOVER))))
                                .text_xs()
                                .font_weight(if active {
                                    gpui::FontWeight::SEMIBOLD
                                } else {
                                    gpui::FontWeight::MEDIUM
                                })
                                .text_color(if active {
                                    rgb(0xFFFFFF)
                                } else {
                                    rgb(TEXT_MUTED)
                                })
                                .child(Icon::new(icon).xsmall())
                                .child(label)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    if this.tab != tab_kind {
                                        this.tab = tab_kind;
                                        if tab_kind == SettingsTab::GamesAndApps {
                                            this.refresh_processes(cx);
                                        }
                                        cx.notify();
                                    }
                                }))
                        },
                    )),
            )
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let toast_text: SharedString = self
            .status_toast
            .as_ref()
            .filter(|(_, t)| t.elapsed() < Duration::from_secs(5))
            .map(|(s, _)| s.clone())
            .unwrap_or_else(|| "Alterações aplicadas automaticamente ao ícone da bandeja.".into());

        h_flex()
            .w_full()
            .px_5()
            .py_2p5()
            .bg(rgb(BG_BAR))
            .border_t_1()
            .border_color(rgb(BORDER_SUBTLE))
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(IconName::Info)
                            .xsmall()
                            .text_color(rgb(TEXT_DIM)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(toast_text),
                    ),
            )
            .child(
                Button::new("close-settings")
                    .small()
                    .label("Fechar")
                    .on_click(cx.listener(|_this, _ev, window, cx| {
                        window.remove_window();
                        cx.quit();
                    })),
            )
    }

    fn render_profiles_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.config.profile_count();
        let mut profile_rows = Vec::with_capacity(count);

        for i in 0..count {
            let idx = i as u8;
            let current_color = self.config.profile_color(idx);
            let is_desktop = self.config.desktop_profile == idx;
            let is_game = self.config.game_profile == idx;

            let mut swatches = h_flex().items_center().gap_1p5();
            for (preset_i, &(_, hex)) in PRESET_COLORS.iter().take(7).enumerate() {
                if let Some(p_col) = ColorRgb::from_hex(hex) {
                    let selected = p_col == current_color;
                    let hsla = color_rgb_to_hsla(p_col);
                    let hex_owned = hex.to_string();
                    swatches = swatches.child(
                        div()
                            .id(("preset-swatch", i * 16 + preset_i))
                            .w(px(18.))
                            .h(px(18.))
                            .rounded_full()
                            .bg(hsla)
                            .cursor_pointer()
                            .border_2()
                            .border_color(if selected {
                                rgb(TEXT_PRIMARY)
                            } else {
                                rgb(BG_CARD)
                            })
                            .hover(|s| s.border_color(rgb(TEXT_SECONDARY)))
                            .on_click(cx.listener(move |this, _ev, window, cx| {
                                this.config.set_profile_color(idx, &hex_owned);
                                if let Some(picker) = this.profile_color_pickers.get(idx as usize) {
                                    picker.update(cx, |state, cx| {
                                        state.set_value(hsla, window, cx);
                                    });
                                }
                                this.save_config();
                                this.refresh_profile_selects(window, cx);
                                cx.notify();
                            })),
                    );
                }
            }

            let row = h_flex()
                .w_full()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(rgb(BG_WELL))
                .border_1()
                .border_color(rgb(BORDER_SUBTLE))
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(28.))
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_MUTED))
                        .child(format!("#{}", idx + 1)),
                )
                .child(
                    ColorPicker::new(&self.profile_color_pickers[i])
                        .small()
                        .featured_colors(self.featured_colors.clone()),
                )
                .child(
                    div()
                        .w(px(175.))
                        .child(Input::new(&self.profile_name_inputs[i]).small()),
                )
                .child(swatches)
                .child(div().flex_1())
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .when(is_desktop, |el| {
                            el.child(pill_badge("Desktop", 0x172554, 0x1D4ED8, 0x93C5FD))
                        })
                        .when(is_game, |el| {
                            el.child(pill_badge("Games", 0x450A0A, 0x991B1B, 0xFCA5A5))
                        }),
                );

            profile_rows.push(row);
        }

        let is_mouse_ring = self.config.icon_style == IconStyle::MouseRing;
        let is_minimal = self.config.icon_style == IconStyle::MinimalBadge;

        v_flex()
            .w_full()
            .gap_3p5()
            // Card 1: Default automation profiles
            .child(
                card()
                    .child(card_title("Perfis Padrão da Automação"))
                    .child(card_subtitle(
                        "Escolha qual perfil é usado no Desktop e qual assume automaticamente quando um jogo abrir.",
                    ))
                    .child(
                        h_flex()
                            .w_full()
                            .mt_3()
                            .gap_4()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child("Perfil para Desktop"),
                                    )
                                    .child(Select::new(&self.desktop_select).small()),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child("Perfil para Games"),
                                    )
                                    .child(Select::new(&self.game_select).small()),
                            ),
                    ),
            )
            // Card 2: Profiles list (name + color)
            .child(
                card()
                    .child(card_title("Personalizar Perfis e Cores"))
                    .child(card_subtitle(
                        "Clique no seletor de cor para abrir a paleta completa (RGB/HSLA/Hex) ou escolha um preset rápido.",
                    ))
                    .child(v_flex().w_full().mt_3().gap_2().children(profile_rows)),
            )
            // Card 3: Appearance & System
            .child(
                card()
                    .child(card_title("Aparência e Sistema"))
                    .child(
                        h_flex()
                            .w_full()
                            .mt_3()
                            .items_center()
                            .justify_between()
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Estilo do ícone na bandeja"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child("Renderização vetorial multi-DPI em tempo real."),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child({
                                        let btn = Button::new("style-mouse-ring")
                                            .small()
                                            .label("Mouse ATK + Anel")
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                if this.config.icon_style != IconStyle::MouseRing {
                                                    this.config.icon_style = IconStyle::MouseRing;
                                                    this.save_config();
                                                    cx.notify();
                                                }
                                            }));
                                        if is_mouse_ring { btn.primary() } else { btn }
                                    })
                                    .child({
                                        let btn = Button::new("style-minimal-badge")
                                            .small()
                                            .label("Badge Minimalista")
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                if this.config.icon_style != IconStyle::MinimalBadge {
                                                    this.config.icon_style = IconStyle::MinimalBadge;
                                                    this.save_config();
                                                    cx.notify();
                                                }
                                            }));
                                        if is_minimal { btn.primary() } else { btn }
                                    }),
                            ),
                    )
                    .child(divider())
                    .child(
                        v_flex()
                            .w_full()
                            .gap_2p5()
                            .child(toggle_row(
                                "toggle-battery-ring",
                                "Exibir anel circular de bateria no ícone",
                                "Mostra o nível de carga ao redor do ícone da bandeja.",
                                self.config.show_battery_ring,
                                false,
                                cx.listener(|this, checked: &bool, _window, cx| {
                                    this.config.show_battery_ring = *checked;
                                    this.save_config();
                                    cx.notify();
                                }),
                            ))
                            .when(cfg!(target_os = "linux"), |el| {
                                el.child(toggle_row(
                                    "toggle-kde-osd",
                                    "Mostrar OSD nativo do KDE ao trocar de perfil",
                                    "Exibe aviso discreto do Plasma quando o perfil muda.",
                                    self.config.show_osd,
                                    false,
                                    cx.listener(|this, checked: &bool, _window, cx| {
                                        this.config.show_osd = *checked;
                                        this.save_config();
                                        cx.notify();
                                    }),
                                ))
                                .child(toggle_row(
                                    "toggle-low-bat",
                                    "Notificar quando a bateria atingir ≤ 15%",
                                    "Envia uma notificação do sistema para lembrar de carregar o mouse.",
                                    self.config.low_battery_notify,
                                    false,
                                    cx.listener(|this, checked: &bool, _window, cx| {
                                        this.config.low_battery_notify = *checked;
                                        this.save_config();
                                        cx.notify();
                                    }),
                                ))
                            })
                            .child(toggle_row(
                                "toggle-autostart",
                                "Iniciar automaticamente com o sistema",
                                "Abre o ATK Status na bandeja ao fazer login.",
                                self.autostart,
                                false,
                                cx.listener(|this, checked: &bool, _window, cx| {
                                    this.autostart = *checked;
                                    if let Err(e) = set_autostart(this.autostart) {
                                        this.autostart = is_autostart_enabled();
                                        this.set_toast(format!("Autostart: {e}"));
                                    } else {
                                        this.set_toast("Autostart atualizado.");
                                    }
                                    cx.notify();
                                }),
                            )),
                    ),
            )
    }

    fn render_games_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let live_match = evaluate_rules(&self.config, &self.running_procs);
        let can_add_manual = !self.manual_proc_input.read(cx).value().trim().is_empty();

        // Build custom rule rows
        let mut rule_rows = Vec::with_capacity(self.config.app_rules.len());
        for (idx, rule) in self.config.app_rules.iter().enumerate() {
            let enabled = rule.enabled;
            let proc_name = rule.process_name.clone();
            let select_entity = self.rule_selects.get(idx).cloned();

            rule_rows.push(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(rgb(BG_WELL))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                Checkbox::new(("rule-enabled", idx))
                                    .checked(enabled)
                                    .on_click(cx.listener(move |this, checked: &bool, _window, cx| {
                                        if let Some(r) = this.config.app_rules.get_mut(idx) {
                                            r.enabled = *checked;
                                            this.save_config();
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(if enabled {
                                        rgb(TEXT_PRIMARY)
                                    } else {
                                        rgb(TEXT_DIM)
                                    })
                                    .child(proc_name),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .when_some(select_entity, |el, sel| {
                                el.child(div().w(px(210.)).child(Select::new(&sel).small()))
                            })
                            .child(
                                Button::new(("rule-remove", idx))
                                    .ghost()
                                    .small()
                                    .icon(IconName::Close)
                                    .on_click(cx.listener(move |this, _ev, window, cx| {
                                        this.remove_rule(idx, window, cx);
                                    })),
                            ),
                    ),
            );
        }

        // Build running processes rows
        let filter = self
            .proc_filter_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let mut proc_rows = Vec::new();
        for (i, proc) in self.running_procs.iter().enumerate() {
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

            let already_rule = self
                .config
                .app_rules
                .iter()
                .any(|r| process_matches_rule(&r.process_name, &proc.name));
            let already_ignored = self
                .config
                .ignored_processes
                .iter()
                .any(|ig| process_matches_rule(ig, &proc.name));

            let proc_name = proc.name.clone();
            let proc_path = proc.path.clone();
            let is_auto_game = proc.is_auto_game;

            let name_for_rule = proc_name.clone();
            let name_for_ignore = proc_name.clone();
            let name_for_restore = proc_name.clone();

            proc_rows.push(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_1p5()
                    .rounded(px(7.))
                    .bg(rgb(BG_WELL))
                    .hover(|s| s.bg(rgb(BG_ROW_HOVER)))
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .when(is_auto_game && !already_ignored, |el| {
                                el.child(pill_badge("JOGO", 0x052E16, 0x166534, 0x86EFAC))
                            })
                            .when(already_ignored, |el| {
                                el.child(pill_badge("IGNORADO", 0x1E293B, 0x334155, TEXT_DIM))
                            })
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(if already_rule {
                                                rgb(0x93C5FD)
                                            } else {
                                                rgb(TEXT_PRIMARY)
                                            })
                                            .child(proc_name),
                                    )
                                    .when(!proc_path.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(TEXT_DIM))
                                                .truncate()
                                                .child(proc_path),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .when(is_auto_game && !already_ignored, |el| {
                                el.child(
                                    Button::new(("ignore-proc", i))
                                        .ghost()
                                        .xsmall()
                                        .label("Ignorar")
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.config
                                                .ignored_processes
                                                .push(name_for_ignore.clone());
                                            this.save_config();
                                            cx.notify();
                                        })),
                                )
                            })
                            .when(already_ignored, |el| {
                                el.child(
                                    Button::new(("restore-proc", i))
                                        .ghost()
                                        .xsmall()
                                        .label("Restaurar")
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.config.ignored_processes.retain(|ig| {
                                                !process_matches_rule(ig, &name_for_restore)
                                            });
                                            this.save_config();
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(if already_rule {
                                pill_badge("Adicionado", 0x172554, 0x1D4ED8, 0x93C5FD)
                                    .into_any_element()
                            } else {
                                Button::new(("add-proc-rule", i))
                                    .xsmall()
                                    .icon(IconName::Plus)
                                    .label("Regra")
                                    .on_click(cx.listener(move |this, _ev, window, cx| {
                                        this.add_rule_for_process(
                                            name_for_rule.clone(),
                                            window,
                                            cx,
                                        );
                                    }))
                                    .into_any_element()
                            }),
                    ),
            );
        }

        v_flex()
            .w_full()
            .gap_3p5()
            // Card 1: Master switches + live status
            .child(
                card()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(card_title("Troca Automática por Jogo / Aplicativo"))
                            .child(
                                Button::new("refresh-procs")
                                    .small()
                                    .icon(IconName::RefreshCw)
                                    .label("Atualizar")
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.refresh_processes(cx);
                                    })),
                            ),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .mt_3()
                            .gap_2p5()
                            .child(toggle_row(
                                "toggle-auto-switch",
                                "Ativar troca automática de perfil",
                                "Alterna automaticamente entre o Perfil Desktop, Games e regras personalizadas.",
                                self.config.auto_switch_enabled,
                                false,
                                cx.listener(|this, checked: &bool, _window, cx| {
                                    this.config.auto_switch_enabled = *checked;
                                    this.save_config();
                                    cx.notify();
                                }),
                            ))
                            .child(toggle_row(
                                "toggle-auto-detect",
                                "Detectar jogos automaticamente",
                                "Steam, Epic Games, Riot, Xbox, GOG, Lutris, Heroic, Wine/Proton e Unreal Engine.",
                                self.config.auto_detect_games,
                                !self.config.auto_switch_enabled,
                                cx.listener(|this, checked: &bool, _window, cx| {
                                    this.config.auto_detect_games = *checked;
                                    this.save_config();
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .mt_3()
                            .px_3()
                            .py_2()
                            .rounded(px(8.))
                            .bg(rgb(BG_WELL))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .child(match live_match {
                                Some(m) => {
                                    let target = self.profile_label(m.target_profile);
                                    let kind = if m.is_custom_rule {
                                        "Regra personalizada"
                                    } else {
                                        "Jogo detectado"
                                    };
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .child(pill_badge("ATIVO", 0x052E16, 0x166534, 0x86EFAC))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .child(format!(
                                                    "{kind}: {}  →  {target}",
                                                    m.display_name
                                                )),
                                        )
                                        .into_any_element()
                                }
                                None => {
                                    let desktop = self.profile_label(self.config.desktop_profile);
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .child(pill_badge(
                                            "DESKTOP",
                                            0x1E293B,
                                            0x334155,
                                            TEXT_MUTED,
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(TEXT_MUTED))
                                                .child(format!(
                                                    "Nenhum jogo ou regra aberto agora  →  {desktop}"
                                                )),
                                        )
                                        .into_any_element()
                                }
                            }),
                    ),
            )
            // Card 2: Custom Rules
            .child(
                card()
                    .child(card_title(
                        "Regras Personalizadas (Jogos ou Programas Específicos)",
                    ))
                    .child(
                        h_flex()
                            .w_full()
                            .mt_3()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.manual_proc_input).small()),
                            )
                            .child(
                                div()
                                    .w(px(210.))
                                    .child(Select::new(&self.manual_rule_select).small()),
                            )
                            .child(
                                Button::new("add-manual-rule")
                                    .primary()
                                    .small()
                                    .icon(IconName::Plus)
                                    .label("Adicionar")
                                    .disabled(!can_add_manual)
                                    .on_click(cx.listener(|this, _ev, window, cx| {
                                        this.add_manual_rule(window, cx);
                                    })),
                            ),
                    )
                    .child(if rule_rows.is_empty() {
                        div()
                            .mt_3()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child("Nenhuma regra personalizada ainda. Adicione acima ou escolha um programa aberto abaixo.")
                            .into_any_element()
                    } else {
                        div()
                            .mt_3()
                            .max_h(px(165.))
                            .overflow_y_scrollbar()
                            .child(v_flex().w_full().gap_1p5().children(rule_rows))
                            .into_any_element()
                    }),
            )
            // Card 3: Running programs
            .child(
                card()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(card_title("Programas Abertos Agora"))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div().w(px(230.)).child(
                                            Input::new(&self.proc_filter_input)
                                                .small()
                                                .cleanable(true)
                                                .prefix(
                                                    Icon::new(IconName::Search)
                                                        .xsmall()
                                                        .text_color(rgb(TEXT_DIM)),
                                                ),
                                        ),
                                    )
                                    .child(
                                        Checkbox::new("show-system-procs")
                                            .label("Sistema")
                                            .checked(self.show_system_procs)
                                            .on_click(cx.listener(
                                                |this, checked: &bool, _window, cx| {
                                                    this.show_system_procs = *checked;
                                                    cx.notify();
                                                },
                                            )),
                                    ),
                            ),
                    )
                    .child(if proc_rows.is_empty() {
                        div()
                            .mt_3()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child("Nenhum processo encontrado com este filtro.")
                            .into_any_element()
                    } else {
                        div()
                            .mt_3()
                            .max_h(px(210.))
                            .overflow_y_scrollbar()
                            .child(v_flex().w_full().gap_1().children(proc_rows))
                            .into_any_element()
                    }),
            )
    }

    fn render_updates_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let exe_path = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "Desconhecido".into());
        let cfg_path = AppConfig::config_path().display().to_string();

        let status_color = match self.update_status {
            UpdateStatusKind::Error => 0xF87171,
            UpdateStatusKind::Available => 0x60A5FA,
            UpdateStatusKind::UpToDate => 0x4ADE80,
            _ => TEXT_MUTED,
        };

        let update_info = self.update_info.clone();

        v_flex()
            .w_full()
            .gap_3p5()
            // Card 1: Auto-update
            .child(
                card()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(card_title("Atualização Automática (GitHub Releases)"))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(pill_badge(
                                        format!("v{CURRENT_VERSION}"),
                                        0x172554,
                                        0x1D4ED8,
                                        0xBFDBFE,
                                    ))
                                    .child(pill_badge("GPUI", 0x1E293B, 0x334155, TEXT_MUTED)),
                            ),
                    )
                    .child(
                        div().mt_3().child(toggle_row(
                            "toggle-auto-update",
                            "Baixar e instalar atualizações automaticamente",
                            "Verifica novas releases no GitHub em segundo plano e atualiza sem intervenção manual.",
                            self.config.auto_update,
                            false,
                            cx.listener(|this, checked: &bool, _window, cx| {
                                this.config.auto_update = *checked;
                                this.save_config();
                                cx.notify();
                            }),
                        )),
                    )
                    .child(
                        h_flex()
                            .mt_4()
                            .items_center()
                            .gap_2p5()
                            .child(
                                Button::new("check-updates-btn")
                                    .small()
                                    .icon(IconName::RefreshCw)
                                    .label(if self.update_busy {
                                        "Verificando..."
                                    } else {
                                        "Verificar atualizações agora"
                                    })
                                    .disabled(self.update_busy)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.start_update_check(cx);
                                    })),
                            )
                            .when_some(update_info.clone(), |el, info| {
                                let label = format!("Instalar v{}", info.version);
                                el.child(
                                    Button::new("install-update-btn")
                                        .primary()
                                        .small()
                                        .icon(IconName::ArrowDown)
                                        .label(label)
                                        .disabled(self.update_busy)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.start_update_install(info.clone(), cx);
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .mt_3()
                            .text_xs()
                            .text_color(rgb(status_color))
                            .child(self.update_message.clone()),
                    )
                    .when_some(
                        update_info.filter(|i| !i.notes.trim().is_empty()),
                        |el, info| {
                            el.child(
                                div()
                                    .w_full()
                                    .mt_3()
                                    .p_3()
                                    .rounded(px(8.))
                                    .bg(rgb(BG_WELL))
                                    .border_1()
                                    .border_color(rgb(BORDER_SUBTLE))
                                    .max_h(px(150.))
                                    .overflow_y_scrollbar()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child(info.notes.trim().to_string()),
                                    ),
                            )
                        },
                    ),
            )
            // Card 2: Installation & Files
            .child(
                card()
                    .child(card_title("Instalação & Arquivos"))
                    .child(
                        v_flex()
                            .w_full()
                            .mt_3()
                            .gap_1p5()
                            .child(info_row("Executável", exe_path))
                            .child(info_row("Configuração", cfg_path))
                            .child(info_row(
                                "Repositório",
                                format!("https://github.com/{GITHUB_REPO}"),
                            )),
                    )
                    .child(
                        div().mt_3().child(
                            Button::new("open-config-folder")
                                .small()
                                .icon(IconName::FolderOpen)
                                .label("Abrir pasta de configuração")
                                .on_click(|_ev, _window, _cx| {
                                    open_config_folder();
                                }),
                        ),
                    ),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .bg(rgb(BG_APP))
            .text_color(rgb(TEXT_PRIMARY))
            .child(self.render_header(cx))
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        div().w_full().p_4().child(match self.tab {
                            SettingsTab::Profiles => self.render_profiles_tab(cx).into_any_element(),
                            SettingsTab::GamesAndApps => self.render_games_tab(cx).into_any_element(),
                            SettingsTab::Updates => self.render_updates_tab(cx).into_any_element(),
                        }),
                    ),
            )
            .child(self.render_footer(cx))
    }
}

fn card() -> gpui::Div {
    v_flex()
        .w_full()
        .p_4()
        .rounded(px(12.))
        .bg(rgb(BG_CARD))
        .border_1()
        .border_color(rgb(BORDER_CARD))
}

fn card_title(title: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_sm()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_PRIMARY))
        .child(title.into())
}

fn card_subtitle(subtitle: impl Into<SharedString>) -> gpui::Div {
    div()
        .mt_1()
        .text_xs()
        .text_color(rgb(TEXT_MUTED))
        .child(subtitle.into())
}

fn divider() -> gpui::Div {
    div().w_full().h(px(1.)).my_3().bg(rgb(BORDER_SUBTLE))
}

fn color_dot(color: Hsla, size_px: f32) -> gpui::Div {
    div()
        .w(px(size_px))
        .h(px(size_px))
        .rounded_full()
        .bg(color)
        .flex_shrink_0()
}

fn pill_badge(text: impl Into<SharedString>, bg_hex: u32, border_hex: u32, fg_hex: u32) -> gpui::Div {
    div()
        .px_2()
        .py_0p5()
        .rounded(px(6.))
        .bg(rgb(bg_hex))
        .border_1()
        .border_color(rgb(border_hex))
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(fg_hex))
        .flex_shrink_0()
        .child(text.into())
}

fn info_row(label: &str, value: String) -> gpui::Div {
    h_flex()
        .w_full()
        .items_center()
        .gap_2()
        .child(
            div()
                .w(px(95.))
                .text_xs()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(rgb(TEXT_DIM))
                .child(format!("{label}:")),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(rgb(TEXT_SECONDARY))
                .truncate()
                .child(value),
        )
}

fn toggle_row(
    id: impl Into<gpui::ElementId>,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
    on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            v_flex()
                .flex_1()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .text_color(if disabled {
                            rgb(TEXT_DIM)
                        } else {
                            rgb(TEXT_PRIMARY)
                        })
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_DIM))
                        .child(subtitle.into()),
                ),
        )
        .child(
            Switch::new(id)
                .checked(checked)
                .disabled(disabled)
                .on_click(on_click),
        )
}

fn color_rgb_to_hsla(c: ColorRgb) -> Hsla {
    Rgba {
        r: c.r as f32 / 255.0,
        g: c.g as f32 / 255.0,
        b: c.b as f32 / 255.0,
        a: 1.0,
    }
    .into()
}

fn hsla_to_color_rgb(c: Hsla) -> ColorRgb {
    let rgba = c.to_rgb();
    ColorRgb::new(
        (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn apply_atk_dark_theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let theme = Theme::global_mut(cx);
    theme.background = rgb(BG_APP).into();
    theme.foreground = rgb(TEXT_PRIMARY).into();
    theme.secondary = rgb(BG_CARD).into();
    theme.secondary_foreground = rgb(TEXT_PRIMARY).into();
    theme.secondary_hover = rgb(BG_ROW_HOVER).into();
    theme.popover = rgb(BG_CARD).into();
    theme.popover_foreground = rgb(TEXT_PRIMARY).into();
    theme.border = rgb(BORDER_CARD).into();
    theme.input = rgb(BORDER_CARD).into();
    theme.primary = rgb(ACCENT_BLUE).into();
    theme.primary_hover = rgb(0x2563EB).into();
    theme.primary_foreground = rgb(0xFFFFFF).into();
    theme.accent = rgb(BG_ROW_HOVER).into();
    theme.accent_foreground = rgb(TEXT_PRIMARY).into();
    theme.muted = rgb(BG_WELL).into();
    theme.muted_foreground = rgb(TEXT_MUTED).into();
    theme.ring = rgb(ACCENT_BLUE).into();
}

pub fn run_settings_gui(config: AppConfig) -> Result<(), String> {
    let app = gpui_platform::application().with_assets(Assets);

    app.run(move |cx| {
        gpui_component::init(cx);
        apply_atk_dark_theme(cx);

        // Exit cleanly when the settings window is closed
        cx.on_window_closed(|cx, _window_id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = WindowBounds::centered(None, size(px(800.), px(640.)), cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            window_min_size: Some(size(px(680.), px(500.))),
            titlebar: Some(TitlebarOptions {
                title: Some("ATK Status — Configurações".into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            app_id: Some("atk-status".into()),
            window_decorations: Some(WindowDecorations::Server),
            focus: true,
            show: true,
            ..Default::default()
        };

        let open_task = cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| SettingsView::new(config, window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        });

        cx.spawn(async move |cx| {
            match open_task.await {
                Ok(_) => {
                    let _ = cx.update(|cx| cx.activate(true));
                }
                Err(e) => {
                    eprintln!("[atk-status] Falha ao abrir janela de configurações: {e:?}");
                    let _ = cx.update(|cx| cx.quit());
                }
            }
        })
        .detach();
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_rgb_hsla_roundtrip() {
        for &(_, hex) in PRESET_COLORS {
            let orig = ColorRgb::from_hex(hex).unwrap();
            let back = hsla_to_color_rgb(color_rgb_to_hsla(orig));
            assert!((orig.r as i16 - back.r as i16).abs() <= 1);
            assert!((orig.g as i16 - back.g as i16).abs() <= 1);
            assert!((orig.b as i16 - back.b as i16).abs() <= 1);
        }
    }
}
