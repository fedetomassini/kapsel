use super::*;
use gpui_component::switch::Switch;
use kapsel::{
    packages::Provider,
    self_update::{NOTICES_FILE, REPOSITORY},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    General,
    Appearance,
    Catalog,
    Updates,
    Activity,
    Shortcuts,
    About,
}

impl Page {
    const ALL: [(Self, &str, UiIcon); 7] = [
        (Self::General, "General", UiIcon::Settings),
        (Self::Appearance, "Appearance", UiIcon::Palette),
        (Self::Catalog, "Catalog", UiIcon::Catalog),
        (Self::Updates, "Updates", UiIcon::Refresh),
        (Self::Activity, "Activity", UiIcon::Activity),
        (Self::Shortcuts, "Keyboard shortcuts", UiIcon::Keyboard),
        (Self::About, "About Kapsel", UiIcon::Info),
    ];

    pub(super) fn adjacent(self, forward: bool) -> Self {
        let index = Self::ALL.iter().position(|entry| entry.0 == self).unwrap();
        let count = Self::ALL.len();
        Self::ALL[(index + if forward { 1 } else { count - 1 }) % count].0
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Self::General => &[
                "provider",
                "startup page",
                "focus search on startup",
                "show details on startup",
                "remember last category",
                "remember last search",
                "check provider inventory on startup",
                "remember window",
                "favorites",
            ],
            Self::Appearance => &[
                "theme",
                "color mode",
                "sidebar width",
                "show category counts",
                "show foss label",
                "reduced motion",
                "contrast",
            ],
            Self::Catalog => &[
                "row density",
                "sort order",
                "show application icons",
                "favorites first",
                "hide unsupported applications",
                "installed indicators",
                "inline package ids",
                "search descriptions",
                "foss-only startup filter",
                "foss filter",
            ],
            Self::Updates => &[
                "automatic kapsel update checks",
                "check frequency",
                "last check",
                "release notes",
                "changelog",
                "github",
            ],
            Self::Activity => &[
                "word wrap",
                "auto-scroll output",
                "observed timestamps",
                "reopen activity on failure",
                "log retention",
                "log cleanup",
                "logs folder",
                "search cache",
            ],
            Self::Shortcuts => &["keyboard", "shortcuts", "keys", "f5", "ctrl"],
            Self::About => &[
                "copy version",
                "website",
                "release history",
                "system information",
                "data folder",
                "storage",
                "portable",
                "notices",
                "license",
            ],
        }
    }

    fn matches_query(self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let label = Self::ALL
            .iter()
            .find(|entry| entry.0 == self)
            .map_or("", |entry| entry.1);
        label.to_lowercase().contains(&query)
            || self
                .keywords()
                .iter()
                .any(|keyword| keyword.contains(&query))
    }

    pub(super) fn search(query: &str) -> Option<Self> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return None;
        }
        Self::ALL
            .iter()
            .map(|entry| entry.0)
            .find(|page| page.matches_query(&query))
    }
}

#[derive(Default)]
pub(super) struct AboutInfo {
    pub(super) loading: bool,
    generation: u64,
    pub(super) system: Option<Result<String, String>>,
    pub(super) storage: Option<Result<StorageUsage, String>>,
}

pub(super) struct StorageUsage {
    data_directory: std::path::PathBuf,
    portable: bool,
    preferences_bytes: u64,
    update_settings_bytes: u64,
    log_files: usize,
    log_bytes: u64,
    unreadable_logs: usize,
    favorites: usize,
}

fn regular_file_size(path: Option<&std::path::Path>) -> u64 {
    path.and_then(|path| std::fs::symlink_metadata(path).ok())
        .filter(|metadata| metadata.is_file())
        .map_or(0, |metadata| metadata.len())
}

fn gather_storage(
    preferences_path: Option<&std::path::Path>,
    update_settings_path: Option<&std::path::Path>,
    log_directory: Option<&std::path::Path>,
    favorites: usize,
) -> Result<StorageUsage, String> {
    let preferences_path = preferences_path.ok_or("Cannot resolve the preferences path.")?;
    let data_directory = preferences_path
        .parent()
        .ok_or("Cannot resolve the data directory.")?
        .to_path_buf();
    let portable = kapsel::data::portable_directory()
        .map(|directory| directory.is_some())
        .map_err(|error| error.to_string())?;
    let logs = match log_directory {
        Some(directory) => kapsel::logs::summarize(directory)?,
        None => return Err("Cannot resolve the logs directory.".into()),
    };
    Ok(StorageUsage {
        data_directory,
        portable,
        preferences_bytes: regular_file_size(Some(preferences_path)),
        update_settings_bytes: regular_file_size(update_settings_path),
        log_files: logs.files,
        log_bytes: logs.bytes,
        unreadable_logs: logs.inaccessible,
        favorites,
    })
}

#[cfg(windows)]
fn windows_version() -> String {
    #[repr(C)]
    struct OsVersionInfoW {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform_id: u32,
        csd_version: [u16; 128],
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfoW) -> i32;
    }
    let mut info: OsVersionInfoW = unsafe { std::mem::zeroed() };
    info.size = std::mem::size_of::<OsVersionInfoW>() as u32;
    if unsafe { RtlGetVersion(&mut info) } == 0 {
        format!(
            "Windows {}.{} (build {})",
            info.major, info.minor, info.build
        )
    } else {
        "Windows (version unavailable)".into()
    }
}

#[cfg(not(windows))]
fn windows_version() -> String {
    "Windows (not detected on this host)".into()
}

fn sanitized_system_info() -> String {
    let mut lines = vec![
        format!("Kapsel {}", env!("CARGO_PKG_VERSION")),
        windows_version(),
        format!("Architecture: {}", std::env::consts::ARCH),
    ];
    for provider in [Provider::Winget, Provider::Chocolatey] {
        let version =
            kapsel::inventory::provider_version(provider).unwrap_or_else(|| "not available".into());
        lines.push(format!("{}: {version}", provider.display_name()));
    }
    lines.join("\n")
}

fn retention_option(days: u64) -> (&'static str, &'static str) {
    match days {
        7 => ("retention-7", "7 days"),
        14 => ("retention-14", "14 days"),
        30 => ("retention-30", "30 days"),
        60 => ("retention-60", "60 days"),
        _ => ("retention-90", "90 days"),
    }
}

fn url_link(label: &'static str, url: &'static str) -> Button {
    control(label, label, false)
        .icon(UiIcon::External)
        .on_click(move |_, _, cx| cx.open_url(url))
}

pub(super) fn link(label: &'static str, path: &'static str) -> Button {
    control(label, label, false)
        .icon(UiIcon::External)
        .on_click(move |_, _, cx| cx.open_url(&format!("https://github.com/{REPOSITORY}{path}")))
}

#[derive(Clone, Copy)]
enum MenuHint {
    Shortcut(&'static str),
    Version,
    None,
}

fn menu_item(label: &'static str, hint: MenuHint) -> PopupMenuItem {
    PopupMenuItem::element(move |_, _| {
        let row = div()
            .flex()
            .flex_1()
            .items_center()
            .h(px(26.))
            .pl_1()
            .pr_1()
            .gap_2()
            .text_size(px(11.))
            .child(label)
            .child(div().flex_1());
        match hint {
            MenuHint::Shortcut(keys) => row.child(
                section_label(keys)
                    .text_size(px(10.))
                    .line_height(px(16.))
                    .bg(rgb(SURFACE))
                    .rounded(px(3.))
                    .px_1p5(),
            ),
            MenuHint::Version => {
                row.child(section_label(concat!("v", env!("CARGO_PKG_VERSION"))).text_size(px(10.)))
            }
            MenuHint::None => row,
        }
    })
}

fn menu_link(label: &'static str, path: &'static str) -> PopupMenuItem {
    menu_item(label, MenuHint::None)
        .on_click(move |_, _, cx| cx.open_url(&format!("https://github.com/{REPOSITORY}{path}")))
}

pub(super) fn row(
    title: impl Into<SharedString>,
    hint: impl Into<SharedString>,
    action: impl IntoElement,
) -> gpui::Div {
    let title = title.into();
    let hint = hint.into();
    div()
        .flex()
        .items_center()
        .gap_4()
        .py_5()
        .border_b_1()
        .border_color(rgb(BORDER))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(soft_text())
                        .child(title),
                )
                .child(section_label(hint)),
        )
        .child(action)
}

impl CatalogView {
    fn flag_switch(
        &self,
        id: &'static str,
        title: &'static str,
        flag: CatalogFlag,
        cx: &mut Context<Self>,
    ) -> Switch {
        let read_only = self.preferences.session.is_none() || self.preferences.saving;
        Switch::new(id)
            .accessibility_label(title)
            .checked(self.catalog_flag(flag))
            .disabled(read_only)
            .on_click(cx.listener(move |this, enabled, _, cx| {
                if this.preferences.saving {
                    return;
                }
                if let Some(session) = &mut this.preferences.session {
                    session.set_catalog_flag(flag, *enabled);
                }
                match flag {
                    CatalogFlag::ReducedMotion => {
                        cx.set_reduce_motion(*enabled);
                        cx.notify();
                    }
                    CatalogFlag::ActivityAutoScroll => {
                        this.activity.auto_scroll = *enabled;
                        cx.notify();
                    }
                    CatalogFlag::ActivityTimestamps => {
                        this.activity.timestamps = *enabled;
                        cx.notify();
                    }
                    CatalogFlag::ReopenActivityOnFailure
                    | CatalogFlag::CategoryCounts
                    | CatalogFlag::FossLabel
                    | CatalogFlag::InstalledIndicator
                    | CatalogFlag::PackageIds
                    | CatalogFlag::StartupFossOnly => cx.notify(),
                    _ => this.refilter(cx),
                }
            }))
    }

    pub(super) fn refresh_about(&mut self, cx: &mut Context<Self>) {
        if self.about.loading {
            return;
        }
        self.notices = std::env::current_exe()
            .ok()
            .map(|p| p.with_file_name(NOTICES_FILE))
            .filter(|p| p.is_file());
        self.about.generation += 1;
        let generation = self.about.generation;
        self.about.loading = true;
        self.about.system = None;
        self.about.storage = None;
        let preferences_path = kapsel::preferences::path().ok();
        let update_settings_path = kapsel::self_update::settings_path().ok();
        let log_directory = kapsel::logs::directory().ok();
        let favorites = self.favorites.len();
        let task = cx.background_executor().spawn(async move {
            let system = Ok(sanitized_system_info());
            let storage = gather_storage(
                preferences_path.as_deref(),
                update_settings_path.as_deref(),
                log_directory.as_deref(),
                favorites,
            );
            (system, storage)
        });
        cx.spawn(async move |this, cx| {
            let (system, storage) = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.about.generation != generation {
                    return;
                }
                this.about.loading = false;
                this.about.system = Some(system);
                this.about.storage = Some(storage);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn main_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let owner = cx.weak_entity();
        let update_ready = self.updates.available();
        let button = Button::new("main-menu")
            .accessibility_label("Main menu")
            .ghost()
            .compact()
            .icon(UiIcon::Menu)
            .size(px(24.))
            .when(update_ready, |button| {
                button.tooltip("Main menu · Kapsel update available")
            })
            .dropdown_menu(move |menu, _, cx| {
                let Some(view) = owner.upgrade() else {
                    return menu;
                };
                view.update(cx, |this, cx| {
                    let page = |label, hint, page| {
                        menu_item(label, hint).on_click(cx.listener(move |this, _, window, cx| {
                            this.open_settings(page, window, cx)
                        }))
                    };
                    menu.min_w(px(200.))
                        .item(page(
                            "Settings",
                            MenuHint::Shortcut("Ctrl+,"),
                            Page::General,
                        ))
                        .item(
                            menu_item(
                                if this.updates.available() {
                                    "Update available"
                                } else {
                                    "Check for updates"
                                },
                                MenuHint::None,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.open_settings(Page::Updates, window, cx);
                                    if this.settings == Some(Page::Updates)
                                        && !this.updates.available()
                                    {
                                        this.start_app_check(cx);
                                    }
                                },
                            )),
                        )
                        .item(page("Keyboard shortcuts", MenuHint::None, Page::Shortcuts))
                        .separator()
                        .item(menu_link("GitHub", ""))
                        .item(menu_link("Community", "/discussions"))
                        .item(menu_link("Report an issue", "/issues/new/choose"))
                        .separator()
                        .item(page("About Kapsel", MenuHint::Version, Page::About))
                        .item(menu_item("Exit", MenuHint::Shortcut("Alt+F4")).on_click(
                            cx.listener(|this, _, window, cx| {
                                if this.request_close(window, cx) {
                                    window.remove_window();
                                }
                            }),
                        ))
                })
            });
        div().relative().child(button).when(update_ready, |view| {
            view.child(
                div()
                    .absolute()
                    .top(px(3.))
                    .right(px(3.))
                    .size(px(7.))
                    .rounded_full()
                    .bg(rgb(ACCENT))
                    .border_1()
                    .border_color(rgb(BACKGROUND)),
            )
        })
    }

    pub(super) fn open_settings(
        &mut self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pending_operation.is_some()
            || self.cleanup.plan.is_some()
            || self.cleanup.busy
            || self.quick_open
            || self.preferences.saving
            || self.updates.installing
        {
            return;
        }
        if self.settings.is_none() {
            self.previous_focus = window
                .focused(cx)
                .filter(|f| f == &self.search.focus_handle(cx) || f == &self.list_focus);
        }
        self.settings = Some(page);
        self.settings_query.clear();
        self.settings_search
            .update(cx, |input, cx| input.set_value("", window, cx));
        if page == Page::About {
            self.refresh_about(cx);
        } else if page == Page::Activity {
            self.refresh_log_summary(cx);
        }
        self.updates.confirm = false;
        self.settings_scroll.set_offset(gpui::point(px(0.), px(0.)));
        window.focus(&self.operation_focus, cx);
        cx.notify();
    }

    pub(super) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.updates.installing {
            return;
        }
        self.settings = None;
        self.updates.confirm = false;
        window.focus(
            self.previous_focus
                .take()
                .as_ref()
                .unwrap_or(&self.list_focus),
            cx,
        );
        cx.notify();
    }

    pub(super) fn toggle_wrap(&mut self, cx: &mut Context<Self>) {
        if self.preferences.saving || self.updates.installing {
            return;
        }
        self.activity.wrap = !self.activity.wrap;
        if let Some(session) = &mut self.preferences.session {
            session.set_word_wrap(self.activity.wrap);
        }
        cx.notify();
    }

    pub(super) fn change_appearance(
        &mut self,
        choice: Appearance,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.saving
            || self.updates.installing
            || self.settings != Some(Page::Appearance)
        {
            return;
        }
        self.appearance = choice;
        choice.apply(window, cx);
        if let Some(session) = &mut self.preferences.session {
            session.set_appearance(SCHEMES[choice.scheme].name, choice.mode.label());
        }
        cx.notify();
    }

    fn appearance_settings(&self, window: &Window, cx: &mut Context<Self>) -> gpui::Div {
        let current = self.appearance;
        let dark = current.dark(window);
        let compact = window.viewport_size().height < px(580.);
        let height = if compact { 52. } else { 72. };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(compact, |body| body.gap_2())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(if current.mode == Mode::System {
                        if dark {
                            "Color mode · Windows is dark"
                        } else {
                            "Color mode · Windows is light"
                        }
                    } else {
                        "Color mode"
                    })
                    .child(div().flex().gap_2().children(Mode::ALL.map(|mode| {
                        control(mode.label(), mode.label(), current.mode == mode).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.change_appearance(Appearance { mode, ..current }, window, cx)
                            }),
                        )
                    }))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child("Theme"))
                            .child(section_label("← / → to switch")),
                    )
                    .child(
                        control("reset-appearance", "Restore default", false)
                            .tooltip("Restore Kapsel in Dark mode")
                            .disabled(current == Appearance::default())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.change_appearance(Appearance::default(), window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .when(compact, |grid| grid.gap_y_1())
                    .children(SCHEMES.iter().enumerate().map(|(scheme, item)| {
                        let selected = scheme == current.scheme;
                        let swatches = crate::theme::palettes(dark)[scheme].swatches();
                        Button::new(("appearance", scheme))
                            .accessibility_label(item.name)
                            .selected(selected)
                            .ghost()
                            .w(px(182.))
                            .h(px(height))
                            .p_0()
                            .child(
                                div()
                                    .w(px(180.))
                                    .h(px(height - 2.))
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(rgb(if selected { ACCENT } else { BORDER }))
                                    .when(selected, |card| card.bg(rgb(SELECTION)))
                                    .p_2()
                                    .when(compact, |card| card.py_1())
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .h(px(if compact { 16. } else { 24. }))
                                            .rounded(px(3.))
                                            .overflow_hidden()
                                            .children(swatches.map(|color| {
                                                div().flex_1().h_full().bg(gpui::rgb(color))
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .text_size(px(12.))
                                            .text_color(if selected {
                                                rgb(TEXT)
                                            } else {
                                                soft_text()
                                            })
                                            .when(selected, |line| {
                                                line.font_weight(gpui::FontWeight::SEMIBOLD)
                                            })
                                            .child(item.name)
                                            .when(selected, |line| {
                                                line.child(
                                                    section_label("Active").text_color(rgb(ACCENT)),
                                                )
                                            }),
                                    ),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.change_appearance(Appearance { scheme, ..current }, window, cx)
                            }))
                    })),
            )
            .child(row(
                "Sidebar width",
                "Adjust the left navigation width.",
                div()
                    .flex()
                    .gap_1()
                    .children(kapsel::preferences::SidebarWidth::OPTIONS.map(|width| {
                        let id = match width {
                            kapsel::preferences::SidebarWidth::Compact => "sidebar-compact",
                            kapsel::preferences::SidebarWidth::Default => "sidebar-default",
                            kapsel::preferences::SidebarWidth::Wide => "sidebar-wide",
                        };
                        let selected = self.sidebar_width() == width;
                        control(id, width.name(), selected)
                            .disabled(self.preferences.session.is_none() || self.preferences.saving)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.preferences.saving
                                    && let Some(session) = &mut this.preferences.session
                                {
                                    session.set_sidebar_width(width);
                                    cx.notify();
                                }
                            }))
                    })),
            ))
            .child(row(
                "Reduced motion",
                "Minimize theme and interface transitions. Also applied on launch.",
                self.flag_switch(
                    "reduced-motion",
                    "Reduced motion",
                    CatalogFlag::ReducedMotion,
                    cx,
                ),
            ))
            .child(row(
                "Category counts",
                "Show application counts beside sidebar categories.",
                self.flag_switch(
                    "category-counts",
                    "Category counts",
                    CatalogFlag::CategoryCounts,
                    cx,
                ),
            ))
            .child(row(
                "FOSS label",
                "Show the FOSS license column in the catalog and the license note in Details.",
                self.flag_switch("foss-label", "FOSS label", CatalogFlag::FossLabel, cx),
            ))
            .child(section_label(if self.preferences.session.is_some() {
                "Changes apply immediately and are saved on normal close."
            } else {
                "Preferences unavailable. Changes apply to this session only."
            }))
    }

    fn general_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        use kapsel::preferences::Preferences;
        let session = self.preferences.session.as_ref();
        let read_only = session.is_none() || self.preferences.saving;
        let startup = session.map(Preferences::startup_page).unwrap_or_default();
        let toggle = |id: &'static str,
                      title: &'static str,
                      hint,
                      checked,
                      set: fn(&mut Preferences, bool)| {
            row(
                title,
                hint,
                Switch::new(id)
                    .accessibility_label(title)
                    .checked(checked)
                    .disabled(read_only)
                    .on_click(cx.listener(move |this, enabled, _, cx| {
                        if !this.preferences.saving
                            && let Some(session) = &mut this.preferences.session
                        {
                            set(session, *enabled);
                            cx.notify();
                        }
                    })),
            )
        };
        div()
            .child(row(
                "Package provider",
                "Changes the catalog provider and refreshes its inventory when needed.",
                div().flex().gap_3().children(
                    [Provider::Winget, Provider::Chocolatey]
                        .into_iter()
                        .map(|p| {
                            control(p.name(), p.display_name(), self.provider == p)
                                .disabled(
                                    self.operation_running || self.inventory.busy || read_only,
                                )
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.choose_provider(p, cx)),
                                )
                        }),
                ),
            ))
            .child(row(
                "Startup page",
                "View to open on next launch.",
                div()
                    .flex()
                    .gap_1()
                    .children(StartupPage::OPTIONS.map(|page| {
                        control(page.name(), page.name(), startup == page)
                            .disabled(read_only)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.preferences.saving
                                    && let Some(session) = &mut this.preferences.session
                                {
                                    session.set_startup_page(page);
                                    cx.notify();
                                }
                            }))
                    })),
            ))
            .child(toggle(
                "startup-search",
                "Focus search on startup",
                "Turn off to start with keyboard focus in the application list.",
                session.is_none_or(Preferences::focus_search_on_startup),
                Preferences::set_focus_search_on_startup,
            ))
            .child(toggle(
                "startup-details",
                "Show details on startup",
                "Open the details panel on launch. Toggle it anytime with Ctrl+I.",
                session.is_none_or(Preferences::show_details_on_startup),
                Preferences::set_show_details_on_startup,
            ))
            .child(toggle(
                "remember-window",
                "Remember window position",
                "Restore size, position and maximized state on startup.",
                session.is_none_or(Preferences::remember_window),
                Preferences::set_remember_window,
            ))
            .child(row(
                "Remember last category",
                "Restore the last category on launch. Only applies when Startup page is All; the startup page takes precedence.",
                self.flag_switch(
                    "remember-last-category",
                    "Remember last category",
                    CatalogFlag::RememberLastCategory,
                    cx,
                ),
            ))
            .child(row(
                "Remember last search",
                "Restore the last search query on launch. Only applies when Startup page is All; the startup page takes precedence.",
                self.flag_switch(
                    "remember-last-search",
                    "Remember last search",
                    CatalogFlag::RememberLastSearch,
                    cx,
                ),
            ))
            .child(row(
                "Check provider inventory on startup",
                "Check WinGet or Chocolatey inventory on launch. Separate from Kapsel release checks. Installed and Updates startup pages always need a fresh check before package actions.",
                self.flag_switch(
                    "startup-provider-check",
                    "Check provider inventory on startup",
                    CatalogFlag::CheckProviderOnStartup,
                    cx,
                ),
            ))
            .child(row(
                "Favorites",
                "Open your saved applications in the catalog.",
                control("manage-favorites", "View favorites", false)
                    .icon(UiIcon::Favorite)
                    .disabled(read_only)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close_settings(window, cx);
                        this.reset_filters(window, cx);
                        this.favorites_only = true;
                        this.refilter(cx);
                    })),
            ))
            .child(
                section_label(if read_only {
                    "Preferences are unavailable for editing."
                } else {
                    "Preferences are saved when Kapsel closes normally."
                })
                .mt_4(),
            )
    }

    fn catalog_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        use kapsel::preferences::SortOrder;
        let session = self.preferences.session.as_ref();
        let read_only = session.is_none() || self.preferences.saving;
        let density = session.map(|s| s.density()).unwrap_or_default();
        let sort = session.map(|s| s.sort_order()).unwrap_or_default();
        let options = [
            (
                CatalogFlag::Icons,
                "Show application icons",
                "Show logos in the list, Details and quick search.",
            ),
            (
                CatalogFlag::FavoritesFirst,
                "Favorites first",
                "List favorites first, keeping each group in the selected sort order.",
            ),
            (
                CatalogFlag::HideUnsupported,
                "Hide unsupported applications",
                "Only show apps with an ID for the selected provider, including in quick search.",
            ),
            (
                CatalogFlag::InstalledIndicator,
                "Installed indicators",
                "Show Installed or Update labels on list rows when the provider inventory is fresh.",
            ),
            (
                CatalogFlag::PackageIds,
                "Inline package IDs",
                "Show the selected provider package ID beside each list row.",
            ),
            (
                CatalogFlag::SearchDescriptions,
                "Search descriptions",
                "Include description text in catalog and quick search. Both provider IDs remain searchable.",
            ),
            (
                CatalogFlag::StartupFossOnly,
                "FOSS-only startup filter",
                "Start with the FOSS-only filter enabled. The toolbar button still toggles it for the current view.",
            ),
        ];
        div()
            .child(row(
                "Row density",
                "Adjust spacing in the application list.",
                div()
                    .flex()
                    .gap_1()
                    .children(Density::OPTIONS.map(|choice| {
                        control(choice.name(), choice.name(), choice == density)
                            .disabled(read_only)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.preferences.saving
                                    && let Some(session) = &mut this.preferences.session
                                {
                                    session.set_density(choice);
                                    if let Some(row) = this.selected_row() {
                                        this.scroll.scroll_to_item(row, ScrollStrategy::Center);
                                    }
                                    cx.notify();
                                }
                            }))
                    })),
            ))
            .child(row(
                "Sort order",
                "Order applications alphabetically within the current list and favorites group.",
                div()
                    .flex()
                    .gap_1()
                    .children(SortOrder::OPTIONS.map(|choice| {
                        let id = match choice {
                            SortOrder::Ascending => "sort-ascending",
                            SortOrder::Descending => "sort-descending",
                        };
                        control(id, choice.name(), choice == sort)
                            .disabled(read_only)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.preferences.saving
                                    && let Some(session) = &mut this.preferences.session
                                {
                                    session.set_sort_order(choice);
                                }
                                this.refilter(cx);
                            }))
                    })),
            ))
            .children(options.map(|(flag, title, hint)| {
                row(title, hint, self.flag_switch(flag.key(), title, flag, cx))
            }))
            .child(
                section_label(if read_only {
                    "Preferences are unavailable for editing."
                } else {
                    "The startup filter applies on next launch. Other changes apply immediately. Settings are saved on normal close."
                })
                .mt_4(),
            )
    }

    fn activity_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        use kapsel::logs::retention::Scope;
        let bytes = self.applications.cache_bytes();
        let retention_days = self
            .preferences
            .session
            .as_ref()
            .map(|session| session.retention_days())
            .unwrap_or(30);
        let read_only = self.preferences.session.is_none() || self.preferences.saving;
        let mut panel = div()
            .child(row(
                "Word wrap",
                "Wrap long lines in Output and Diagnostics.",
                Switch::new("wrap-activity")
                    .checked(self.activity.wrap)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_wrap(cx))),
            ))
            .child(row(
                "Reopen Activity on failure",
                "Show Activity after a failure or restart request, including in a queue. Keyboard focus stays where it is.",
                self.flag_switch("reopen-activity", "Reopen Activity on failure", CatalogFlag::ReopenActivityOnFailure, cx),
            ))
            .child(row(
                "Auto-scroll output",
                "Follow new log text while running. Scrolling up or pausing still stops following.",
                self.flag_switch(
                    "activity-auto-scroll",
                    "Auto-scroll output",
                    CatalogFlag::ActivityAutoScroll,
                    cx,
                ),
            ))
            .child(row(
                "Observed timestamps",
                "Prefix preview lines with the UTC observation time. The original raw logs are unchanged.",
                self.flag_switch(
                    "activity-timestamps",
                    "Observed timestamps",
                    CatalogFlag::ActivityTimestamps,
                    cx,
                ),
            ))
            .child(row(
                "Activity panel",
                "Inspect the latest operation and its logs.",
                control("show-activity", "Open Activity", false).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.close_settings(window, cx);
                        this.activity_open = true;
                        this.refresh_log_summary(cx);
                        cx.notify();
                    },
                )),
            ))
            .child(row(
                "Logs folder",
                self.activity.summary_text(),
                control("open-logs-folder", "Open logs folder", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.open_logs_directory(cx);
                        this.refresh_log_summary(cx);
                    },
                )),
            ))
            .child(row(
                "Retention period",
                "Old Logs cleanup reviews files older than this period. Nothing is deleted automatically.",
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(kapsel::preferences::RETENTION_DAY_OPTIONS.map(|days| {
                        let (id, label) = retention_option(days);
                        control(id, label, days == retention_days)
                            .disabled(read_only)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.preferences.saving
                                    && let Some(session) = &mut this.preferences.session
                                {
                                    session.set_retention_days(days);
                                    this.cleanup.status = None;
                                    cx.notify();
                                }
                            }))
                    })),
            ))
        ;
        let review = |id, label, scope| {
            control(id, label, false)
                .disabled(
                    self.operation_running
                        || self.inventory.busy
                        || self.cleanup.busy
                        || self.preferences.saving,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.close_settings(window, cx);
                    this.activity_open = true;
                    this.review_logs(scope, cx);
                }))
        };
        panel = panel
            .child(row(
                "Log cleanup",
                format!("Review logs before deleting them. Old logs are over {retention_days} days old. Nothing is deleted until you confirm the preview."),
                div()
                    .flex()
                    .gap_2()
                    .child(review("review-logs", "Review old logs…", Scope::Old))
                    .child(review("review-all-logs", "Review all…", Scope::All)),
            ))
            .child(row(
                "Search cache",
                "Stored in memory. Rebuilt on your next search.",
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(if bytes == 0 {
                        "0 B".to_owned()
                    } else {
                        format!("{:.1} KiB", bytes as f64 / 1024.)
                    })
                    .child(
                        control("clear-search-cache", "Clear cache", false)
                            .disabled(bytes == 0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.applications.clear_cache();
                                cx.notify();
                            })),
                    ),
            ));
        panel
    }

    fn about(&self, scale: f32, cx: &mut Context<Self>) -> gpui::Div {
        let storage = match &self.about.storage {
            Some(Ok(storage)) => format!(
                "Favorites: {} · Preferences: {} · Update settings: {} · Logs: {} files, {}{}",
                storage.favorites,
                kapsel::logs::format_bytes(storage.preferences_bytes),
                kapsel::logs::format_bytes(storage.update_settings_bytes),
                storage.log_files,
                kapsel::logs::format_bytes(storage.log_bytes),
                if storage.unreadable_logs > 0 {
                    format!(" · {} unreadable", storage.unreadable_logs)
                } else {
                    String::new()
                }
            ),
            Some(Err(error)) => format!("Storage summary unavailable: {error}"),
            None if self.about.loading => "Measuring local storage…".into(),
            None => "Storage summary not loaded.".into(),
        };
        let data_directory = self.about.storage.as_ref().and_then(|result| {
            result
                .as_ref()
                .ok()
                .map(|storage| storage.data_directory.clone())
        });
        let portable = self.about.storage.as_ref().map(|result| match result {
            Ok(storage) if storage.portable => "Portable · Data folder beside Kapsel.exe",
            Ok(_) => "Standard user data",
            Err(error) => error.as_str(),
        });
        let executable = std::env::current_exe().ok();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(crate::brand::mark(56., scale))
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Kapsel"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_color(rgb(ACCENT))
                            .child(format!("Version {}", env!("CARGO_PKG_VERSION")))
                            .child(
                                control("copy-version", "Copy version", false).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.copy_metadata("version", env!("CARGO_PKG_VERSION"), cx);
                                    },
                                )),
                            ),
                    )
                    .child(section_label("A native package manager for Windows."))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_center()
                            .gap_3()
                            .child(link("GitHub", ""))
                            .child(url_link("Website", "https://fedetomassini.github.io/kapsel/"))
                            .child(link("Release history", "/releases"))
                            .child(link("Changelog", "/blob/main/.github/CHANGELOG.md"))
                            .child(link("User guide", "/blob/main/docs/USER_GUIDE.md")),
                    ),
            )
            .children(
                [
                    ("Platform", "Windows x64".to_owned()),
                    ("Framework", "GPUI".to_owned()),
                    ("Language", "Rust".to_owned()),
                    ("License", "MIT".to_owned()),
                    (
                        "Storage mode",
                        portable.unwrap_or("Measuring…").to_owned(),
                    ),
                ]
                .map(|(label, value)| {
                    div()
                        .flex()
                        .justify_between()
                        .border_b_1()
                        .border_color(rgb(BORDER))
                        .pb_2()
                        .child(section_label(label))
                        .child(value)
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        control("open-data-directory", "Open data folder", false)
                            .icon(UiIcon::External)
                            .disabled(data_directory.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Ok(storage)) = &this.about.storage {
                                    cx.reveal_path(&storage.data_directory);
                                }
                            })),
                    )
                    .child(
                        control("show-executable", "Show executable in Explorer", false)
                            .icon(UiIcon::External)
                            .disabled(executable.is_none())
                            .on_click({
                                let executable = executable.clone();
                                move |_, _, cx| {
                                    if let Some(executable) = &executable {
                                        cx.reveal_path(executable);
                                    }
                                }
                            }),
                    ),
            )
            .child(section_label(storage))
            .child(row(
                "System information",
                "Copy a sanitized summary: Kapsel version, Windows build, architecture and provider versions only. Never uploaded automatically.",
                if self.about.system.as_ref().is_some_and(|result| result.is_ok()) {
                    control("copy-system-info", "Copy system information", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            if let Some(Ok(text)) = &this.about.system {
                                let text = text.clone();
                                this.copy_metadata("system information", &text, cx);
                            }
                        }),
                    )
                } else {
                    control("copy-system-info", "Loading…", false).disabled(true)
                },
            ))
            .when_some(self.about.system.as_ref(), |view, result| match result {
                Ok(text) => view.child(
                    div()
                        .p_3()
                        .rounded(px(4.))
                        .bg(rgb(SURFACE))
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(11.))
                        .child(text.clone()),
                ),
                Err(error) => view.child(div().text_size(px(12.)).text_color(rgb(crate::theme::DANGER)).child(error.clone())),
            })
            .when_some(self.notices.clone(), |view, path| {
                view.child(
                    control("notices", "Show third-party notices in Explorer", false)
                        .icon(UiIcon::External)
                        .on_click(move |_, _, cx| cx.reveal_path(&path)),
                )
            })
            .when(self.notices.is_none(), |view| {
                view.child(section_label(
                    "Third-party notices are included in the portable ZIP.",
                ))
            })
            .child(section_label("Copyright © 2026 Federico Tomassini").text_center())
    }

    pub(super) fn settings_overlay(
        &self,
        page: Page,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let body = match page {
            Page::General => self.general_settings(cx),
            Page::Appearance => self.appearance_settings(window, cx),
            Page::Catalog => self.catalog_settings(cx),
            Page::Updates => self.update_settings(cx),
            Page::Activity => self.activity_settings(cx),
            Page::About => self.about(window.scale_factor(), cx),
            Page::Shortcuts => div().children(
                [
                    ("Settings", "Ctrl+,"),
                    ("Quick search", "Ctrl+K"),
                    ("Page through quick results", "PgUp / PgDn"),
                    ("Focus search", "Ctrl+F"),
                    ("Focus catalog", "Ctrl+L"),
                    ("Toggle details", "Ctrl+I"),
                    ("Refresh provider inventory", "F5"),
                    ("Toggle favorite for selected row", "Ctrl+D"),
                    ("Copy selected provider ID", "Ctrl+Shift+C"),
                    ("Reveal details", "Double-click a row"),
                    ("Navigate list or settings", "↑ / ↓"),
                    ("Switch theme in Appearance", "← / →"),
                    ("First or last catalog row", "Home / End"),
                    ("Toggle current application", "Space"),
                    ("Select all visible applications", "Ctrl+A"),
                    ("Clear checked applications", "Ctrl+Shift+A"),
                    ("Open quick result", "Enter"),
                    ("Confirm package action or cleanup", "Ctrl+Enter"),
                    ("Close or cancel", "Esc"),
                    ("Exit", "Alt+F4"),
                ]
                .map(|(name, keys)| {
                    div()
                        .py_2()
                        .flex()
                        .items_center()
                        .justify_between()
                        .border_b_1()
                        .border_color(rgb(BORDER))
                        .child(name)
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(4.))
                                .bg(rgb(SURFACE))
                                .text_color(rgb(ACCENT))
                                .child(keys),
                        )
                }),
            ),
        };
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(gpui::rgba(0x000000aa))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id("settings-overlay")
                    .track_focus(&self.operation_focus)
                    .tab_group()
                    .w(px(824.))
                    .h((window.viewport_size().height - px(40.)).min(px(576.)))
                    .flex()
                    .overflow_hidden()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(BACKGROUND))
                    .text_size(px(13.))
                    .child(
                        div()
                            .w(px(200.))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .bg(rgb(SIDEBAR))
                            .px_3()
                            .pb_3()
                            .border_r_1()
                            .border_color(rgb(BORDER))
                            .child(
                                div()
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .h(px(60.))
                                    .flex_shrink_0()
                                    .mb_2()
                                    .text_size(px(18.))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child("Settings"),
                            )
                            .child(div().px_1().mb_2().child(
                                Input::new(&self.settings_search).cleanable(true).h(px(28.)),
                            ))
                            .children(
                                Page::ALL
                                    .into_iter()
                                    .filter(|(item, _, _)| {
                                        self.settings_query.is_empty()
                                            || item.matches_query(&self.settings_query)
                                            || *item == page
                                    })
                                    .map(|(item, label, icon)| {
                                        div()
                                            .when(item == Page::About, |row| {
                                                row.mt_auto()
                                                    .border_t_1()
                                                    .border_color(rgb(BORDER))
                                                    .pt_2()
                                            })
                                            .when(item != Page::About, |row| row.mb(px(3.)))
                                            .child(
                                                navigation_control(
                                                    label,
                                                    label,
                                                    icon,
                                                    item == page,
                                                    (item == Page::Updates
                                                        && self.updates.available())
                                                    .then(|| "New".into()),
                                                )
                                                .when(item != page, |b| b.ghost())
                                                .h(px(28.))
                                                .disabled(self.updates.installing)
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.open_settings(item, window, cx)
                                                    },
                                                )),
                                            )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .pl_6()
                                    .pr_4()
                                    .h(px(60.))
                                    .flex_shrink_0()
                                    .border_b_1()
                                    .border_color(rgb(BORDER))
                                    .child(
                                        div()
                                            .text_size(px(18.))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .child(
                                                Page::ALL.iter().find(|e| e.0 == page).unwrap().1,
                                            ),
                                    )
                                    .child(
                                        icon_control(
                                            "close-settings",
                                            UiIcon::Close,
                                            "Close · Esc",
                                        )
                                        .disabled(self.updates.installing)
                                        .on_click(
                                            cx.listener(|this, _, window, cx| {
                                                this.close_settings(window, cx)
                                            }),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id("settings-content")
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .track_scroll(&self.settings_scroll)
                                            .px_6()
                                            .py_4()
                                            .child(body),
                                    )
                                    .vertical_scrollbar(&self.settings_scroll),
                            ),
                    ),
            )
    }
}
