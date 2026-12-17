// Hallmark · shape: app screen · genre: modern-minimal · theme: rim (night, dealt 1/3) · v2.0.0
// Tokens: warm obsidian paper (#0E0D0B), lifted well (#161512), sunk bar (#090908),
// warm off-white ink (#EFECE6), hairline rules (#2B2925 / #1D1B18),
// orange signal (#F07C38) + sky-blue secondary (#74AEF2), mono measurements, 2px precision radius.

use crate::battery::{
    clear_history, compute_battery_stats, format_duration_hm, format_hours_estimate, load_samples,
    local_utc_offset_secs, unix_now, BatteryStats, BatteryStorageInfo,
};
use crate::config::{AppConfig, AppRule, ColorRgb, IconStyle, PRESET_COLORS};
use crate::detector::{
    evaluate_rules, is_noisy_system_process, list_running_processes, process_matches_rule,
    RunningProcess,
};
use crate::i18n::{tr, Lang, LanguagePreference};
use crate::platform::{is_autostart_enabled, set_autostart};
use crate::ui_shared::open_config_folder;
use crate::updater::{
    check_for_update, download_and_install, UpdateInfo, CURRENT_VERSION, GITHUB_REPO,
};

use gpui::{
    div, prelude::FluentBuilder as _, px, rgb, size, AnyElement, App, AppContext as _, Context,
    Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Rgba, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    TitlebarOptions, Window, WindowBounds, WindowDecorations, WindowOptions,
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
    theme::{ActiveTheme as _, Theme, ThemeMode},
    v_flex, Disableable as _, Icon, IconName, IndexPath, Root, Sizable as _,
};
use gpui_kit_assets::Assets;
use std::time::{Duration, Instant};

// ============================================================================
// Rim (night) — Declared Design Tokens
// ============================================================================
const COLOR_PAPER: u32 = 0x0E0D0B;       // oklch(9% 0.008 75)
const COLOR_PAPER_2: u32 = 0x161512;     // oklch(12.5% 0.009 75)
const COLOR_PAPER_3: u32 = 0x090908;     // oklch(6.5% 0.007 75)
const COLOR_HOVER: u32 = 0x1D1B18;       // subtle warm lift
const COLOR_INK: u32 = 0xEFECE6;         // oklch(94% 0.010 80)
const COLOR_INK_2: u32 = 0xCCC8BF;       // oklch(84% 0.011 80)
const COLOR_MUTED: u32 = 0x9B968C;       // oklch(68% 0.012 80)
const COLOR_MUTED_2: u32 = 0x6E6A62;     // oklch(50% 0.010 80)
const COLOR_RULE: u32 = 0x2B2925;        // oklch(25% 0.010 78)
const COLOR_RULE_2: u32 = 0x1D1B18;      // oklch(16% 0.009 78)
const COLOR_ACCENT: u32 = 0xF07C38;      // oklch(72% 0.17 45) — instrument orange
const COLOR_ACCENT_HOVER: u32 = 0xDA6B2A;
const COLOR_ACCENT_INK: u32 = 0x140B05;  // oklch(10% 0.02 45)
const COLOR_ACCENT_2: u32 = 0x74AEF2;    // oklch(74% 0.12 250) — sky-blue second
const COLOR_SUCCESS: u32 = 0x5CCB87;
const COLOR_DANGER: u32 = 0xE86862;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Profiles,
    GamesAndApps,
    Battery,
    Updates,
}

impl SettingsTab {
    const ALL: [Self; 4] = [
        Self::Profiles,
        Self::GamesAndApps,
        Self::Battery,
        Self::Updates,
    ];

    fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Profiles => tr(lang, "Perfis", "Profiles"),
            Self::GamesAndApps => tr(lang, "Jogos e apps", "Games & apps"),
            Self::Battery => tr(lang, "Bateria", "Battery"),
            Self::Updates => tr(lang, "Atualizações", "Updates"),
        }
    }

    fn from_arg(arg: Option<&str>) -> Self {
        match arg.map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("games" | "jogos" | "apps") => Self::GamesAndApps,
            Some("battery" | "bateria") => Self::Battery,
            Some("updates" | "atualizacoes") => Self::Updates,
            _ => Self::Profiles,
        }
    }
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
                .child(color_chip(self.color, 9.0))
                .child(div().text_sm().text_color(rgb(COLOR_INK)).child(self.label.clone()))
                .into_any_element(),
        )
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap_2()
            .child(color_chip(self.color, 9.0))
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
                .child(color_chip(self.color, 9.0))
                .child(div().text_sm().text_color(rgb(COLOR_INK)).child(self.label.clone()))
                .into_any_element(),
        )
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap_2()
            .child(color_chip(self.color, 9.0))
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

    // Battery stats tab state
    battery_storage: BatteryStorageInfo,
    battery_stats: BatteryStats,
    battery_sync_input: Entity<InputState>,
    confirm_clear_battery: Option<Instant>,

    // Updates tab state
    update_busy: bool,
    update_status: UpdateStatusKind,
    update_info: Option<UpdateInfo>,
    update_message: SharedString,

    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    fn new(
        config: AppConfig,
        initial_tab: SettingsTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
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
                    if matches!(
                        event,
                        InputEvent::Change | InputEvent::Blur | InputEvent::PressEnter { .. }
                    ) {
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
            let picker_state =
                cx.new(|cx| ColorPickerState::new(window, cx).default_value(initial_color));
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

        let lang = config.lang();
        let proc_filter_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                lang,
                "Filtrar por nome ou caminho",
                "Filter by name or path",
            ))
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
            InputState::new(window, cx).placeholder(tr(
                lang,
                "Nome do executável (ex: cs2.exe, blender)",
                "Executable name (e.g. cs2.exe, blender)",
            ))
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

        let (battery_storage, battery_samples) = load_samples(&config);
        let battery_stats =
            compute_battery_stats(&battery_samples, unix_now(), local_utc_offset_secs());
        let initial_sync_path = config.battery_sync_path.clone().unwrap_or_default();
        let battery_sync_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(
                    lang,
                    "Auto (deixe vazio) ou caminho compartilhado...",
                    "Auto (leave empty) or shared folder path...",
                ))
                .default_value(initial_sync_path)
        });

        let mut view = Self {
            config,
            tab: initial_tab,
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
            battery_storage,
            battery_stats,
            battery_sync_input,
            confirm_clear_battery: None,
            update_busy: false,
            update_status: UpdateStatusKind::Idle,
            update_info: None,
            update_message: tr(
                lang,
                "Clique para consultar novas releases no GitHub.",
                "Click to check GitHub Releases for updates.",
            )
            .into(),
            _subscriptions: subscriptions,
        };

        view.rebuild_rule_selects(window, cx);

        // Background refresh: processes every 4s on Games tab, battery stats every 12s on Battery tab
        cx.spawn(async move |weak, cx| {
            let mut ticks: u32 = 0;
            loop {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                ticks = ticks.wrapping_add(1);
                let current_tab = weak.read_with(cx, |this, _| this.tab).ok();
                match current_tab {
                    Some(SettingsTab::GamesAndApps) => {
                        let procs = cx
                            .background_executor()
                            .spawn(async move { list_running_processes() })
                            .await;
                        if weak
                            .update(cx, |this, cx| {
                                this.running_procs = procs;
                                cx.notify();
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                    Some(SettingsTab::Battery) if ticks % 3 == 0 => {
                        let cfg = weak.read_with(cx, |this, _| this.config.clone()).ok();
                        if let Some(cfg) = cfg {
                            let (storage, stats) = cx
                                .background_executor()
                                .spawn(async move {
                                    let (info, samples) = load_samples(&cfg);
                                    let st = compute_battery_stats(
                                        &samples,
                                        unix_now(),
                                        local_utc_offset_secs(),
                                    );
                                    (info, st)
                                })
                                .await;
                            if weak
                                .update(cx, |this, cx| {
                                    this.battery_storage = storage;
                                    this.battery_stats = stats;
                                    cx.notify();
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                    }
                    None => break,
                    _ => {}
                }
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
                    label: format!("{} (0{})", config.profile_name(idx), idx + 1).into(),
                    color: color_rgb_to_hsla(config.profile_color(idx)),
                }
            })
            .collect()
    }

    fn build_rule_choices(config: &AppConfig) -> Vec<RuleProfileChoice> {
        let lang = config.lang();
        let mut items = Vec::with_capacity(config.profile_count() + 1);
        items.push(RuleProfileChoice {
            value: None,
            label: format!(
                "{} ({})",
                tr(lang, "Perfil Games", "Games Profile"),
                config.profile_name(config.game_profile)
            )
            .into(),
            color: color_rgb_to_hsla(config.profile_color(config.game_profile)),
        });
        for i in 0..config.profile_count() {
            let idx = i as u8;
            items.push(RuleProfileChoice {
                value: Some(idx),
                label: format!("{} (0{})", config.profile_name(idx), idx + 1).into(),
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

    fn lang(&self) -> Lang {
        self.config.lang()
    }

    fn save_config(&mut self) {
        let lang = self.lang();
        if let Err(e) = self.config.save() {
            self.set_toast(format!("{}: {e}", tr(lang, "Erro ao salvar", "Save error")));
        } else {
            self.set_toast(tr(
                lang,
                "Alterações salvas e sincronizadas com a bandeja.",
                "Changes saved and synced to the system tray.",
            ));
        }
    }

    fn set_toast(&mut self, msg: impl Into<SharedString>) {
        self.status_toast = Some((msg.into(), Instant::now()));
    }

    fn profile_label(&self, idx: u8) -> String {
        format!("{} (0{})", self.config.profile_name(idx), idx + 1)
    }

    fn refresh_battery_stats(&mut self, cx: &mut Context<Self>) {
        let cfg = self.config.clone();
        cx.spawn(async move |weak, cx| {
            let (storage, stats) = cx
                .background_executor()
                .spawn(async move {
                    let (info, samples) = load_samples(&cfg);
                    let st = compute_battery_stats(&samples, unix_now(), local_utc_offset_secs());
                    (info, st)
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.battery_storage = storage;
                this.battery_stats = stats;
                let lang = this.lang();
                this.set_toast(tr(
                    lang,
                    "Estatísticas de bateria atualizadas.",
                    "Battery statistics refreshed.",
                ));
                cx.notify();
            });
        })
        .detach();
    }

    fn save_battery_sync_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.battery_sync_input.read(cx).value().trim().to_string();
        self.config.battery_sync_path = if raw.is_empty() { None } else { Some(raw) };
        self.save_config();
        let (storage, samples) = load_samples(&self.config);
        self.battery_storage = storage;
        self.battery_stats = compute_battery_stats(&samples, unix_now(), local_utc_offset_secs());
        if self.config.battery_sync_path.is_none() {
            self.battery_sync_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        cx.notify();
    }

    fn refresh_processes(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            let procs = cx
                .background_executor()
                .spawn(async move { list_running_processes() })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.running_procs = procs;
                let lang = this.lang();
                this.set_toast(tr(
                    lang,
                    "Lista de processos atualizada.",
                    "Process list refreshed.",
                ));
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
            let msg = match self.lang() {
                Lang::Pt => format!("Já existe uma regra para {proc_name}."),
                Lang::En => format!("A rule for {proc_name} already exists."),
            };
            self.set_toast(msg);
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

    fn add_rule_for_process(
        &mut self,
        proc_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
        let lang = self.lang();
        self.update_busy = true;
        self.update_status = UpdateStatusKind::Checking;
        self.update_message = tr(
            lang,
            "Consultando GitHub Releases...",
            "Checking GitHub Releases...",
        )
        .into();
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { check_for_update() })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let lang = this.lang();
                this.update_busy = false;
                match res {
                    Ok(Some(info)) => {
                        this.update_status = UpdateStatusKind::Available;
                        this.update_message = match lang {
                            Lang::Pt => format!("Nova versão disponível: v{}", info.version),
                            Lang::En => format!("New version available: v{}", info.version),
                        }
                        .into();
                        this.update_info = Some(info);
                    }
                    Ok(None) => {
                        this.update_status = UpdateStatusKind::UpToDate;
                        this.update_message = match lang {
                            Lang::Pt => format!("Versão atualizada (v{CURRENT_VERSION})."),
                            Lang::En => format!("Up to date (v{CURRENT_VERSION})."),
                        }
                        .into();
                        this.update_info = None;
                    }
                    Err(e) => {
                        this.update_status = UpdateStatusKind::Error;
                        this.update_message = match lang {
                            Lang::Pt => format!("Erro ao verificar: {e}"),
                            Lang::En => format!("Check failed: {e}"),
                        }
                        .into();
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
        let lang = self.lang();
        self.update_busy = true;
        self.update_status = UpdateStatusKind::Checking;
        self.update_message = match lang {
            Lang::Pt => format!("Baixando e instalando v{}...", info.version),
            Lang::En => format!("Downloading and installing v{}...", info.version),
        }
        .into();
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { download_and_install(&info) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let lang = this.lang();
                this.update_busy = false;
                match res {
                    Ok(restart) => {
                        this.update_status = UpdateStatusKind::UpToDate;
                        this.update_message = tr(
                            lang,
                            "Atualização iniciada. O aplicativo será reiniciado.",
                            "Update started. The application will restart.",
                        )
                        .into();
                        cx.notify();
                        if restart {
                            cx.quit();
                        }
                    }
                    Err(e) => {
                        this.update_status = UpdateStatusKind::Error;
                        this.update_message = match lang {
                            Lang::Pt => format!("Erro ao instalar: {e}"),
                            Lang::En => format!("Install error: {e}"),
                        }
                        .into();
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang();
        let mono = cx.theme().mono_font_family.clone();

        h_flex()
            .w_full()
            .h(px(52.))
            .px_6()
            .bg(rgb(COLOR_PAPER_3))
            .border_b_1()
            .border_color(rgb(COLOR_RULE))
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .items_baseline()
                    .gap_2p5()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(COLOR_INK))
                            .child("ATK Status"),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(rgb(COLOR_MUTED_2))
                            .child(format!("v{CURRENT_VERSION}")),
                    ),
            )
            .child(
                h_flex()
                    .h_full()
                    .items_center()
                    .gap_5()
                    .children(SettingsTab::ALL.iter().enumerate().map(|(i, &tab_kind)| {
                        let active = self.tab == tab_kind;
                        div()
                            .id(("nav-tab", i))
                            .h_full()
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .border_b_2()
                            .border_color(if active {
                                rgb(COLOR_ACCENT)
                            } else {
                                rgb(COLOR_PAPER_3)
                            })
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if active {
                                rgb(COLOR_INK)
                            } else {
                                rgb(COLOR_MUTED)
                            })
                            .when(!active, |el| el.hover(|s| s.text_color(rgb(COLOR_INK_2))))
                            .child(tab_kind.label(lang))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                if this.tab != tab_kind {
                                    this.tab = tab_kind;
                                    if tab_kind == SettingsTab::GamesAndApps {
                                        this.refresh_processes(cx);
                                    } else if tab_kind == SettingsTab::Battery {
                                        this.refresh_battery_stats(cx);
                                    }
                                    cx.notify();
                                }
                            }))
                    })),
            )
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang();
        let toast_text: SharedString = self
            .status_toast
            .as_ref()
            .filter(|(_, t)| t.elapsed() < Duration::from_secs(5))
            .map(|(s, _)| s.clone())
            .unwrap_or_else(|| {
                tr(
                    lang,
                    "Alterações aplicadas automaticamente ao ícone da bandeja.",
                    "Changes are applied automatically to the system tray.",
                )
                .into()
            });

        h_flex()
            .w_full()
            .px_6()
            .py_2p5()
            .bg(rgb(COLOR_PAPER_3))
            .border_t_1()
            .border_color(rgb(COLOR_RULE))
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(COLOR_MUTED))
                    .child(toast_text),
            )
            .child(
                Button::new("close-settings")
                    .small()
                    .label(tr(lang, "Fechar", "Close"))
                    .on_click(cx.listener(|_this, _ev, window, cx| {
                        window.remove_window();
                        cx.quit();
                    })),
            )
    }

    fn render_profiles_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang();
        let mono = cx.theme().mono_font_family.clone();
        let count = self.config.profile_count();
        let mut profile_rows = Vec::with_capacity(count);

        for i in 0..count {
            let idx = i as u8;
            let current_color = self.config.profile_color(idx);
            let current_hex = current_color.to_hex();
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
                            .w(px(15.))
                            .h(px(15.))
                            .rounded(px(2.))
                            .bg(hsla)
                            .cursor_pointer()
                            .border_1()
                            .border_color(if selected {
                                rgb(COLOR_INK)
                            } else {
                                rgb(COLOR_RULE)
                            })
                            .hover(|s| s.border_color(rgb(COLOR_INK_2)))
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
                .py_2p5()
                .px_2()
                .border_b_1()
                .border_color(rgb(COLOR_RULE_2))
                .hover(|s| s.bg(rgb(COLOR_PAPER_2)))
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(24.))
                        .font_family(mono.clone())
                        .text_xs()
                        .text_color(rgb(COLOR_MUTED_2))
                        .child(format!("0{}", idx + 1)),
                )
                .child(
                    ColorPicker::new(&self.profile_color_pickers[i])
                        .small()
                        .featured_colors(self.featured_colors.clone()),
                )
                .child(
                    div()
                        .w(px(66.))
                        .font_family(mono.clone())
                        .text_xs()
                        .text_color(rgb(COLOR_MUTED))
                        .child(current_hex),
                )
                .child(
                    div()
                        .w(px(170.))
                        .child(Input::new(&self.profile_name_inputs[i]).small()),
                )
                .child(swatches)
                .child(div().flex_1())
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .when(is_desktop, |el| {
                            el.child(hairline_tag("Desktop", COLOR_ACCENT_2))
                        })
                        .when(is_game, |el| el.child(hairline_tag("Games", COLOR_ACCENT))),
                );

            profile_rows.push(row);
        }

        let is_mouse_ring = self.config.icon_style == IconStyle::MouseRing;
        let is_minimal = self.config.icon_style == IconStyle::MinimalBadge;
        let lang_pref = self.config.language;

        v_flex()
            .w_full()
            .gap_6()
            // Signature Instrument Strip: Desktop vs Games default assignments
            .child(
                v_flex()
                    .w_full()
                    .gap_2p5()
                    .child(section_head(
                        tr(lang, "Perfis padrão da automação", "Default automation profiles"),
                        tr(
                            lang,
                            "Define qual perfil roda normalmente no Desktop e qual assume ao abrir um jogo.",
                            "Choose which profile runs on the Desktop and which activates when a game opens.",
                        ),
                    ))
                    .child(
                        h_flex()
                            .w_full()
                            .bg(rgb(COLOR_PAPER_2))
                            .border_1()
                            .border_color(rgb(COLOR_RULE))
                            .rounded(px(2.))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .p_3p5()
                                    .gap_2()
                                    .border_r_1()
                                    .border_color(rgb(COLOR_RULE))
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(COLOR_MUTED))
                                                    .child(tr(
                                                        lang,
                                                        "Perfil para Desktop",
                                                        "Desktop profile",
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .font_family(mono.clone())
                                                    .text_xs()
                                                    .text_color(rgb(COLOR_ACCENT_2))
                                                    .child(format!(
                                                        "0{}",
                                                        self.config.desktop_profile + 1
                                                    )),
                                            ),
                                    )
                                    .child(Select::new(&self.desktop_select).small()),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .p_3p5()
                                    .gap_2()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(COLOR_MUTED))
                                                    .child(tr(
                                                        lang,
                                                        "Perfil para Games",
                                                        "Games profile",
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .font_family(mono.clone())
                                                    .text_xs()
                                                    .text_color(rgb(COLOR_ACCENT))
                                                    .child(format!(
                                                        "0{}",
                                                        self.config.game_profile + 1
                                                    )),
                                            ),
                                    )
                                    .child(Select::new(&self.game_select).small()),
                            ),
                    ),
            )
            // Ruled table: Profiles & colors (no nested cards!)
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(COLOR_RULE))
                    .child(section_head(
                        tr(lang, "Perfis e cores", "Profiles & colors"),
                        tr(
                            lang,
                            "Clique na cor para abrir o seletor completo ou escolha um preset rápido.",
                            "Click the color swatch for the full picker or pick a quick preset.",
                        ),
                    ))
                    .child(
                        v_flex()
                            .w_full()
                            .mt_2p5()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .children(profile_rows),
                    ),
            )
            // Ruled settings: Tray & system
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(COLOR_RULE))
                    .child(section_head(
                        tr(lang, "Bandeja e sistema", "Tray & system"),
                        tr(
                            lang,
                            "Aparência do ícone na barra do sistema, idioma e integração nativa.",
                            "Tray icon style, language, and native OS integration.",
                        ),
                    ))
                    .child(
                        v_flex()
                            .w_full()
                            .mt_2p5()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .child(
                                h_flex()
                                    .w_full()
                                    .py_2p5()
                                    .border_b_1()
                                    .border_color(rgb(COLOR_RULE_2))
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        v_flex()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgb(COLOR_INK))
                                                    .child(tr(
                                                        lang,
                                                        "Estilo do ícone",
                                                        "Tray icon style",
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(COLOR_MUTED))
                                                    .child(tr(
                                                        lang,
                                                        "Renderização vetorial multi-DPI.",
                                                        "Multi-DPI vector rendering.",
                                                    )),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .border_1()
                                            .border_color(rgb(COLOR_RULE))
                                            .rounded(px(2.))
                                            .child(segment_option(
                                                "style-mouse-ring",
                                                tr(lang, "Mouse ATK", "ATK Mouse"),
                                                is_mouse_ring,
                                                true,
                                                cx.listener(|this, _ev, _window, cx| {
                                                    if this.config.icon_style != IconStyle::MouseRing
                                                    {
                                                        this.config.icon_style =
                                                            IconStyle::MouseRing;
                                                        this.save_config();
                                                        cx.notify();
                                                    }
                                                }),
                                            ))
                                            .child(segment_option(
                                                "style-minimal-badge",
                                                tr(lang, "Minimalista", "Minimal"),
                                                is_minimal,
                                                false,
                                                cx.listener(|this, _ev, _window, cx| {
                                                    if this.config.icon_style
                                                        != IconStyle::MinimalBadge
                                                    {
                                                        this.config.icon_style =
                                                            IconStyle::MinimalBadge;
                                                        this.save_config();
                                                        cx.notify();
                                                    }
                                                }),
                                            )),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .py_2p5()
                                    .border_b_1()
                                    .border_color(rgb(COLOR_RULE_2))
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        v_flex()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgb(COLOR_INK))
                                                    .child(tr(lang, "Idioma", "Language")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(COLOR_MUTED))
                                                    .child(tr(
                                                        lang,
                                                        "Detecta automaticamente o idioma do sistema.",
                                                        "Automatically detects your operating system language.",
                                                    )),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .border_1()
                                            .border_color(rgb(COLOR_RULE))
                                            .rounded(px(2.))
                                            .child(segment_option(
                                                "lang-auto",
                                                "Auto",
                                                lang_pref == LanguagePreference::Auto,
                                                true,
                                                cx.listener(|this, _ev, window, cx| {
                                                    if this.config.language
                                                        != LanguagePreference::Auto
                                                    {
                                                        this.config.language =
                                                            LanguagePreference::Auto;
                                                        this.save_config();
                                                        this.refresh_profile_selects(window, cx);
                                                        cx.notify();
                                                    }
                                                }),
                                            ))
                                            .child(segment_option(
                                                "lang-pt",
                                                "Português",
                                                lang_pref == LanguagePreference::Pt,
                                                true,
                                                cx.listener(|this, _ev, window, cx| {
                                                    if this.config.language
                                                        != LanguagePreference::Pt
                                                    {
                                                        this.config.language =
                                                            LanguagePreference::Pt;
                                                        this.save_config();
                                                        this.refresh_profile_selects(window, cx);
                                                        cx.notify();
                                                    }
                                                }),
                                            ))
                                            .child(segment_option(
                                                "lang-en",
                                                "English",
                                                lang_pref == LanguagePreference::En,
                                                false,
                                                cx.listener(|this, _ev, window, cx| {
                                                    if this.config.language
                                                        != LanguagePreference::En
                                                    {
                                                        this.config.language =
                                                            LanguagePreference::En;
                                                        this.save_config();
                                                        this.refresh_profile_selects(window, cx);
                                                        cx.notify();
                                                    }
                                                }),
                                            )),
                                    ),
                            )
                            .child(ruled_toggle_row(
                                "toggle-battery-ring",
                                tr(lang, "Anel de bateria no ícone", "Battery ring on tray icon"),
                                tr(
                                    lang,
                                    "Exibe o nível de carga ao redor do ícone na bandeja.",
                                    "Displays the charge level around the system tray icon.",
                                ),
                                self.config.show_battery_ring,
                                false,
                                cx.listener(|this, checked: &bool, _window, cx| {
                                    this.config.show_battery_ring = *checked;
                                    this.save_config();
                                    cx.notify();
                                }),
                            ))
                            .when(cfg!(target_os = "linux"), |el| {
                                el.child(ruled_toggle_row(
                                    "toggle-kde-osd",
                                    tr(
                                        lang,
                                        "Aviso OSD no KDE ao trocar de perfil",
                                        "KDE OSD on profile switch",
                                    ),
                                    tr(
                                        lang,
                                        "Mostra indicação nativa do Plasma nas trocas de perfil.",
                                        "Shows a native Plasma overlay whenever the profile changes.",
                                    ),
                                    self.config.show_osd,
                                    false,
                                    cx.listener(|this, checked: &bool, _window, cx| {
                                        this.config.show_osd = *checked;
                                        this.save_config();
                                        cx.notify();
                                    }),
                                ))
                                .child(ruled_toggle_row(
                                    "toggle-low-bat",
                                    tr(
                                        lang,
                                        "Notificar bateria baixa (≤ 15%)",
                                        "Low battery alert (≤ 15%)",
                                    ),
                                    tr(
                                        lang,
                                        "Envia alerta do sistema quando o mouse precisar carregar.",
                                        "Sends a desktop notification when the mouse needs charging.",
                                    ),
                                    self.config.low_battery_notify,
                                    false,
                                    cx.listener(|this, checked: &bool, _window, cx| {
                                        this.config.low_battery_notify = *checked;
                                        this.save_config();
                                        cx.notify();
                                    }),
                                ))
                            })
                            .child(ruled_toggle_row(
                                "toggle-autostart",
                                tr(lang, "Iniciar com o sistema", "Start on login"),
                                tr(
                                    lang,
                                    "Abre o ATK Status na bandeja automaticamente ao fazer login.",
                                    "Automatically launches ATK Status in the tray when you sign in.",
                                ),
                                self.autostart,
                                false,
                                cx.listener(|this, checked: &bool, _window, cx| {
                                    let lang = this.lang();
                                    this.autostart = *checked;
                                    if let Err(e) = set_autostart(this.autostart) {
                                        this.autostart = is_autostart_enabled();
                                        this.set_toast(format!("Autostart: {e}"));
                                    } else {
                                        this.set_toast(tr(
                                            lang,
                                            "Autostart atualizado.",
                                            "Autostart updated.",
                                        ));
                                    }
                                    cx.notify();
                                }),
                            )),
                    ),
            )
    }

    fn render_games_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang();
        let mono = cx.theme().mono_font_family.clone();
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
                    .py_2()
                    .px_2()
                    .border_b_1()
                    .border_color(rgb(COLOR_RULE_2))
                    .hover(|s| s.bg(rgb(COLOR_PAPER_2)))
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
                                    .on_click(cx.listener(
                                        move |this, checked: &bool, _window, cx| {
                                            if let Some(r) = this.config.app_rules.get_mut(idx) {
                                                r.enabled = *checked;
                                                this.save_config();
                                                cx.notify();
                                            }
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_sm()
                                    .text_color(if enabled {
                                        rgb(COLOR_INK)
                                    } else {
                                        rgb(COLOR_MUTED_2)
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
                    .py_2()
                    .px_2()
                    .border_b_1()
                    .border_color(rgb(COLOR_RULE_2))
                    .hover(|s| s.bg(rgb(COLOR_PAPER_2)))
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_2p5()
                            .when(is_auto_game && !already_ignored, |el| {
                                el.child(hairline_tag(tr(lang, "Jogo", "Game"), COLOR_SUCCESS))
                            })
                            .when(already_ignored, |el| {
                                el.child(hairline_tag(
                                    tr(lang, "Ignorado", "Ignored"),
                                    COLOR_MUTED_2,
                                ))
                            })
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(if already_rule {
                                                rgb(COLOR_ACCENT_2)
                                            } else {
                                                rgb(COLOR_INK)
                                            })
                                            .child(proc_name),
                                    )
                                    .when(!proc_path.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .font_family(mono.clone())
                                                .text_xs()
                                                .text_color(rgb(COLOR_MUTED_2))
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
                                        .label(tr(lang, "Ignorar", "Ignore"))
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
                                        .label(tr(lang, "Restaurar", "Restore"))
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
                                hairline_tag(tr(lang, "Na lista", "Added"), COLOR_ACCENT_2)
                                    .into_any_element()
                            } else {
                                Button::new(("add-proc-rule", i))
                                    .xsmall()
                                    .icon(IconName::Plus)
                                    .label(tr(lang, "Regra", "Rule"))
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

        let visible_count = proc_rows.len();

        v_flex()
            .w_full()
            .gap_6()
            // Live detection telemetry bar + master switches
            .child(
                v_flex()
                    .w_full()
                    .gap_3()
                    .child(
                        h_flex()
                            .w_full()
                            .px_3p5()
                            .py_3()
                            .bg(rgb(COLOR_PAPER_2))
                            .border_1()
                            .border_color(rgb(COLOR_RULE))
                            .rounded(px(2.))
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(match live_match {
                                Some(m) => {
                                    let target = self.profile_label(m.target_profile);
                                    let kind = if m.is_custom_rule {
                                        tr(lang, "Regra ativa", "Active rule")
                                    } else {
                                        tr(lang, "Jogo detectado", "Game detected")
                                    };
                                    h_flex()
                                        .items_center()
                                        .gap_2p5()
                                        .child(hairline_tag(
                                            tr(lang, "Ativo", "Active"),
                                            COLOR_ACCENT,
                                        ))
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(COLOR_INK))
                                                .child(format!(
                                                    "{kind}: {}  —  {target}",
                                                    m.display_name
                                                )),
                                        )
                                        .into_any_element()
                                }
                                None => {
                                    let desktop = self.profile_label(self.config.desktop_profile);
                                    h_flex()
                                        .items_center()
                                        .gap_2p5()
                                        .child(hairline_tag("Desktop", COLOR_ACCENT_2))
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(COLOR_MUTED))
                                                .child(match lang {
                                                    Lang::Pt => format!(
                                                        "Nenhum jogo ou regra aberto agora — usando {desktop}"
                                                    ),
                                                    Lang::En => format!(
                                                        "No game or rule active right now — using {desktop}"
                                                    ),
                                                }),
                                        )
                                        .into_any_element()
                                }
                            })
                            .child(
                                Button::new("refresh-procs")
                                    .small()
                                    .icon(IconName::RefreshCw)
                                    .label(tr(lang, "Atualizar", "Refresh"))
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.refresh_processes(cx);
                                    })),
                            ),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .child(ruled_toggle_row(
                                "toggle-auto-switch",
                                tr(lang, "Troca automática de perfil", "Automatic profile switching"),
                                tr(
                                    lang,
                                    "Alterna o perfil do mouse conforme o jogo ou programa aberto.",
                                    "Automatically switches mouse profile based on running games or apps.",
                                ),
                                self.config.auto_switch_enabled,
                                false,
                                cx.listener(|this, checked: &bool, _window, cx| {
                                    this.config.auto_switch_enabled = *checked;
                                    this.save_config();
                                    cx.notify();
                                }),
                            ))
                            .child(ruled_toggle_row(
                                "toggle-auto-detect",
                                tr(lang, "Detectar jogos automaticamente", "Auto-detect games"),
                                tr(
                                    lang,
                                    "Steam, Epic Games, Riot, Xbox, GOG, Lutris, Heroic, Wine/Proton e Unreal.",
                                    "Steam, Epic Games, Riot, Xbox, GOG, Lutris, Heroic, Wine/Proton & Unreal.",
                                ),
                                self.config.auto_detect_games,
                                !self.config.auto_switch_enabled,
                                cx.listener(|this, checked: &bool, _window, cx| {
                                    this.config.auto_detect_games = *checked;
                                    this.save_config();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            // Custom rules section
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(COLOR_RULE))
                    .child(section_head(
                        tr(lang, "Regras personalizadas", "Custom rules"),
                        tr(
                            lang,
                            "Defina um perfil específico para qualquer jogo ou aplicativo.",
                            "Assign a dedicated profile to any game or desktop application.",
                        ),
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
                                    .label(tr(lang, "Adicionar", "Add"))
                                    .disabled(!can_add_manual)
                                    .on_click(cx.listener(|this, _ev, window, cx| {
                                        this.add_manual_rule(window, cx);
                                    })),
                            ),
                    )
                    .child(if rule_rows.is_empty() {
                        div()
                            .mt_3()
                            .py_3()
                            .text_xs()
                            .text_color(rgb(COLOR_MUTED_2))
                            .child(tr(
                                lang,
                                "Nenhuma regra personalizada ainda. Digite um executável acima ou escolha um programa aberto abaixo.",
                                "No custom rules yet. Type an executable above or pick a running program below.",
                            ))
                            .into_any_element()
                    } else {
                        div()
                            .mt_3()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .max_h(px(160.))
                            .overflow_y_scrollbar()
                            .child(v_flex().w_full().children(rule_rows))
                            .into_any_element()
                    }),
            )
            // Running processes section
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(COLOR_RULE))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                h_flex()
                                    .items_baseline()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(COLOR_INK))
                                            .child(tr(
                                                lang,
                                                "Programas abertos agora",
                                                "Currently running programs",
                                            )),
                                    )
                                    .child(
                                        div()
                                            .font_family(mono.clone())
                                            .text_xs()
                                            .text_color(rgb(COLOR_MUTED_2))
                                            .child(format!("{visible_count}")),
                                    ),
                            )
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
                                                        .text_color(rgb(COLOR_MUTED_2)),
                                                ),
                                        ),
                                    )
                                    .child(
                                        Checkbox::new("show-system-procs")
                                            .label(tr(lang, "Sistema", "System"))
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
                            .py_3()
                            .text_xs()
                            .text_color(rgb(COLOR_MUTED_2))
                            .child(tr(
                                lang,
                                "Nenhum processo encontrado com este filtro.",
                                "No running processes match this filter.",
                            ))
                            .into_any_element()
                    } else {
                        div()
                            .mt_2p5()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .max_h(px(210.))
                            .overflow_y_scrollbar()
                            .child(v_flex().w_full().children(proc_rows))
                            .into_any_element()
                    }),
            )
    }

    fn render_battery_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang();
        let mono = cx.theme().mono_font_family.clone();
        let s = &self.battery_stats;
        let storage = &self.battery_storage;

        let cur_lvl_text = s
            .current_level
            .map(|l| format!("{l}%"))
            .unwrap_or_else(|| "--".into());
        let cur_sub_text = if s.is_charging {
            tr(lang, "Carregando agora", "Charging now").to_string()
        } else if let Some(mv) = s.current_mv {
            format!(
                "{mv} mV · {}",
                s.last_os
                    .as_deref()
                    .map(pretty_os_name)
                    .unwrap_or_else(|| tr(lang, "sem dados", "no data"))
            )
        } else if let Some(ref os) = s.last_os {
            format!(
                "{}: {}",
                tr(lang, "Último registro", "Last sample"),
                pretty_os_name(os)
            )
        } else {
            tr(lang, "Aguardando primeira leitura", "Waiting for first reading").to_string()
        };

        let drain_text = s
            .drain_per_hour_active
            .map(|r| format!("{r:.2}%/h"))
            .unwrap_or_else(|| "--".into());
        let drain_sub = if s.drain_per_hour_active.is_some() {
            tr(lang, "média em uso ativo", "avg during active use")
        } else {
            tr(lang, "coletando amostras...", "collecting samples...")
        };

        let rem_text = s
            .est_remaining_hours
            .map(|h| format!("~{}", format_hours_estimate(h)))
            .unwrap_or_else(|| "--".into());
        let rem_sub = s
            .est_full_charge_hours
            .map(|h| format!("100% ≈ {}", format_hours_estimate(h)))
            .unwrap_or_else(|| {
                tr(lang, "após primeira queda", "after first drop").to_string()
            });

        let total_time_text = format_duration_hm(s.total_active_secs);
        let cycle_time_sub = format!(
            "{}: {}",
            tr(lang, "ciclo atual", "current cycle"),
            format_duration_hm(s.cycle_active_secs)
        );

        // Weekday bar chart scaling: prefer drain %, fallback to active_secs if drain is 0
        let max_drain = s
            .weekday_stats
            .iter()
            .map(|w| w.drain_pct)
            .max()
            .unwrap_or(0);
        let max_secs = s
            .weekday_stats
            .iter()
            .map(|w| w.active_secs)
            .max()
            .unwrap_or(0);
        let use_drain_bars = max_drain > 0;

        let mut weekday_cols = Vec::with_capacity(7);
        for w in &s.weekday_stats {
            let is_today = w.weekday_idx == s.today_weekday_idx;
            let ratio = if use_drain_bars {
                w.drain_pct as f32 / max_drain.max(1) as f32
            } else if max_secs > 0 {
                w.active_secs as f32 / max_secs as f32
            } else {
                0.0
            };
            let bar_h = if ratio > 0.0 {
                (ratio * 84.0).clamp(6.0, 84.0)
            } else {
                2.0
            };
            let bar_color = if ratio <= 0.0 {
                COLOR_RULE
            } else if is_today || (use_drain_bars && w.drain_pct == max_drain) {
                COLOR_ACCENT
            } else {
                COLOR_ACCENT_2
            };

            let top_val = if use_drain_bars {
                if w.drain_pct > 0 {
                    format!("{}%", w.drain_pct)
                } else {
                    "0%".into()
                }
            } else {
                format_duration_hm(w.active_secs)
            };

            weekday_cols.push(
                v_flex()
                    .flex_1()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(if ratio > 0.0 {
                                rgb(COLOR_INK_2)
                            } else {
                                rgb(COLOR_MUTED_2)
                            })
                            .child(top_val),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(88.))
                            .flex()
                            .items_end()
                            .justify_center()
                            .child(
                                div()
                                    .w(px(26.))
                                    .h(px(bar_h))
                                    .rounded(px(2.))
                                    .bg(rgb(bar_color)),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if is_today {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if is_today {
                                rgb(COLOR_INK)
                            } else {
                                rgb(COLOR_MUTED)
                            })
                            .child(w.label(lang)),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(rgb(COLOR_MUTED_2))
                            .child(format_duration_hm(w.active_secs)),
                    ),
            );
        }

        // Linux vs Windows split percentages
        let os_total = (s.total_linux_secs + s.total_windows_secs).max(1);
        let linux_pct = ((s.total_linux_secs as f64 / os_total as f64) * 100.0).round() as u32;
        let win_pct = if s.total_linux_secs + s.total_windows_secs == 0 {
            0
        } else {
            100u32.saturating_sub(linux_pct)
        };
        let linux_flex = (s.total_linux_secs as f32).max(0.0);
        let win_flex = (s.total_windows_secs as f32).max(0.0);

        let cycle_drop_str = match (s.cycle_start_level, s.current_level) {
            (Some(start), Some(cur)) => format!("{start}% → {cur}% (-{}%)", s.cycle_drain_pct),
            _ => "--".into(),
        };

        // Recent 7-day rows
        let mut daily_rows = Vec::with_capacity(s.daily_stats.len());
        for d in s.daily_stats.iter().rev() {
            let has_data = d.active_secs > 0 || d.drain_pct > 0;
            let os_split = if d.linux_secs > 0 && d.windows_secs > 0 {
                format!(
                    "Linux {} / Win {}",
                    format_duration_hm(d.linux_secs),
                    format_duration_hm(d.windows_secs)
                )
            } else if d.linux_secs > 0 {
                format!("Linux {}", format_duration_hm(d.linux_secs))
            } else if d.windows_secs > 0 {
                format!("Windows {}", format_duration_hm(d.windows_secs))
            } else {
                "—".into()
            };

            daily_rows.push(
                h_flex()
                    .w_full()
                    .py_1p5()
                    .px_2()
                    .border_b_1()
                    .border_color(rgb(COLOR_RULE_2))
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(54.))
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(if has_data {
                                rgb(COLOR_INK)
                            } else {
                                rgb(COLOR_MUTED_2)
                            })
                            .child(d.date_label.clone()),
                    )
                    .child(
                        div()
                            .w(px(40.))
                            .text_xs()
                            .text_color(rgb(COLOR_MUTED))
                            .child(d.weekday_label(lang)),
                    )
                    .child(
                        div()
                            .w(px(86.))
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(if has_data {
                                rgb(COLOR_INK_2)
                            } else {
                                rgb(COLOR_MUTED_2)
                            })
                            .child(format_duration_hm(d.active_secs)),
                    )
                    .child(
                        div()
                            .w(px(64.))
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(if d.drain_pct > 0 {
                                rgb(COLOR_ACCENT)
                            } else {
                                rgb(COLOR_MUTED_2)
                            })
                            .child(if d.drain_pct > 0 {
                                format!("-{}%", d.drain_pct)
                            } else {
                                "0%".into()
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(rgb(COLOR_MUTED))
                            .truncate()
                            .child(os_split),
                    ),
            );
        }

        let confirm_clear_active = self
            .confirm_clear_battery
            .is_some_and(|t| t.elapsed() < Duration::from_secs(5));

        v_flex()
            .w_full()
            .gap_6()
            // 4-Column Rim Telemetry Strip
            .child(
                h_flex()
                    .w_full()
                    .bg(rgb(COLOR_PAPER_2))
                    .border_1()
                    .border_color(rgb(COLOR_RULE))
                    .rounded(px(2.))
                    .child(metric_cell(
                        tr(lang, "Bateria atual", "Current battery"),
                        cur_lvl_text,
                        cur_sub_text,
                        if s.is_charging {
                            COLOR_SUCCESS
                        } else {
                            COLOR_INK
                        },
                        true,
                        mono.clone(),
                    ))
                    .child(metric_cell(
                        tr(lang, "Consumo / hora", "Drain / hour"),
                        drain_text,
                        drain_sub.into(),
                        COLOR_INK,
                        true,
                        mono.clone(),
                    ))
                    .child(metric_cell(
                        tr(lang, "Autonomia restante", "Est. remaining"),
                        rem_text,
                        rem_sub,
                        COLOR_ACCENT,
                        true,
                        mono.clone(),
                    ))
                    .child(metric_cell(
                        tr(lang, "Tempo ativo total", "Total active time"),
                        total_time_text,
                        cycle_time_sub,
                        COLOR_ACCENT_2,
                        false,
                        mono.clone(),
                    )),
            )
            // Weekday Consumption Bar Chart
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(COLOR_RULE))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(section_head(
                                tr(lang, "Consumo por dia da semana", "Consumption by day of week"),
                                tr(
                                    lang,
                                    "Porcentagem drenada e tempo ativo somados entre Linux e Windows.",
                                    "Battery percentage drained and active hours combined across Linux & Windows.",
                                ),
                            ))
                            .child(
                                Button::new("refresh-battery-stats")
                                    .small()
                                    .icon(IconName::RefreshCw)
                                    .label(tr(lang, "Atualizar", "Refresh"))
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.refresh_battery_stats(cx);
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .mt_3()
                            .px_3()
                            .py_3p5()
                            .bg(rgb(COLOR_PAPER_2))
                            .border_1()
                            .border_color(rgb(COLOR_RULE))
                            .rounded(px(2.))
                            .items_end()
                            .gap_2()
                            .children(weekday_cols),
                    ),
            )
            // Current Cycle + Linux vs Windows Breakdown
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(COLOR_RULE))
                    .child(section_head(
                        tr(
                            lang,
                            "Ciclo atual e divisão por sistema",
                            "Current cycle & OS breakdown",
                        ),
                        tr(
                            lang,
                            "Tempo real com o mouse ativo (ignora períodos em repouso ou PC desligado).",
                            "Real awake usage time (excludes mouse sleep and powered-off gaps).",
                        ),
                    ))
                    .child(
                        v_flex()
                            .w_full()
                            .mt_3()
                            .gap_2()
                            .child(
                                h_flex()
                                    .w_full()
                                    .h(px(6.))
                                    .bg(rgb(COLOR_RULE_2))
                                    .rounded(px(1.))
                                    .overflow_hidden()
                                    .when(linux_flex > 0.0, |el| {
                                        el.child(
                                            div()
                                                .h_full()
                                                .flex_grow(linux_flex)
                                                .flex_basis(px(0.))
                                                .bg(rgb(COLOR_ACCENT_2)),
                                        )
                                    })
                                    .when(win_flex > 0.0, |el| {
                                        el.child(
                                            div()
                                                .h_full()
                                                .flex_grow(win_flex)
                                                .flex_basis(px(0.))
                                                .bg(rgb(COLOR_ACCENT)),
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_2()
                                            .child(color_chip(rgb(COLOR_ACCENT_2).into(), 8.0))
                                            .child(
                                                div()
                                                    .font_family(mono.clone())
                                                    .text_xs()
                                                    .text_color(rgb(COLOR_INK_2))
                                                    .child(format!(
                                                        "Linux: {} ({linux_pct}%)",
                                                        format_duration_hm(s.total_linux_secs)
                                                    )),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_2()
                                            .child(color_chip(rgb(COLOR_ACCENT).into(), 8.0))
                                            .child(
                                                div()
                                                    .font_family(mono.clone())
                                                    .text_xs()
                                                    .text_color(rgb(COLOR_INK_2))
                                                    .child(format!(
                                                        "Windows: {} ({win_pct}%)",
                                                        format_duration_hm(s.total_windows_secs)
                                                    )),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .mt_3()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .child(info_row(
                                tr(lang, "Desde a carga", "Since charge"),
                                match lang {
                                    Lang::Pt => format!(
                                        "{} decorridos · {} ativo",
                                        format_duration_hm(s.cycle_elapsed_secs),
                                        format_duration_hm(s.cycle_active_secs)
                                    ),
                                    Lang::En => format!(
                                        "{} elapsed · {} active",
                                        format_duration_hm(s.cycle_elapsed_secs),
                                        format_duration_hm(s.cycle_active_secs)
                                    ),
                                },
                                mono.clone(),
                            ))
                            .child(info_row(
                                tr(lang, "Queda no ciclo", "Cycle drop"),
                                cycle_drop_str,
                                mono.clone(),
                            ))
                            .child(info_row(
                                tr(lang, "Histórico", "History"),
                                match lang {
                                    Lang::Pt => format!(
                                        "{} amostras · {} ciclos completos",
                                        s.total_samples, s.completed_cycles
                                    ),
                                    Lang::En => format!(
                                        "{} samples · {} completed cycles",
                                        s.total_samples, s.completed_cycles
                                    ),
                                },
                                mono.clone(),
                            )),
                    ),
            )
            // Recent 7 days table
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(COLOR_RULE))
                    .child(section_head(
                        tr(lang, "Últimos 7 dias", "Last 7 days"),
                        tr(
                            lang,
                            "Resumo diário de uso ativo e consumo de bateria.",
                            "Daily active usage and battery consumption summary.",
                        ),
                    ))
                    .child(
                        v_flex()
                            .w_full()
                            .mt_2p5()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .children(daily_rows),
                    ),
            )
            // Cross-OS Sync configuration
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(COLOR_RULE))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(section_head(
                                tr(
                                    lang,
                                    "Sincronização Linux e Windows",
                                    "Linux & Windows sync",
                                ),
                                storage.status_label(lang),
                            ))
                            .child(if storage.is_synced() {
                                hairline_tag(tr(lang, "Sincronizado", "Synced"), COLOR_SUCCESS)
                            } else {
                                hairline_tag("Local", COLOR_MUTED)
                            }),
                    )
                    .child(
                        div()
                            .mt_2p5()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .child(info_row(
                                tr(lang, "Arquivo ativo", "Active file"),
                                storage.active_path.display().to_string(),
                                mono.clone(),
                            )),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .mt_3()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.battery_sync_input).small()),
                            )
                            .child(
                                Button::new("save-battery-sync")
                                    .small()
                                    .label(tr(lang, "Salvar", "Save"))
                                    .on_click(cx.listener(|this, _ev, window, cx| {
                                        this.save_battery_sync_path(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("reset-battery-sync")
                                    .ghost()
                                    .small()
                                    .label("Auto")
                                    .on_click(cx.listener(|this, _ev, window, cx| {
                                        this.battery_sync_input.update(cx, |input, cx| {
                                            input.set_value("", window, cx);
                                        });
                                        this.save_battery_sync_path(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("clear-battery-history")
                                    .ghost()
                                    .small()
                                    .label(if confirm_clear_active {
                                        tr(lang, "Confirmar limpeza?", "Confirm clear?")
                                    } else {
                                        tr(lang, "Limpar", "Clear")
                                    })
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        let lang = this.lang();
                                        let confirmed = this
                                            .confirm_clear_battery
                                            .is_some_and(|t| t.elapsed() < Duration::from_secs(5));
                                        if confirmed {
                                            this.confirm_clear_battery = None;
                                            match clear_history(&this.config) {
                                                Ok(()) => {
                                                    let (storage, samples) =
                                                        load_samples(&this.config);
                                                    this.battery_storage = storage;
                                                    this.battery_stats = compute_battery_stats(
                                                        &samples,
                                                        unix_now(),
                                                        local_utc_offset_secs(),
                                                    );
                                                    this.set_toast(tr(
                                                        lang,
                                                        "Histórico de bateria limpo.",
                                                        "Battery history cleared.",
                                                    ));
                                                }
                                                Err(e) => this.set_toast(e),
                                            }
                                        } else {
                                            this.confirm_clear_battery = Some(Instant::now());
                                            this.set_toast(tr(
                                                lang,
                                                "Clique novamente em 'Confirmar limpeza?' para apagar o histórico.",
                                                "Click 'Confirm clear?' again to wipe battery history.",
                                            ));
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }

    fn render_updates_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang();
        let mono = cx.theme().mono_font_family.clone();
        let exe_path = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| tr(lang, "Desconhecido", "Unknown").into());
        let cfg_path = AppConfig::config_path().display().to_string();

        let status_color = match self.update_status {
            UpdateStatusKind::Error => COLOR_DANGER,
            UpdateStatusKind::Available => COLOR_ACCENT,
            UpdateStatusKind::UpToDate => COLOR_SUCCESS,
            _ => COLOR_MUTED,
        };

        let update_info = self.update_info.clone();

        v_flex()
            .w_full()
            .gap_6()
            // Version & update action strip
            .child(
                v_flex()
                    .w_full()
                    .gap_3()
                    .child(
                        h_flex()
                            .w_full()
                            .p_4()
                            .bg(rgb(COLOR_PAPER_2))
                            .border_1()
                            .border_color(rgb(COLOR_RULE))
                            .rounded(px(2.))
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        h_flex()
                                            .items_baseline()
                                            .gap_2p5()
                                            .child(
                                                div()
                                                    .font_family(mono.clone())
                                                    .text_xl()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(COLOR_INK))
                                                    .child(format!("v{CURRENT_VERSION}")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(COLOR_MUTED))
                                                    .child(tr(
                                                        lang,
                                                        "Interface GPUI",
                                                        "GPUI Interface",
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(status_color))
                                            .child(self.update_message.clone()),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new("check-updates-btn")
                                            .small()
                                            .icon(IconName::RefreshCw)
                                            .label(if self.update_busy {
                                                tr(lang, "Verificando...", "Checking...")
                                            } else {
                                                tr(lang, "Verificar agora", "Check now")
                                            })
                                            .disabled(self.update_busy)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.start_update_check(cx);
                                            })),
                                    )
                                    .when_some(update_info.clone(), |el, info| {
                                        let label = match lang {
                                            Lang::Pt => format!("Instalar v{}", info.version),
                                            Lang::En => format!("Install v{}", info.version),
                                        };
                                        el.child(
                                            Button::new("install-update-btn")
                                                .primary()
                                                .small()
                                                .icon(IconName::ArrowDown)
                                                .label(label)
                                                .disabled(self.update_busy)
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.start_update_install(info.clone(), cx);
                                                    },
                                                )),
                                        )
                                    }),
                            ),
                    )
                    .when_some(
                        update_info.filter(|i| !i.notes.trim().is_empty()),
                        |el, info| {
                            el.child(
                                div()
                                    .w_full()
                                    .p_3p5()
                                    .bg(rgb(COLOR_PAPER_3))
                                    .border_1()
                                    .border_color(rgb(COLOR_RULE_2))
                                    .rounded(px(2.))
                                    .max_h(px(150.))
                                    .overflow_y_scrollbar()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(COLOR_INK_2))
                                            .child(info.notes.trim().to_string()),
                                    ),
                            )
                        },
                    )
                    .child(
                        div()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .child(ruled_toggle_row(
                                "toggle-auto-update",
                                tr(
                                    lang,
                                    "Atualização automática via GitHub Releases",
                                    "Automatic updates via GitHub Releases",
                                ),
                                tr(
                                    lang,
                                    "Baixa e instala novas versões em segundo plano quando disponíveis.",
                                    "Downloads and installs new releases automatically in the background.",
                                ),
                                self.config.auto_update,
                                false,
                                cx.listener(|this, checked: &bool, _window, cx| {
                                    this.config.auto_update = *checked;
                                    this.save_config();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            // Installation & files table
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(COLOR_RULE))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(section_head(
                                tr(lang, "Instalação e arquivos", "Installation & files"),
                                tr(
                                    lang,
                                    "Caminhos locais usados por esta instância.",
                                    "Local paths used by this installation.",
                                ),
                            ))
                            .child(
                                Button::new("open-config-folder")
                                    .small()
                                    .icon(IconName::FolderOpen)
                                    .label(tr(lang, "Abrir pasta", "Open folder"))
                                    .on_click(|_ev, _window, _cx| {
                                        open_config_folder();
                                    }),
                            ),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .mt_2p5()
                            .border_t_1()
                            .border_color(rgb(COLOR_RULE_2))
                            .child(info_row(
                                tr(lang, "Executável", "Executable"),
                                exe_path,
                                mono.clone(),
                            ))
                            .child(info_row(
                                tr(lang, "Configuração", "Configuration"),
                                cfg_path,
                                mono.clone(),
                            ))
                            .child(info_row(
                                tr(lang, "Repositório", "Repository"),
                                format!("https://github.com/{GITHUB_REPO}"),
                                mono,
                            )),
                    ),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .bg(rgb(COLOR_PAPER))
            .text_color(rgb(COLOR_INK))
            .child(self.render_header(cx))
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        div().w_full().px_6().py_5().child(match self.tab {
                            SettingsTab::Profiles => {
                                self.render_profiles_tab(cx).into_any_element()
                            }
                            SettingsTab::GamesAndApps => {
                                self.render_games_tab(cx).into_any_element()
                            }
                            SettingsTab::Battery => {
                                self.render_battery_tab(cx).into_any_element()
                            }
                            SettingsTab::Updates => {
                                self.render_updates_tab(cx).into_any_element()
                            }
                        }),
                    ),
            )
            .child(self.render_footer(cx))
    }
}

fn pretty_os_name(os: &str) -> &'static str {
    match os {
        "linux" => "Linux",
        "windows" => "Windows",
        _ => "Outro",
    }
}

fn metric_cell(
    label: &'static str,
    value: String,
    subtitle: String,
    value_color: u32,
    right_border: bool,
    mono: SharedString,
) -> gpui::Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .p_3p5()
        .gap_1()
        .when(right_border, |el| el.border_r_1().border_color(rgb(COLOR_RULE)))
        .child(
            div()
                .text_xs()
                .text_color(rgb(COLOR_MUTED))
                .child(label),
        )
        .child(
            div()
                .font_family(mono)
                .text_xl()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(value_color))
                .truncate()
                .child(value),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(COLOR_MUTED_2))
                .truncate()
                .child(subtitle),
        )
}

fn section_head(title: impl Into<SharedString>, subtitle: impl Into<SharedString>) -> gpui::Div {
    v_flex()
        .gap_0p5()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(COLOR_INK))
                .child(title.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(COLOR_MUTED))
                .child(subtitle.into()),
        )
}

fn color_chip(color: Hsla, size_px: f32) -> gpui::Div {
    div()
        .w(px(size_px))
        .h(px(size_px))
        .rounded(px(2.))
        .bg(color)
        .flex_shrink_0()
}

fn hairline_tag(text: impl Into<SharedString>, color_hex: u32) -> gpui::Div {
    div()
        .px_2()
        .py_0p5()
        .rounded(px(2.))
        .border_1()
        .border_color(rgb(color_hex))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color_hex))
        .flex_shrink_0()
        .child(text.into())
}

fn segment_option(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    active: bool,
    right_border: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .cursor_pointer()
        .when(right_border, |el| el.border_r_1().border_color(rgb(COLOR_RULE)))
        .bg(if active {
            rgb(COLOR_ACCENT)
        } else {
            rgb(COLOR_PAPER_2)
        })
        .when(!active, |el| el.hover(|s| s.bg(rgb(COLOR_HOVER))))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active {
            rgb(COLOR_ACCENT_INK)
        } else {
            rgb(COLOR_INK_2)
        })
        .child(label)
        .on_click(on_click)
}

fn info_row(label: &str, value: String, mono: SharedString) -> gpui::Div {
    h_flex()
        .w_full()
        .py_2()
        .border_b_1()
        .border_color(rgb(COLOR_RULE_2))
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(108.))
                .text_xs()
                .text_color(rgb(COLOR_MUTED))
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(mono)
                .text_xs()
                .text_color(rgb(COLOR_INK_2))
                .truncate()
                .child(value),
        )
}

fn ruled_toggle_row(
    id: impl Into<gpui::ElementId>,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
    on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    h_flex()
        .w_full()
        .py_2p5()
        .border_b_1()
        .border_color(rgb(COLOR_RULE_2))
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
                            rgb(COLOR_MUTED_2)
                        } else {
                            rgb(COLOR_INK)
                        })
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(COLOR_MUTED))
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

fn apply_rim_night_theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let theme = Theme::global_mut(cx);
    theme.radius = px(2.);
    theme.radius_lg = px(3.);
    theme.shadow = false;

    theme.colors.background = rgb(COLOR_PAPER).into();
    theme.colors.foreground = rgb(COLOR_INK).into();
    theme.colors.secondary = rgb(COLOR_PAPER_2).into();
    theme.colors.secondary_foreground = rgb(COLOR_INK).into();
    theme.colors.secondary_hover = rgb(COLOR_HOVER).into();
    theme.colors.secondary_active = rgb(COLOR_PAPER_3).into();
    theme.colors.popover = rgb(COLOR_PAPER_2).into();
    theme.colors.popover_foreground = rgb(COLOR_INK).into();
    theme.colors.border = rgb(COLOR_RULE).into();
    theme.colors.input = rgb(COLOR_RULE).into();
    theme.colors.muted = rgb(COLOR_PAPER_3).into();
    theme.colors.muted_foreground = rgb(COLOR_MUTED).into();
    theme.colors.accent = rgb(COLOR_HOVER).into();
    theme.colors.accent_foreground = rgb(COLOR_INK).into();
    theme.colors.list = rgb(COLOR_PAPER_2).into();
    theme.colors.list_hover = rgb(COLOR_HOVER).into();
    theme.colors.list_active = rgb(COLOR_PAPER_3).into();
    theme.colors.list_active_border = rgb(COLOR_ACCENT).into();
    theme.colors.primary = rgb(COLOR_ACCENT).into();
    theme.colors.primary_hover = rgb(COLOR_ACCENT_HOVER).into();
    theme.colors.primary_active = rgb(COLOR_ACCENT_HOVER).into();
    theme.colors.primary_foreground = rgb(COLOR_ACCENT_INK).into();
    theme.colors.button_primary = rgb(COLOR_ACCENT).into();
    theme.colors.button_primary_hover = rgb(COLOR_ACCENT_HOVER).into();
    theme.colors.button_primary_active = rgb(COLOR_ACCENT_HOVER).into();
    theme.colors.button_primary_foreground = rgb(COLOR_ACCENT_INK).into();
    theme.colors.ring = rgb(COLOR_ACCENT).into();
}

pub fn run_settings_gui(config: AppConfig, initial_tab: Option<&str>) -> Result<(), String> {
    let start_tab = SettingsTab::from_arg(initial_tab);
    let app = gpui_platform::application().with_assets(Assets);

    app.run(move |cx| {
        gpui_component::init(cx);
        apply_rim_night_theme(cx);

        // Exit cleanly when the settings window is closed
        cx.on_window_closed(|cx, _window_id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let window_title = tr(
            config.lang(),
            "ATK Status — Configurações",
            "ATK Status — Settings",
        );
        let bounds = WindowBounds::centered(None, size(px(820.), px(660.)), cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            window_min_size: Some(size(px(680.), px(500.))),
            titlebar: Some(TitlebarOptions {
                title: Some(window_title.into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            app_id: Some("atk-status".into()),
            window_decorations: Some(WindowDecorations::Server),
            focus: true,
            show: true,
            ..Default::default()
        };

        let open_task = cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| SettingsView::new(config, start_tab, window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        });

        cx.spawn(async move |cx| match open_task.await {
            Ok(_) => {
                let _ = cx.update(|cx| cx.activate(true));
            }
            Err(e) => {
                eprintln!("[atk-status] Falha ao abrir janela de configurações: {e:?}");
                let _ = cx.update(|cx| cx.quit());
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
