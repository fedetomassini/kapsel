use super::*;
use gpui::{EntityInputHandler, Keystroke, MouseButton, rgba};

impl CatalogView {
    pub(super) fn toggle_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.updates.open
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
        self.quick_results = (0..self.applications.len()).collect();
        self.quick_row = 0;
        self.quick_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&self.quick_input.focus_handle(cx));
        cx.notify();
    }

    pub(super) fn close_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_open = false;
        if let Some(focus) = self.previous_focus.take() {
            window.focus(&focus);
        } else {
            window.focus(&self.list_focus);
        }
        cx.notify();
    }

    fn accept_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&index) = self.quick_results.get(self.quick_row) else {
            return;
        };
        self.close_quick_search(window, cx);
        self.reset_filters(window, cx);
        self.inspect_application(index, cx);
        self.show_details = true;
        self.scroll.scroll_to_item(index, ScrollStrategy::Center);
        window.focus(&self.list_focus);
    }

    pub(super) fn quick_keys(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let normalized_key = keystroke.key.to_ascii_lowercase();
        let key = normalized_key.as_str();
        if self.updates.open {
            if key == "escape" {
                self.close_about(window, cx);
            }
            if keystroke.modifiers.control || matches!(key, "escape") {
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
                self.pending_operation = None;
                window.focus(&self.list_focus);
                cx.notify();
            } else if key == "enter" && keystroke.modifiers.control {
                self.start_operation(window, cx);
            }
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        let search_chord = keystroke.modifiers.control
            && !keystroke.modifiers.alt
            && !keystroke.modifiers.shift
            && !keystroke.modifiers.platform;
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
                "down" => {
                    self.quick_row =
                        (self.quick_row + 1).min(self.quick_results.len().saturating_sub(1));
                    cx.notify();
                }
                "up" => {
                    self.quick_row = self.quick_row.saturating_sub(1);
                    cx.notify();
                }
                "tab" => window.focus(&self.quick_input.focus_handle(cx)),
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
        scale: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let start = self.quick_row.saturating_sub(7);
        let end = (start + 8).min(self.quick_results.len());
        div()
            .id("quick-search-overlay")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000088))
            .flex()
            .justify_center()
            .items_start()
            .pt(px(85.))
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
                            .child(Input::new(&self.quick_input).h(px(36.)))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .child(format!(
                                        "{} results · Entire catalog",
                                        self.quick_results.len()
                                    )),
                            ),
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
                            .h(px(48.))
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
                            .child(crate::brand::application_icon(
                                &app.key, &app.name, 28., scale,
                            ))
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
