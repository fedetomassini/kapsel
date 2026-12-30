use super::*;
use gpui::{EntityInputHandler, Keystroke, MouseButton, rgba};

const RESULT_HEIGHT: f32 = 48.;

fn quick_layout(window: &Window) -> (f32, usize) {
    let height = f32::from(window.viewport_size().height);
    let top = if height < 660. { 16. } else { 85. };
    let rows = ((height - top - 184.) / RESULT_HEIGHT).clamp(1., 8.) as usize;
    (top, rows)
}

impl CatalogView {
    pub(super) fn toggle_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some()
            || self.pending_operation.is_some()
            || self.cleanup.plan.is_some()
            || self.cleanup.busy
        {
            return;
        }
        if self.quick_open {
            self.close_quick_search(window, cx);
            return;
        }
        self.previous_focus = window.focused(cx);
        self.quick_open = true;
        self.quick_results = self.catalog_matches(&CatalogFilter::default());
        self.quick_row = 0;
        self.quick_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&self.quick_input.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn close_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_open = false;
        if let Some(focus) = self.previous_focus.take() {
            window.focus(&focus, cx);
        } else {
            window.focus(&self.list_focus, cx);
        }
        cx.notify();
    }

    fn accept_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&index) = self.quick_results.get(self.quick_row) else {
            return;
        };
        self.close_quick_search(window, cx);
        self.reset_filters(window, cx);
        let Some(row) = self.visible.iter().position(|&i| i == index) else {
            return;
        };
        self.select_row(row, cx);
        self.show_details = true;
        window.focus(&self.list_focus, cx);
    }

    pub(super) fn quick_keys(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let normalized_key = keystroke.key.to_ascii_lowercase();
        let key = normalized_key.as_str();
        if let Some(page) = self.settings {
            if self.settings_search.focus_handle(cx).is_focused(window)
                && !matches!(key, "escape" | "tab")
            {
                return;
            }
            let cycle_theme = page == Page::Appearance
                && matches!(key, "left" | "right")
                && keystroke.modifiers == gpui::Modifiers::default();
            if key == "escape" {
                self.close_settings(window, cx);
            } else if cycle_theme {
                let count = SCHEMES.len();
                let offset = if key == "right" { 1 } else { count - 1 };
                let scheme = (self.appearance.scheme + offset) % count;
                self.change_appearance(
                    Appearance {
                        scheme,
                        ..self.appearance
                    },
                    window,
                    cx,
                );
            } else if matches!(key, "up" | "down") {
                self.open_settings(page.adjacent(key == "down"), window, cx);
            } else if key == "tab" {
                if keystroke.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                if !self.operation_focus.contains_focused(window, cx) {
                    window.focus(&self.operation_focus, cx);
                }
            }
            if cycle_theme
                || keystroke.modifiers.control
                || matches!(key, "escape" | "up" | "down" | "tab")
            {
                window.prevent_default();
                cx.stop_propagation();
            }
            return;
        }
        if self.cleanup.plan.is_some() {
            if key == "escape" {
                self.cancel_log_cleanup(cx);
            } else if key == "enter" && keystroke.modifiers.control {
                self.confirm_log_cleanup(cx);
            }
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        if self.pending_operation.is_some() {
            if key == "escape" {
                self.cancel_review(window, cx);
            } else if key == "enter" && keystroke.modifiers.control {
                self.start_operation(window, cx);
            }
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        let search_focused = self.search.focus_handle(cx).is_focused(window);
        if !self.quick_open && !search_focused {
            let plain = keystroke.modifiers == gpui::Modifiers::default();
            let control_only = keystroke.modifiers.control
                && !keystroke.modifiers.alt
                && !keystroke.modifiers.shift
                && !keystroke.modifiers.platform;
            if key == "f5" && plain {
                self.refresh_inventory(cx);
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
            if control_only && key == "d" {
                if let Some(index) = self.selected_index()
                    && self.preferences.session.is_some()
                    && !self.preferences.saving
                {
                    self.toggle_favorite(index, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
            let copy_id = keystroke.modifiers.control
                && keystroke.modifiers.shift
                && !keystroke.modifiers.alt
                && !keystroke.modifiers.platform;
            if copy_id && key == "c" {
                if let Some(app) = self.selected_index().map(|index| &self.applications[index])
                    && let Some(id) = self.provider_id(app).map(str::to_owned)
                {
                    let label = format!("{} ID", self.provider.display_name());
                    self.copy_metadata(&label, &id, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
        }
        let toggle_row = key == "space" && keystroke.modifiers == gpui::Modifiers::default();
        let select_all = key == "a"
            && keystroke.modifiers.control
            && !keystroke.modifiers.alt
            && !keystroke.modifiers.platform;
        if (toggle_row || select_all)
            && !self.quick_open
            && self.list_focus.is_focused(window)
            && self.can_change_selection()
        {
            if toggle_row {
                if let Some(index) = self.selected_index() {
                    self.set_checked(Some(index), !self.batch.checked.contains(&index), cx);
                }
            } else {
                self.set_checked(None, !keystroke.modifiers.shift, cx);
            }
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        let search_chord = keystroke.modifiers.control
            && !keystroke.modifiers.alt
            && !keystroke.modifiers.shift
            && !keystroke.modifiers.platform;
        if search_chord && key == "," && !self.quick_open {
            self.open_settings(Page::General, window, cx);
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        if search_chord && matches!(key, "f" | "k") {
            // Let the explicit application bindings dispatch exactly once.
            return;
        }
        if self.quick_open {
            if self.quick_input.update(cx, |input, cx| {
                input.marked_text_range(window, cx).is_some()
            }) {
                return;
            }
            match key {
                "escape" => self.close_quick_search(window, cx),
                "enter" => self.accept_quick_search(window, cx),
                "up" | "down" | "pageup" | "pagedown" => {
                    let step = match key {
                        "up" | "down" => 1,
                        _ if keystroke.modifiers == gpui::Modifiers::default() => {
                            quick_layout(window).1
                        }
                        _ => return,
                    };
                    self.quick_row = if matches!(key, "up" | "pageup") {
                        self.quick_row.saturating_sub(step)
                    } else {
                        (self.quick_row + step).min(self.quick_results.len().saturating_sub(1))
                    };
                    cx.notify();
                }
                "tab" => window.focus(&self.quick_input.focus_handle(cx), cx),
                // Keep workspace shortcuts from moving focus behind the overlay.
                "l" | "i" if keystroke.modifiers.control => {}
                _ => return,
            }
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    pub(super) fn quick_search_overlay(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let scale = window.scale_factor();
        let (top, rows) = quick_layout(window);
        let icons = self.catalog_flag(CatalogFlag::Icons);
        let scope = if self.catalog_flag(CatalogFlag::HideUnsupported) {
            self.provider.display_name()
        } else {
            "Entire catalog"
        };
        let start = self.quick_row.saturating_sub(rows - 1);
        let end = (start + rows).min(self.quick_results.len());
        div()
            .id("quick-search-overlay")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000088))
            .flex()
            .justify_center()
            .items_start()
            .pt(px(top))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.close_quick_search(window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("quick-search-panel")
                    .w(px(620.))
                    .rounded(px(8.))
                    .bg(rgb(BACKGROUND))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .shadow_lg()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .child(div().text_size(px(13.)).child("Find an application"))
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(rgb(MUTED))
                                            .child("esc to close"),
                                    ),
                            )
                            .child(Input::new(&self.quick_input).cleanable(true).h(px(36.)))
                            .child(div().text_size(px(11.)).text_color(rgb(MUTED)).child(
                                match self.quick_results.len() {
                                    0 => format!("No results · {scope}"),
                                    1 => format!("1 result · {scope}"),
                                    count => format!(
                                        "{} of {count} results · {scope}",
                                        self.quick_row + 1
                                    ),
                                },
                            )),
                    )
                    .when(self.quick_results.is_empty(), |view| {
                        view.child(
                            div()
                                .p_6()
                                .text_color(rgb(MUTED))
                                .text_size(px(13.))
                                .child("No matching applications"),
                        )
                    })
                    .children((start..end).map(|row| {
                        let app = &self.applications[self.quick_results[row]];
                        div()
                            .id(("quick-result", row))
                            .h(px(RESULT_HEIGHT))
                            .px_4()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .bg(rgb(if row == self.quick_row {
                                SELECTION
                            } else {
                                BACKGROUND
                            }))
                            .hover(|style| style.bg(rgb(HOVER)))
                            .cursor_pointer()
                            .when(icons, |row| {
                                row.child(crate::brand::application_icon(
                                    &app.key, &app.name, 28., scale,
                                ))
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div().truncate().text_size(px(13.)).child(app.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(rgb(MUTED))
                                            .child(app.category.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(ACCENT))
                                    .child(if row == self.quick_row { "↵" } else { "" }),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.quick_row = row;
                                this.accept_quick_search(window, cx);
                            }))
                    }))
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .border_t_1()
                            .border_color(rgb(BORDER))
                            .text_size(px(11.))
                            .text_color(rgb(MUTED))
                            .child("↑ ↓ navigate     Enter open details     Ctrl+K toggle"),
                    ),
            )
    }
}
