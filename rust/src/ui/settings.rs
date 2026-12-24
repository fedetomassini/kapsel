use super::*;
use gpui_component::switch::Switch;
use kapsel::{
    packages::Provider,
    self_update::{NOTICES_FILE, REPOSITORY},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    General,
    Updates,
    Activity,
    Shortcuts,
    About,
}

impl Page {
    const ALL: [(Self, &str, UiIcon); 5] = [
        (Self::General, "General", UiIcon::Settings),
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
    External,
    Version,
    None,
}

fn menu_item(label: &'static str, icon: UiIcon, hint: MenuHint) -> PopupMenuItem {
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
            .child(Icon::new(icon).size(px(13.)))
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
            MenuHint::External => row.child(
                Icon::new(UiIcon::External)
                    .size(px(11.))
                    .text_color(rgb(MUTED)),
            ),
            MenuHint::Version => {
                row.child(section_label(concat!("v", env!("CARGO_PKG_VERSION"))).text_size(px(10.)))
            }
            MenuHint::None => row,
        }
    })
}

fn menu_link(label: &'static str, icon: UiIcon, path: &'static str) -> PopupMenuItem {
    menu_item(label, icon, MenuHint::External)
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
                .child(title)
                .child(section_label(hint)),
        )
        .child(action)
}

impl CatalogView {
    pub(super) fn main_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let owner = cx.weak_entity();
        Button::new("main-menu")
            .ghost()
            .compact()
            .icon(UiIcon::Menu)
            .size(px(24.))
            .dropdown_menu(move |menu, _, cx| {
                let Some(view) = owner.upgrade() else {
                    return menu;
                };
                view.update(cx, |this, cx| {
                    let page = |label, icon, hint, page| {
                        menu_item(label, icon, hint).on_click(cx.listener(
                            move |this, _, window, cx| this.open_settings(page, window, cx),
                        ))
                    };
                    menu.min_w(px(200.))
                        .item(page(
                            "Settings",
                            UiIcon::Settings,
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
                                UiIcon::Refresh,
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
                        .item(page(
                            "Keyboard shortcuts",
                            UiIcon::Keyboard,
                            MenuHint::None,
                            Page::Shortcuts,
                        ))
                        .separator()
                        .item(menu_link("GitHub", UiIcon::Code, ""))
                        .item(menu_link("Community", UiIcon::Community, "/discussions"))
                        .item(menu_link(
                            "Report an issue",
                            UiIcon::Bug,
                            "/issues/new/choose",
                        ))
                        .separator()
                        .item(page(
                            "About Kapsel",
                            UiIcon::Info,
                            MenuHint::Version,
                            Page::About,
                        ))
                        .item(
                            menu_item("Exit", UiIcon::Exit, MenuHint::Shortcut("Alt+F4")).on_click(
                                cx.listener(|this, _, window, cx| {
                                    if this.request_close(window, cx) {
                                        window.remove_window();
                                    }
                                }),
                            ),
                        )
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
        window.focus(&self.operation_focus);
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
                "Review Kapsel logs older than 30 days. Deletion requires confirmation.",
                control("review-logs", "Review old logs…", false)
                    .disabled(
                        self.operation_running
                            || self.inventory.busy
                            || self.cleanup.busy
                            || self.preferences.saving,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close_settings(window, cx);
                        this.activity_open = true;
                        this.review_old_logs(cx);
                    })),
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
                    ("First or last catalog row", "Home / End"),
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
                            .p_3()
                            .border_r_1()
                            .border_color(rgb(BORDER))
                            .child(
                                div()
                                    .px_3()
                                    .py_3()
                                    .text_size(px(18.))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child("Settings"),
                            )
                            .children(Page::ALL.map(|(item, label, icon)| {
                                div()
                                    .when(item == Page::About, |row| row.mt_auto())
                                    .when(item != Page::About, |row| row.mb_2())
                                    .child(
                                        control(label, label, item == page)
                                            .when(item != page, |b| b.ghost())
                                            .w_full()
                                            .h(px(38.))
                                            .justify_start()
                                            .icon(icon)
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
