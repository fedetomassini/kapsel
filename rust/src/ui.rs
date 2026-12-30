use crate::brand::UiIcon;
use std::collections::{BTreeMap, BTreeSet};
#[path = "ui/activity.rs"]
mod activity;
#[path = "ui/inventory.rs"]
mod inventory;
#[path = "ui/log_cleanup.rs"]
mod log_cleanup;
#[path = "ui/operations.rs"]
mod operations;
#[path = "ui/preferences.rs"]
mod preferences;
#[path = "ui/quick_search.rs"]
mod quick_search;
#[path = "ui/self_update.rs"]
mod self_update;
#[path = "ui/settings.rs"]
mod settings;
use settings::Page;

use gpui::{
    App, ClipboardItem, Context, Entity, FocusHandle, Focusable, KeyBinding, ScrollHandle,
    ScrollStrategy, SharedString, Subscription, UniformListScrollHandle, Window, WindowControlArea,
    actions, div, prelude::*, px, uniform_list,
};
use gpui_component::{
    ActiveTheme, Disableable, Icon, Selectable,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt, DropdownMenu, PopupMenuItem},
    scroll::ScrollableElement,
};
use kapsel::catalog::{Application, CatalogFilter, SearchCatalog};
use kapsel::preferences::{CatalogFlag, Density, StartupPage};

use crate::theme::{
    ACCENT, Appearance, BACKGROUND, BORDER, HOVER, MUTED, Mode, SCHEMES, SELECTION, SIDEBAR,
    SUCCESS, SURFACE, TEXT, rgb, soft_text,
};

actions!(
    kapsel,
    [
        FocusSearch,
        FocusCatalog,
        ClearSearch,
        ToggleDetails,
        NextApp,
        PreviousApp,
        FirstApp,
        LastApp,
        QuickSearch,
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-f", FocusSearch, Some("Kapsel")),
        KeyBinding::new("ctrl-k", QuickSearch, Some("Kapsel")),
        // Inputs have built-in editing/find bindings. Override at the same context/precedence
        // instead of racing them from the low-level keyboard interceptor.
        KeyBinding::new("ctrl-f", FocusSearch, Some("Input")),
        KeyBinding::new("ctrl-k", QuickSearch, Some("Input")),
        KeyBinding::new("ctrl-l", FocusCatalog, Some("Kapsel")),
        KeyBinding::new("ctrl-i", ToggleDetails, Some("Kapsel")),
        KeyBinding::new("escape", ClearSearch, Some("Kapsel")),
        KeyBinding::new("down", NextApp, Some("CatalogList")),
        KeyBinding::new("up", PreviousApp, Some("CatalogList")),
        KeyBinding::new("home", FirstApp, Some("CatalogList")),
        KeyBinding::new("end", LastApp, Some("CatalogList")),
    ]);
}

pub(crate) struct Runners {
    pub(crate) packages: kapsel::packages::Runner,
    pub(crate) inventory: inventory::Scanner,
    pub(crate) self_update: Option<self_update::Checker>,
}

pub struct CatalogView {
    appearance: Appearance,
    settings: Option<Page>,
    settings_scroll: ScrollHandle,
    settings_search: Entity<InputState>,
    settings_query: String,
    _settings_search_subscription: Subscription,
    about: settings::AboutInfo,
    notices: Option<std::path::PathBuf>,
    updates: self_update::Updates,
    inventory: inventory::Inventory,
    inventory_scanner: inventory::Scanner,
    applications: SearchCatalog,
    categories: Vec<(String, [usize; 3])>,
    filter: CatalogFilter,
    visible: Vec<usize>,
    selected_key: Option<String>,
    search: Entity<InputState>,
    list_focus: FocusHandle,
    scroll: UniformListScrollHandle,
    details_scroll: ScrollHandle,
    show_details: bool,
    feedback: Option<String>,
    _search_subscription: Subscription,
    quick_input: Entity<InputState>,
    quick_results: Vec<usize>,
    quick_row: usize,
    quick_open: bool,
    previous_focus: Option<FocusHandle>,
    _quick_subscription: Subscription,
    _shortcut_subscription: Subscription,
    favorites: BTreeSet<String>,
    favorites_only: bool,
    favorites_error: Option<String>,
    preferences: preferences::Persistence,
    _bounds_subscription: Subscription,
    provider: kapsel::packages::Provider,
    pending_operation: Option<operations::PendingOperation>,
    batch: operations::Batch,
    operation_focus: FocusHandle,
    operation_running: bool,
    activity_open: bool,
    activity: activity::ActivityState,
    cleanup: log_cleanup::CleanupState,
    log_directory: Result<std::path::PathBuf, String>,
    package_runner: kapsel::packages::Runner,
}

impl CatalogView {
    pub fn new(
        applications: Vec<Application>,
        preferences: Result<Option<kapsel::preferences::Preferences>, String>,
        log_directory: Result<std::path::PathBuf, String>,
        runners: Runners,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (session, preferences_error) = match preferences {
            Ok(session) => (session, None),
            Err(error) => (None, Some(error)),
        };
        let startup = session
            .as_ref()
            .map(|s| s.startup_page())
            .unwrap_or_default();
        let mut categories = BTreeMap::new();
        for app in &applications {
            let counts = categories.entry(app.category.clone()).or_insert([0; 3]);
            counts[0] += 1;
            counts[1] += usize::from(app.winget_id.is_some());
            counts[2] += usize::from(app.choco_id.is_some());
        }
        // Startup page wins for Favorites/Installed/Updates; remembered filters only fill All.
        let remembered_category = (startup == StartupPage::All
            && session
                .as_ref()
                .is_some_and(|s| s.catalog_flag(CatalogFlag::RememberLastCategory)))
        .then(|| session.as_ref().and_then(|s| s.last_category()))
        .flatten()
        .filter(|category| categories.contains_key(category));
        let remembered_query = (startup == StartupPage::All
            && session
                .as_ref()
                .is_some_and(|s| s.catalog_flag(CatalogFlag::RememberLastSearch)))
        .then(|| session.as_ref().and_then(|s| s.last_search()))
        .flatten()
        .unwrap_or_default();
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search applications, descriptions, package IDs…")
                .default_value(remembered_query.clone())
                .clean_on_escape()
        });
        let subscription = cx.subscribe(&search, |this, search, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.filter.query = search.read(cx).value().to_string();
                this.refilter(cx);
            }
        });
        let quick_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Find an application…"));
        let quick_subscription = cx.subscribe(&quick_input, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                let filter = CatalogFilter {
                    query: input.read(cx).value().to_string(),
                    ..Default::default()
                };
                this.quick_results = this.catalog_matches(&filter);
                this.quick_row = 0;
                cx.notify();
            }
        });
        let filter = CatalogFilter {
            query: remembered_query,
            category: remembered_category,
            foss_only: session
                .as_ref()
                .is_some_and(|s| s.catalog_flag(CatalogFlag::StartupFossOnly)),
        };
        let applications = SearchCatalog::new(applications);
        let list_focus = cx.focus_handle().tab_stop(true);
        let owner = cx.entity().downgrade();
        let owner_window = window.window_handle();
        // Intercept before input-specific bindings can consume shortcuts or move focus behind a modal.
        let shortcut_subscription = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() == owner_window {
                let _ = owner.update(cx, |this, cx| this.quick_keys(&event.keystroke, window, cx));
            }
        });
        if session.as_ref().is_none_or(|s| s.focus_search_on_startup()) {
            window.focus(&search.focus_handle(cx), cx);
        } else {
            window.focus(&list_focus, cx);
        }
        let favorites = session
            .as_ref()
            .map(|session| session.favorites.clone())
            .unwrap_or_default();
        let provider = session
            .as_ref()
            .and_then(|session| session.provider)
            .unwrap_or(kapsel::packages::Provider::Winget);
        let saved_window = preferences::capture_window(window);
        let bounds_subscription = cx.observe_window_bounds(window, |this, window, _| {
            if let Some(state) = preferences::capture_window(window) {
                this.preferences.window = Some(state);
            }
        });
        Self::start_inventory_clock(cx);
        let check_inventory_on_startup =
            matches!(startup, StartupPage::Installed | StartupPage::Updates)
                || session
                    .as_ref()
                    .is_none_or(|s| s.catalog_flag(CatalogFlag::CheckProviderOnStartup));
        let reduce_motion = session
            .as_ref()
            .is_some_and(|s| s.catalog_flag(CatalogFlag::ReducedMotion));
        let appearance = session
            .as_ref()
            .map(|prefs| {
                let (scheme, mode) = prefs.appearance();
                Appearance::load(scheme, mode)
            })
            .unwrap_or_default();
        appearance.apply(window, cx);
        if reduce_motion {
            cx.set_reduce_motion(true);
        }
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.appearance.mode == Mode::System {
                this.appearance.apply(window, cx);
                cx.notify();
            }
        })
        .detach();
        let settings_search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search settings…")
                .clean_on_escape()
        });
        let settings_search_subscription =
            cx.subscribe(&settings_search, |this, input, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.settings_query = input.read(cx).value().trim().to_lowercase();
                    if this.settings.is_some()
                        && !this.settings_query.is_empty()
                        && let Some(page) = Page::search(&this.settings_query)
                        && this.settings != Some(page)
                    {
                        this.settings = Some(page);
                        this.updates.confirm = false;
                        this.settings_scroll.set_offset(gpui::point(px(0.), px(0.)));
                        if page == Page::About {
                            this.refresh_about(cx);
                        } else if page == Page::Activity {
                            this.refresh_log_summary(cx);
                        }
                    }
                    cx.notify();
                }
            });
        let mut view = Self {
            appearance,
            settings: None,
            settings_scroll: ScrollHandle::new(),
            settings_search,
            settings_query: String::new(),
            _settings_search_subscription: settings_search_subscription,
            about: Default::default(),
            notices: None,
            updates: self_update::Updates::new(runners.self_update),
            inventory: inventory::Inventory::default(),
            inventory_scanner: runners.inventory,
            applications,
            categories: categories.into_iter().collect(),
            filter,
            visible: Vec::new(),
            selected_key: None,
            search,
            list_focus,
            scroll: UniformListScrollHandle::new(),
            details_scroll: ScrollHandle::new(),
            show_details: session.as_ref().is_none_or(|s| s.show_details_on_startup()),
            feedback: None,
            _search_subscription: subscription,
            quick_results: Vec::new(),
            quick_input,
            quick_row: 0,
            quick_open: false,
            previous_focus: None,
            _quick_subscription: quick_subscription,
            _shortcut_subscription: shortcut_subscription,
            favorites,
            favorites_only: startup == StartupPage::Favorites,
            favorites_error: preferences_error.clone(),
            preferences: preferences::Persistence {
                session,
                error: preferences_error,
                window: saved_window,
                ..Default::default()
            },
            _bounds_subscription: bounds_subscription,
            provider,
            pending_operation: None,
            batch: Default::default(),
            operation_focus: cx.focus_handle(),
            operation_running: false,
            activity_open: false,
            activity: activity::ActivityState::default(),
            cleanup: log_cleanup::CleanupState::default(),
            log_directory,
            package_runner: runners.packages,
        };
        view.inventory.view = match startup {
            StartupPage::All | StartupPage::Favorites => inventory::View::All,
            StartupPage::Installed => inventory::View::Installed,
            StartupPage::Updates => inventory::View::Updates,
        };
        view.refilter(cx);
        view.activity.wrap = view
            .preferences
            .session
            .as_ref()
            .is_some_and(|s| s.word_wrap());
        view.activity.auto_scroll = view
            .preferences
            .session
            .as_ref()
            .is_none_or(|s| s.catalog_flag(CatalogFlag::ActivityAutoScroll));
        view.activity.timestamps = view
            .preferences
            .session
            .as_ref()
            .is_some_and(|s| s.catalog_flag(CatalogFlag::ActivityTimestamps));
        let auto_check =
            view.updates.startup_enabled() && view.updates.frequency_due(self_update::unix_now());
        if auto_check {
            view.start_app_check(cx);
        }
        if check_inventory_on_startup {
            view.refresh_inventory(cx);
        }
        view
    }

    fn selected_row(&self) -> Option<usize> {
        let key = self.selected_key.as_deref()?;
        self.visible
            .iter()
            .position(|&i| self.applications[i].key == key)
    }

    fn selected_index(&self) -> Option<usize> {
        self.selected_row().map(|row| self.visible[row])
    }

    fn catalog_flag(&self, flag: CatalogFlag) -> bool {
        self.preferences
            .session
            .as_ref()
            .map_or(flag.default_enabled(), |s| s.catalog_flag(flag))
    }

    fn catalog_matches(&self, filter: &CatalogFilter) -> Vec<usize> {
        let mut matches = self
            .applications
            .search(filter, self.catalog_flag(CatalogFlag::SearchDescriptions));
        if self.catalog_flag(CatalogFlag::HideUnsupported) {
            matches.retain(|&i| self.provider_id(&self.applications[i]).is_some());
        }
        if self.sort_order() == kapsel::preferences::SortOrder::Descending {
            matches.reverse();
        }
        if self.catalog_flag(CatalogFlag::FavoritesFirst) && !self.favorites.is_empty() {
            matches.sort_by_cached_key(|&i| {
                !self
                    .favorites
                    .contains(&self.applications[i].key.to_lowercase())
            });
        }
        matches
    }

    fn sort_order(&self) -> kapsel::preferences::SortOrder {
        self.preferences
            .session
            .as_ref()
            .map_or_default(|s| s.sort_order())
    }

    fn sidebar_width(&self) -> kapsel::preferences::SidebarWidth {
        self.preferences
            .session
            .as_ref()
            .map_or_default(|s| s.sidebar_width())
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let mut visible = self.catalog_matches(&self.filter);
        if self.inventory.view != inventory::View::All {
            visible.retain(|&index| self.inventory_matches(&self.applications[index]));
        }
        if self.favorites_only {
            visible.retain(|&index| {
                self.favorites
                    .contains(&self.applications[index].key.to_lowercase())
            });
        }
        // Favorites can change display order. Keep selection tied to visible catalog IDs.
        self.batch.checked.retain(|i| visible.contains(i));
        self.visible = visible;
        self.feedback = None;
        let row = self.selected_row();
        if row.is_none() {
            self.selected_key = self
                .visible
                .first()
                .map(|&i| self.applications[i].key.clone());
            self.details_scroll.set_offset(gpui::point(px(0.), px(0.)));
        }
        if self.selected_key.is_some() {
            self.scroll
                .scroll_to_item(row.unwrap_or(0), ScrollStrategy::Top);
        }
        cx.notify();
    }

    fn focus_search(&mut self, _: &FocusSearch, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some()
            || self.pending_operation.is_some()
            || self.cleanup.plan.is_some()
        {
            return;
        }
        // Find focuses the active search surface; it must never focus behind the overlay.
        let input = if self.quick_open {
            &self.quick_input
        } else {
            &self.search
        };
        window.focus(&input.focus_handle(cx), cx);
    }

    fn focus_catalog(&mut self, _: &FocusCatalog, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some()
            || self.quick_open
            || self.pending_operation.is_some()
            || self.cleanup.plan.is_some()
        {
            return;
        }
        window.focus(&self.list_focus, cx);
    }

    fn clear_search(&mut self, _: &ClearSearch, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            self.close_settings(window, cx);
            return;
        }
        if self.pending_operation.is_some() {
            self.cancel_review(window, cx);
            return;
        }
        if self.quick_open {
            self.close_quick_search(window, cx);
            return;
        }
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
    }

    fn toggle_details(&mut self, _: &ToggleDetails, _: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some()
            || self.quick_open
            || self.pending_operation.is_some()
            || self.cleanup.plan.is_some()
        {
            return;
        }
        self.show_details = !self.show_details;
        cx.notify();
    }

    fn select_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(&index) = self.visible.get(row) else {
            return;
        };
        self.inspect_application(index, cx);
        self.scroll.scroll_to_item(row, ScrollStrategy::Center);
    }

    fn inspect_application(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.visible.contains(&index) {
            return;
        }
        self.selected_key = Some(self.applications[index].key.clone());
        self.details_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.feedback = None;
        cx.notify();
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.visible.is_empty() {
            return;
        }
        let row = self
            .selected_row()
            .map(|row| row.saturating_add_signed(delta).min(self.visible.len() - 1))
            .unwrap_or(0);
        self.select_row(row, cx);
    }

    fn reset_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter = CatalogFilter::default();
        self.favorites_only = false;
        self.inventory.view = inventory::View::All;
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.refilter(cx);
    }

    fn title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .h(px(42.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .bg(rgb(SIDEBAR))
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(div().pl_3().child(self.main_menu(cx)))
            .child(
                div()
                    .window_control_area(WindowControlArea::Drag)
                    .h_full()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .child(crate::brand::mark(24., window.scale_factor()))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Kapsel"),
                    )
                    .child(div().text_color(rgb(MUTED)).child("/"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child("Applications"),
                    ),
            )
            .when(self.updates.available(), |bar| {
                bar.child(
                    icon_control(
                        "update-available",
                        UiIcon::Update,
                        "Kapsel update available",
                    )
                    .selected(true)
                    .text_color(rgb(ACCENT))
                    .mr_2()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_settings(Page::Updates, window, cx)
                    })),
                )
            })
            .child(
                icon_control("quick-search", UiIcon::Search, "Quick search · Ctrl+K")
                    .mr_2()
                    .on_click(
                        cx.listener(|this, _, window, cx| this.toggle_quick_search(window, cx)),
                    ),
            )
            .child(
                icon_control(
                    "toggle-details",
                    UiIcon::Details,
                    "Show or hide details · Ctrl+I",
                )
                .selected(self.show_details)
                .mr_3()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_details = !this.show_details;
                    cx.notify();
                })),
            )
            .child(caption_control(
                "minimize",
                "\u{e921}",
                WindowControlArea::Min,
            ))
            .child(caption_control(
                "maximize",
                if window.is_maximized() {
                    "\u{e923}"
                } else {
                    "\u{e922}"
                },
                WindowControlArea::Max,
            ))
            .child(caption_control(
                "close",
                "\u{e8bb}",
                WindowControlArea::Close,
            ))
    }

    fn navigation_item(
        &self,
        index: usize,
        category: Option<&str>,
        count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let selected = self.filter.category.as_deref() == category
            && (category.is_some()
                || (!self.favorites_only && self.inventory.view == inventory::View::All));
        let category = category.map(str::to_owned);
        let label = category
            .clone()
            .unwrap_or_else(|| "All applications".into());
        Button::new(("navigation", index))
            .accessibility_label(format!("{label}, {count} applications"))
            .ghost()
            .selected(selected)
            .w_full()
            .h(px(if category.is_some() { 28. } else { 30. }))
            .when(index > 1, |button| button.mt(px(3.)))
            .px_3()
            .rounded(px(4.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .text_size(px(12.))
                    .text_left()
                    .child(
                        div()
                            .text_color(rgb(if selected { ACCENT } else { TEXT }))
                            .flex()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .when(category.is_none(), |view| {
                                view.child(Icon::new(UiIcon::Catalog).size(px(16.)))
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("category-label-{label}")))
                                    .truncate()
                                    .tooltip(label_tooltip(label.clone()))
                                    .child(label),
                            ),
                    )
                    .when(self.catalog_flag(CatalogFlag::CategoryCounts), |row| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .text_right()
                                .w(px(22.))
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .font_family(cx.theme().mono_font_family.clone())
                                .child(count.to_string()),
                        )
                    }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.filter.category.clone_from(&category);
                if category.is_none() {
                    this.favorites_only = false;
                    this.inventory.view = inventory::View::All;
                }
                this.refilter(cx);
            }))
    }

    fn sidebar(
        &self,
        scale: f32,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let column = if self.catalog_flag(CatalogFlag::HideUnsupported) {
            match self.provider {
                kapsel::packages::Provider::Winget => 1,
                kapsel::packages::Provider::Chocolatey => 2,
            }
        } else {
            0
        };
        let total = self
            .categories
            .iter()
            .map(|(_, counts)| counts[column])
            .sum();
        let (installed_badge, installed_tip, updates_badge, updates_tip) =
            self.sidebar_inventory_badges();
        div()
            .w(px(self.sidebar_width().pixels()))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(SIDEBAR))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .px_4()
                    .when(compact, |header| header.hidden())
                    .pt_5()
                    .pb_4()
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Library"),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child("Software for your workspace"),
                    ),
            )
            .child(
                div()
                    .id("navigation")
                    .flex_1()
                    .min_h_0()
                    .px_2()
                    .overflow_y_scroll()
                    .child(self.navigation_item(0, None, total, cx))
                    .child(
                        navigation_control(
                            "sidebar-installed",
                            "Installed",
                            UiIcon::Installed,
                            self.inventory.view == inventory::View::Installed,
                            Some(installed_badge),
                        )
                        .mt_1()
                        .tooltip(installed_tip)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.inventory.view = inventory::View::Installed;
                            this.favorites_only = false;
                            this.filter.category = None;
                            this.refilter(cx);
                            this.ensure_inventory(cx);
                        })),
                    )
                    .child(
                        navigation_control(
                            "sidebar-updates",
                            "Updates",
                            UiIcon::Refresh,
                            self.inventory.view == inventory::View::Updates,
                            Some(updates_badge),
                        )
                        .mt_1()
                        .tooltip(updates_tip)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.inventory.view = inventory::View::Updates;
                            this.favorites_only = false;
                            this.filter.category = None;
                            this.refilter(cx);
                            this.ensure_inventory(cx);
                        })),
                    )
                    .child(
                        navigation_control(
                            "favorites",
                            "Favorites",
                            UiIcon::Favorite,
                            self.favorites_only,
                            None,
                        )
                        .mt_1()
                        .disabled(self.favorites_error.is_some())
                        .tooltip("Show favorite applications")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.favorites_only = !this.favorites_only;
                            this.filter.category = None;
                            this.inventory.view = inventory::View::All;
                            this.refilter(cx);
                        })),
                    )
                    .when_some(self.favorites_error.clone(), |view, error| {
                        view.child(
                            div()
                                .p_3()
                                .text_size(px(11.))
                                .text_color(rgb(ACCENT))
                                .child(format!(
                                    "Favorites unavailable. {error} File kept unchanged."
                                )),
                        )
                    })
                    .child(section_label("Categories").px_3().mt_5().mb_2())
                    .children(self.categories.iter().enumerate().map(
                        |(index, (category, count))| {
                            self.navigation_item(index + 1, Some(category), count[column], cx)
                        },
                    )),
            )
            .child(
                div()
                    .p_4()
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .flex()
                    .when(compact, |footer| footer.hidden())
                    .items_center()
                    .gap_3()
                    .child(crate::brand::mark(34., scale))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(TEXT))
                            .child(format!("Kapsel  v{}", env!("CARGO_PKG_VERSION"))),
                    ),
            )
    }

    fn toolbar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let has_filters = self.favorites_only
            || !self.filter.query.is_empty()
            || self.filter.category.is_some()
            || self.filter.foss_only;
        div()
            .px_5()
            .py_3()
            .flex()
            .flex_col()
            .gap_2()
            .when(compact, |bar| bar.py_1().gap_1())
            .child(
                div()
                    .flex()
                    .when(compact, |heading| heading.hidden())
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(if self.inventory.view == inventory::View::Updates {
                                        "Available updates".into()
                                    } else if self.inventory.view == inventory::View::Installed {
                                        "Installed applications".into()
                                    } else if self.favorites_only {
                                        self.filter.category.as_ref().map_or_else(
                                            || "Favorites".into(),
                                            |category| format!("Favorites / {category}"),
                                        )
                                    } else {
                                        self.filter
                                            .category
                                            .clone()
                                            .unwrap_or_else(|| "All applications".into())
                                    }),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(rgb(SURFACE))
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .child(self.visible.len().to_string()),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.search).cleanable(true).h(px(36.))),
                    )
                    .when(has_filters, |row| {
                        row.child(
                            icon_control("reset-filters", UiIcon::Reset, "Reset filters").on_click(
                                cx.listener(|this, _, window, cx| this.reset_filters(window, cx)),
                            ),
                        )
                    })
                    .child(
                        control("foss-only", "FOSS only", self.filter.foss_only)
                            .h(px(36.))
                            .tooltip("Show only free and open-source applications")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.filter.foss_only = !this.filter.foss_only;
                                this.refilter(cx);
                            })),
                    ),
            )
            .when(self.batch.active(), |view| view.child(self.queue_panel(cx)))
            .child(self.inventory_controls(cx))
            .when(!self.batch.checked.is_empty(), |view| {
                view.child(self.batch_actions(cx))
            })
            .when(self.batch.has_jobs() && !self.batch.active(), |view| {
                view.child(self.queue_panel(cx))
            })
            .when(
                self.selected_key.is_some()
                    && self.batch.checked.is_empty()
                    && !self.batch.active(),
                |view| view.child(self.package_controls(compact, cx)),
            )
    }

    fn application_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (title, hint) = match self.inventory.view {
            inventory::View::Updates | inventory::View::Installed if self.inventory.busy => (
                "Checking applications…",
                "Waiting for the selected provider.",
            ),
            inventory::View::Updates | inventory::View::Installed
                if self.inventory.unavailable(self.provider) =>
            {
                (
                    "Provider check failed",
                    "Retry the check to verify installed applications and updates.",
                )
            }
            inventory::View::Updates => (
                "No verified updates in this view",
                "Check again or clear filters. Some applications may be outside this provider’s inventory.",
            ),
            inventory::View::Installed => (
                "No detected applications in this view",
                "Check the provider or clear your filters.",
            ),
            _ if self.favorites_only
                && self.filter.query.trim().is_empty()
                && self.filter.category.is_none()
                && !self.filter.foss_only
                && self.favorites_error.is_none()
                && !self.catalog_flag(CatalogFlag::HideUnsupported) =>
            {
                (
                    "No favorites yet",
                    "Use the star in Details or right-click an application to add it here.",
                )
            }
            _ if self.catalog_flag(CatalogFlag::HideUnsupported) => (
                "No matching applications",
                "Try another provider or turn off Hide unsupported applications in Settings → Catalog.",
            ),
            _ => (
                "No matching applications",
                "Try another search or reset the filters.",
            ),
        };
        div()
            .id("catalog-region")
            .key_context("CatalogList")
            .track_focus(&self.list_focus)
            .border_1()
            .border_color(rgb(BACKGROUND))
            .focus(|style| style.border_color(rgb(ACCENT)))
            .on_action(cx.listener(|this, _: &NextApp, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &PreviousApp, _, cx| this.move_selection(-1, cx)))
            .on_action(cx.listener(|this, _: &FirstApp, _, cx| this.select_row(0, cx)))
            .on_action(cx.listener(|this, _: &LastApp, _, cx| {
                this.select_row(this.visible.len().saturating_sub(1), cx)
            }))
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(30.))
                    .flex_shrink_0()
                    .px_5()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(self.batch_checkbox(None, cx))
                            .child(section_label("Application")),
                    )
                    .when(self.catalog_flag(CatalogFlag::FossLabel), |header| {
                        header.child(section_label("License"))
                    }),
            )
            .when(self.visible.is_empty(), |view| {
                view.child(
                    div()
                        .id("empty-results")
                        .overflow_y_scroll()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .p_3()
                        .child(div().mt_auto().text_size(px(15.)).child(title))
                        .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(hint))
                        .when(
                            self.inventory.view != inventory::View::All && !self.inventory.busy,
                            |view| {
                                view.child(
                                    Button::new("empty-check-updates")
                                        .label(if self.inventory.unavailable(self.provider) {
                                            "Retry check"
                                        } else {
                                            "Check for updates"
                                        })
                                        .primary()
                                        .h(px(34.))
                                        .disabled(
                                            self.inventory.busy
                                                || self.operation_running
                                                || self.preferences.saving
                                                || self.pending_operation.is_some()
                                                || self.cleanup.busy
                                                || self.cleanup.plan.is_some(),
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.refresh_inventory(cx)
                                            }),
                                        ),
                                )
                            },
                        )
                        .child(
                            control("empty-reset", "Reset filters", false)
                                .mt_2()
                                .mb_auto()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.reset_filters(window, cx)
                                })),
                        ),
                )
            })
            .when(!self.visible.is_empty(), |view| {
                view.child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .child(
                            uniform_list(
                                "catalog",
                                self.visible.len(),
                                cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                                    let icons = this.catalog_flag(CatalogFlag::Icons);
                                    let height = match this
                                        .preferences
                                        .session
                                        .as_ref()
                                        .map(|s| s.density())
                                        .unwrap_or_default()
                                    {
                                        Density::Compact => 48.,
                                        Density::Default => 58.,
                                        Density::Comfortable => 70.,
                                    };
                                    range
                                        .map(|row| {
                                            this.application_row(
                                                this.visible[row],
                                                window.scale_factor(),
                                                height,
                                                icons,
                                                cx,
                                            )
                                        })
                                        .collect::<Vec<_>>()
                                }),
                            )
                            .track_scroll(&self.scroll)
                            .size_full(),
                        )
                        .vertical_scrollbar(&self.scroll),
                )
            })
    }

    fn application_row(
        &self,
        index: usize,
        scale: f32,
        height: f32,
        icons: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let context_owner = cx.entity().downgrade();
        let app = &self.applications[index];
        let key = app.key.clone();
        let selected = self.selected_key.as_deref() == Some(&key);
        let provider_id = self.provider_id(app).map(str::to_owned);
        let secondary = if self.inventory.view == inventory::View::All {
            app.description.clone()
        } else {
            self.inventory_label(app)
        };
        let indicator = self.catalog_flag(CatalogFlag::InstalledIndicator).then(|| {
            if self.update_candidate(app).is_some() {
                ("Update", crate::theme::ACCENT)
            } else if self.installed_package(app).is_some() {
                ("Installed", SUCCESS)
            } else {
                ("", MUTED)
            }
        });
        let indicator = indicator.filter(|(label, _)| !label.is_empty());
        let show_ids = self.catalog_flag(CatalogFlag::PackageIds);
        let show_foss = self.catalog_flag(CatalogFlag::FossLabel);
        div()
            .id(SharedString::from(key.clone()))
            .w_full()
            .h(px(height))
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .border_l_2()
            .border_color(rgb(if selected { ACCENT } else { BACKGROUND }))
            .bg(rgb(if selected { SELECTION } else { BACKGROUND }))
            .hover(|style| style.bg(rgb(HOVER)))
            .cursor_pointer()
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    this.inspect_application(index, cx);
                    if event.click_count() >= 2 {
                        this.show_details = true;
                        cx.notify();
                    }
                    window.focus(&this.list_focus, cx);
                }),
            )
            .child(self.batch_checkbox(Some(index), cx))
            .when(icons, |row| {
                row.child(crate::brand::application_icon(
                    &app.key, &app.name, 32., scale,
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(
                                div()
                                    .id(SharedString::from(format!("row-name-{key}")))
                                    .truncate()
                                    .text_size(px(13.))
                                    .font_weight(if selected {
                                        gpui::FontWeight::SEMIBOLD
                                    } else {
                                        gpui::FontWeight::MEDIUM
                                    })
                                    .text_color(if selected { rgb(ACCENT) } else { soft_text() })
                                    .tooltip(label_tooltip(app.name.clone()))
                                    .child(app.name.clone()),
                            )
                            .when_some(indicator, |row, (label, color)| {
                                row.child(
                                    div()
                                        .flex_shrink_0()
                                        .px_1p5()
                                        .rounded(px(3.))
                                        .bg(rgb(SURFACE))
                                        .text_size(px(10.))
                                        .text_color(rgb(color))
                                        .child(label),
                                )
                            })
                            .when(show_ids, |row| {
                                if let Some(id) = provider_id.clone() {
                                    row.child(
                                        div()
                                            .id(SharedString::from(format!("row-id-{key}")))
                                            .truncate()
                                            .text_size(px(10.))
                                            .text_color(rgb(MUTED))
                                            .font_family(cx.theme().mono_font_family.clone())
                                            .tooltip(label_tooltip(id.clone()))
                                            .child(id),
                                    )
                                } else {
                                    row
                                }
                            }),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("row-secondary-{key}")))
                            .w_full()
                            .line_clamp(1)
                            .text_ellipsis()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .tooltip(label_tooltip(secondary.clone()))
                            .child(secondary),
                    ),
            )
            .when(show_foss, |row| {
                row.child(
                    div()
                        .w(px(52.))
                        .flex_shrink_0()
                        .text_right()
                        .text_size(px(12.))
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(rgb(if app.foss { SUCCESS } else { MUTED }))
                        .child(if app.foss { "FOSS" } else { "—" }),
                )
            })
            .context_menu(move |mut menu, _, cx| {
                let state = context_owner.update(cx, |this, cx| {
                    this.inspect_application(index, cx);
                    let app = &this.applications[index];
                    (
                        app.name.clone(),
                        this.provider,
                        this.provider_id(app).map(str::to_owned),
                        valid_official_url(&app.link),
                        this.can_review_single(app),
                        this.can_install(app),
                        this.update_candidate(app).is_some(),
                        this.installed_package(app).is_some(),
                        this.favorites.contains(&app.key.to_lowercase()),
                        this.preferences.session.is_some() && !this.preferences.saving,
                    )
                });
                let Ok((
                    name,
                    provider,
                    package_id,
                    website,
                    enabled,
                    can_install,
                    can_update,
                    can_uninstall,
                    favorite,
                    can_favorite,
                )) = state
                else {
                    return menu;
                };
                menu = menu.label(format!("{name} · {}", provider.display_name()));
                let owner = context_owner.clone();
                menu = menu.item(
                    PopupMenuItem::new(if favorite {
                        "Remove favorite"
                    } else {
                        "Add favorite"
                    })
                    .disabled(!can_favorite)
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |this, cx| this.toggle_favorite(index, cx));
                    }),
                );
                if let Some(id) = package_id {
                    let owner = context_owner.clone();
                    let label = format!("{} ID", provider.display_name());
                    menu = menu.item(PopupMenuItem::new(format!("Copy {label}")).on_click(
                        move |_, _, cx| {
                            let _ =
                                owner.update(cx, |this, cx| this.copy_metadata(&label, &id, cx));
                        },
                    ));
                }
                if let Some(url) = website {
                    menu = menu.item(
                        PopupMenuItem::new("Open official website")
                            .on_click(move |_, _, cx| cx.open_url(&url)),
                    );
                }
                menu = menu.separator();
                for action in [
                    kapsel::packages::Action::Install,
                    kapsel::packages::Action::Upgrade,
                    kapsel::packages::Action::Uninstall,
                ] {
                    let owner = context_owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("{}…", action.label()))
                            .disabled(
                                !enabled
                                    || (action == kapsel::packages::Action::Install
                                        && !can_install)
                                    || (action == kapsel::packages::Action::Upgrade && !can_update)
                                    || (action == kapsel::packages::Action::Uninstall
                                        && !can_uninstall),
                            )
                            .on_click(move |_, window, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    if this.visible.contains(&index) && this.provider == provider {
                                        this.inspect_application(index, cx);
                                        this.request_operation(action, window, cx);
                                    }
                                });
                            }),
                    );
                }
                let owner = context_owner.clone();
                menu.separator()
                    .item(
                        PopupMenuItem::new("Show activity").on_click(move |_, _, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                this.activity_open = true;
                                this.refresh_log_summary(cx);
                                cx.notify();
                            });
                        }),
                    )
            })
    }

    fn copy_metadata(&mut self, label: &str, value: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value.to_owned()));
        self.feedback = Some(format!("Copied {label}"));
        cx.notify();
    }

    fn metadata(
        &self,
        id: &'static str,
        label: &'static str,
        value: Option<&str>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let value = value.map(str::to_owned);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_label(label))
                    .when_some(value.clone(), |view, value| {
                        view.child(
                            control(id, "Copy", false)
                                .h(px(24.))
                                .px_2()
                                .accessibility_label(format!("Copy {label}"))
                                .tooltip(format!("Copy {label} to clipboard"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_metadata(label, &value, cx);
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .p_3()
                    .rounded(px(4.))
                    .bg(rgb(SURFACE))
                    .overflow_x_hidden()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(px(11.))
                    .text_color(rgb(if value.is_some() { TEXT } else { MUTED }))
                    .child(value.unwrap_or_else(|| "Not available".into())),
            )
    }

    fn details(
        &self,
        scale: f32,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut content = div()
            .id("details-content")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.details_scroll)
            .p_5()
            .flex()
            .flex_col()
            .gap_5();
        if let Some(index) = self.selected_index() {
            let app = &self.applications[index];
            let favorite = self.favorites.contains(&app.key.to_lowercase());
            let star = icon_control(
                "toggle-favorite",
                UiIcon::Favorite,
                if favorite {
                    "Remove favorite"
                } else {
                    "Add favorite"
                },
            )
            .selected(favorite)
            .text_color(rgb(MUTED))
            .when(favorite, |button| button.text_color(rgb(ACCENT)))
            .disabled(self.preferences.session.is_none() || self.preferences.saving)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_favorite(index, cx);
            }));
            content = content
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .when(self.catalog_flag(CatalogFlag::Icons), |row| {
                                    row.child(crate::brand::application_icon(
                                        &app.key, &app.name, 48., scale,
                                    ))
                                })
                                .when(!self.catalog_flag(CatalogFlag::Icons), |row| {
                                    row.justify_end()
                                })
                                .child(star),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("details-name-{}", app.key)))
                                .text_size(px(20.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .tooltip(label_tooltip(app.name.clone()))
                                .child(app.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(MUTED))
                                .child(app.category.clone()),
                        )
                        .when(self.catalog_flag(CatalogFlag::FossLabel), |view| {
                            view.child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(if app.foss { SUCCESS } else { MUTED }))
                                    .child(if app.foss {
                                        "Free and open source"
                                    } else {
                                        "Not marked as FOSS"
                                    }),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(section_label("About"))
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(21.))
                                .child(app.description.clone()),
                        ),
                )
                .child(self.metadata("copy-winget", "WinGet", app.winget_id.as_deref(), cx))
                .child(self.metadata("copy-choco", "Chocolatey", app.choco_id.as_deref(), cx))
                .child(self.metadata("copy-key", "Catalog key", Some(&app.key), cx))
                .child(self.metadata(
                    "copy-website",
                    "Official website",
                    (!app.link.is_empty()).then_some(app.link.as_str()),
                    cx,
                ))
                .when_some(valid_official_url(&app.link), |view, url| {
                    view.child(
                        control("open-website", "Open official website", false)
                            .icon(UiIcon::External)
                            .on_click(move |_, _, cx| cx.open_url(&url)),
                    )
                });
        } else {
            content = content.child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(MUTED))
                    .child("Select an application to see its details."),
            );
        }
        div()
            .w(px(if narrow { 244. } else { 312. }))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(SIDEBAR))
            .border_l_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .h(px(48.))
                    .flex_shrink_0()
                    .px_5()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .child(section_label("Details")),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(content)
                    .vertical_scrollbar(&self.details_scroll),
            )
    }

    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (status, tone, _) = self.activity.status(self.operation_running);
        div()
            .h(px(28.))
            .flex_shrink_0()
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .bg(rgb(SIDEBAR))
            .border_t_1()
            .border_color(rgb(BORDER))
            .text_size(px(11.))
            .text_color(rgb(MUTED))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .when(!self.activity_open, |bar| {
                        bar.child(div().text_color(rgb(tone.color())).truncate().child(
                            self.activity.operation.as_ref().map_or_else(
                                || "Ready".to_string(),
                                |op| {
                                    format!(
                                        "{status} · {} {} · {}",
                                        op.action.label(),
                                        op.name,
                                        self.activity.clock()
                                    )
                                },
                            ),
                        ))
                    })
                    .children(self.feedback.clone()),
            )
            .when(self.preferences.favorites_changed, |bar| {
                bar.child("Favorites changed · Saved on normal close")
            })
            .child(
                control("activity", "Activity", self.activity_open)
                    .ghost()
                    .h(px(26.))
                    .icon(UiIcon::Activity)
                    .tooltip("Show or hide the latest operation and logs")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.activity_open = !this.activity_open;
                        if this.activity_open {
                            this.refresh_log_summary(cx);
                        }
                        cx.notify();
                    })),
            )
    }
}

impl Render for CatalogView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let banner = self.preferences.error.is_some() || self.preferences.saving;
        // Reserve the title and status bars, then keep at least one catalog row in view.
        let available =
            f32::from(window.viewport_size().height) - 70. - if banner { 80. } else { 0. };
        let (activity_height, expandable) = self.activity_layout(available);
        let catalog_height = available - activity_height;
        let compact = catalog_height < 330.;
        div()
            .relative()
            .key_context("Kapsel")
            .on_action(
                cx.listener(|this, _: &QuickSearch, window, cx| {
                    this.toggle_quick_search(window, cx)
                }),
            )
            .on_action(cx.listener(Self::focus_search))
            .on_action(cx.listener(Self::focus_catalog))
            .on_action(cx.listener(Self::clear_search))
            .on_action(cx.listener(Self::toggle_details))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(TEXT))
            .child(self.title_bar(window, cx))
            .when(banner, |view| view.child(self.preferences_banner(cx)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(window.scale_factor(), compact, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(
                                div()
                                    .id("catalog-toolbar")
                                    .overflow_y_scroll()
                                    .max_h(px((catalog_height - 90.).max(64.)))
                                    .flex_shrink_0()
                                    .child(self.toolbar(compact, cx)),
                            )
                            .child(self.application_list(cx)),
                    )
                    .when(self.show_details, |view| {
                        view.child(self.details(
                            window.scale_factor(),
                            window.viewport_size().width < px(1100.),
                            cx,
                        ))
                    }),
            )
            .when(self.activity_open, |view| {
                view.child(self.activity_panel(activity_height, expandable, cx))
            })
            .child(self.status_bar(cx))
            .when(self.quick_open, |view| {
                view.child(self.quick_search_overlay(window, cx))
            })
            .when_some(self.pending_operation.as_ref(), |view, pending| {
                view.child(self.confirmation(pending, cx))
            })
            .when(self.cleanup.plan.is_some(), |view| {
                view.child(self.cleanup_confirmation(cx))
            })
            .when_some(self.settings, |view, page| {
                view.child(self.settings_overlay(page, window, cx))
            })
    }
}

fn label_tooltip(text: String) -> impl Fn(&mut Window, &mut gpui::App) -> gpui::AnyView + 'static {
    move |window, cx| gpui_component::tooltip::Tooltip::new(text.clone()).build(window, cx)
}

fn valid_official_url(link: &str) -> Option<String> {
    let link = link.trim();
    if link.is_empty()
        || link.len() > 2048
        || link.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let url = url::Url::parse(link).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.host().is_some()).then(|| link.to_owned())
}

fn icon_control(id: &'static str, icon: UiIcon, tooltip: &'static str) -> Button {
    Button::new(id)
        .accessibility_label(tooltip)
        .ghost()
        .compact()
        .icon(icon)
        .size(px(28.))
        .tooltip(tooltip)
}

fn navigation_control(
    id: &'static str,
    label: &'static str,
    icon: UiIcon,
    selected: bool,
    badge: Option<String>,
) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .secondary()
        .compact()
        .selected(selected)
        .w_full()
        .h(px(30.))
        .px_3()
        .rounded(px(4.))
        .text_color(if selected { rgb(ACCENT) } else { soft_text() })
        .icon(icon)
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .text_size(px(12.))
                .text_left()
                .when(selected, |label| {
                    label.font_weight(gpui::FontWeight::SEMIBOLD)
                })
                .child(div().truncate().child(label))
                .when_some(badge, |row, badge| {
                    row.child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(10.))
                            .text_color(rgb(MUTED))
                            .child(badge),
                    )
                }),
        )
}

fn control(id: &'static str, label: &'static str, selected: bool) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .secondary()
        .compact()
        .selected(selected)
        .h(px(30.))
        .px_3()
        .rounded(px(4.))
        .text_color(rgb(if selected { ACCENT } else { TEXT }))
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(if selected { ACCENT } else { TEXT }))
                .child(label),
        )
}

fn section_label(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(MUTED))
        .child(text.into())
}

fn caption_control(
    id: &'static str,
    glyph: &'static str,
    area: WindowControlArea,
) -> impl IntoElement {
    div()
        .id(id)
        .window_control_area(area)
        .w(px(44.))
        .h_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .font_family("Segoe MDL2 Assets")
        .text_size(px(10.))
        .text_color(rgb(MUTED))
        .hover(move |style| {
            if area == WindowControlArea::Close {
                style
                    .bg(gpui::rgb(0x9b3636))
                    .text_color(gpui::rgb(0xffffff))
            } else {
                style.bg(rgb(HOVER)).text_color(rgb(TEXT))
            }
        })
        .child(glyph)
}
