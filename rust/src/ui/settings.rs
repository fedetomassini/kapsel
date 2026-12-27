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
    Updates,
    Activity,
    Shortcuts,
    About,
}

impl Page {
    const ALL: [(Self, &str, UiIcon); 6] = [
        (Self::General, "General", UiIcon::Settings),
        (Self::Appearance, "Appearance", UiIcon::Palette),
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

pub(super) fn row(title: &'static str, hint: &'static str, action: impl IntoElement) -> gpui::Div {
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
    pub(super) fn main_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let owner = cx.weak_entity();
        Button::new("main-menu")
            .accessibility_label("Main menu")
            .ghost()
            .compact()
            .icon(UiIcon::Menu)
            .size(px(24.))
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
        if page == Page::About {
            self.notices = std::env::current_exe()
                .ok()
                .map(|p| p.with_file_name(NOTICES_FILE))
                .filter(|p| p.is_file());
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
            .child(section_label(if self.preferences.session.is_some() {
                "Changes apply immediately and are saved on normal close."
            } else {
                "Preferences unavailable. Changes apply to this session only."
            }))
    }

    fn general_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let session = self.preferences.session.as_ref();
        let read_only = session.is_none() || self.preferences.saving;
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
                "Remember window position",
                "Restore size, position and maximized state on startup.",
                Switch::new("remember-window")
                    .checked(session.is_none_or(|s| s.remember_window()))
                    .disabled(read_only)
                    .on_click(cx.listener(|this, enabled, _, cx| {
                        if !this.preferences.saving
                            && let Some(session) = &mut this.preferences.session
                        {
                            session.set_remember_window(*enabled);
                            cx.notify();
                        }
                    })),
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

    fn activity_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        use kapsel::logs::retention::Scope;
        let bytes = self.applications.cache_bytes();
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
        div()
            .child(row(
                "Word wrap",
                "Wrap long lines in Output and Diagnostics.",
                Switch::new("wrap-activity")
                    .checked(self.activity.wrap)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_wrap(cx))),
            ))
            .child(row(
                "Activity panel",
                "Inspect the latest operation and its logs.",
                control("show-activity", "Open Activity", false).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.close_settings(window, cx);
                        this.activity_open = true;
                        cx.notify();
                    },
                )),
            ))
            .child(row(
                "Log cleanup",
                "Review logs before deleting them. Old logs are over 30 days old.",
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
            ))
    }

    fn about(&self, scale: f32) -> gpui::Div {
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
                            .text_color(rgb(ACCENT))
                            .child(format!("Version {}", env!("CARGO_PKG_VERSION"))),
                    )
                    .child(section_label("A native package manager for Windows."))
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(link("GitHub", ""))
                            .child(link("User guide", "/blob/main/docs/USER_GUIDE.md")),
                    ),
            )
            .children(
                [
                    ("Platform", "Windows x64"),
                    ("Framework", "GPUI"),
                    ("Language", "Rust"),
                    ("License", "MIT"),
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
            Page::Updates => self.update_settings(cx),
            Page::Activity => self.activity_settings(cx),
            Page::About => self.about(window.scale_factor()),
            Page::Shortcuts => div().children(
                [
                    ("Settings", "Ctrl+,"),
                    ("Quick search", "Ctrl+K"),
                    ("Focus search", "Ctrl+F"),
                    ("Focus catalog", "Ctrl+L"),
                    ("Toggle details", "Ctrl+I"),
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
                            .children(Page::ALL.map(|(item, label, icon)| {
                                div()
                                    .when(item == Page::About, |row| {
                                        row.mt_auto().border_t_1().border_color(rgb(BORDER)).pt_2()
                                    })
                                    .when(item != Page::About, |row| row.mb(px(3.)))
                                    .child(
                                        navigation_control(label, label, icon, item == page)
                                            .when(item != page, |b| b.ghost())
                                            .h(px(28.))
                                            .disabled(self.updates.installing)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_settings(item, window, cx)
                                            })),
                                    )
                            })),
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
