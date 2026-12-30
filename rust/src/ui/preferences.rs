use super::*;
use gpui::WindowBounds;
use kapsel::preferences::{Preferences, WindowRect, WindowState};

#[derive(Default)]
pub(super) struct Persistence {
    pub(super) session: Option<Preferences>,
    pub(super) error: Option<String>,
    pub(super) saving: bool,
    pub(super) saved: bool,
    pub(super) window: Option<WindowState>,
    pub(super) favorites_changed: bool,
}

pub(super) fn capture_window(window: &Window) -> Option<WindowState> {
    // A minimized Windows window can report a sentinel origin. Keep its last visible state.
    let current = window.bounds();
    if f32::from(current.origin.x).abs() > 20_000. || f32::from(current.origin.y).abs() > 20_000. {
        return None;
    }
    let bounds = window.window_bounds();
    let rectangle = bounds.get_bounds();
    let state = WindowState {
        bounds: WindowRect {
            left: f32::from(rectangle.origin.x).round() as i32,
            top: f32::from(rectangle.origin.y).round() as i32,
            width: f32::from(rectangle.size.width).round() as i32,
            height: f32::from(rectangle.size.height).round() as i32,
        },
        maximized: matches!(bounds, WindowBounds::Maximized(_)),
    };
    state.valid().then_some(state)
}

impl CatalogView {
    pub(super) fn toggle_favorite(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.preferences.saving
            || self.quick_open
            || self.pending_operation.is_some()
            || self.cleanup.plan.is_some()
        {
            return;
        }
        let Some(session) = self.preferences.session.as_mut() else {
            return;
        };
        let Some(app) = self.applications.get(index) else {
            return;
        };
        let enabled = !self.favorites.contains(&app.key.to_lowercase());
        session.set_favorite(&app.key, enabled);
        self.favorites = session.favorites.clone();
        self.preferences.favorites_changed = true;
        self.refilter(cx);
    }

    pub(crate) fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.allow_close(cx) || self.preferences.saving {
            return false;
        }
        if self.preferences.saved {
            return self.authorize_update_close(cx);
        }
        let Some(mut session) = self.preferences.session.clone() else {
            return true;
        };
        if session.catalog_flag(CatalogFlag::RememberLastSearch) {
            session.set_last_search(&self.filter.query);
        }
        if session.catalog_flag(CatalogFlag::RememberLastCategory) {
            session.set_last_category(self.filter.category.as_deref());
        }
        let provider = self.provider;
        let state = self.preferences.window;
        self.preferences.saving = true;
        self.preferences.error = None;
        let handle = window.window_handle();
        let task = cx
            .background_executor()
            .spawn(async move { session.save_snapshot(provider, state) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = cx.update_window(handle, |_, window, cx| {
                let close = this
                    .update(cx, |this, cx| {
                        this.preferences.saving = false;
                        match result {
                            Ok(session) => {
                                this.preferences.session = Some(session);
                                this.preferences.saved = true;
                                this.authorize_update_close(cx)
                            }
                            Err(error) => {
                                this.update_save_failed();
                                this.preferences.error = Some(error);
                                cx.notify();
                                false
                            }
                        }
                    })
                    .unwrap_or(false);
                if close {
                    window.remove_window();
                }
            });
        })
        .detach();
        cx.notify();
        false
    }

    pub(super) fn preferences_banner(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let error = self
            .preferences
            .error
            .clone()
            .unwrap_or_else(|| "Saving preferences…".into());
        div().px_5().py_2().flex_shrink_0().bg(rgb(SURFACE)).flex().flex_col().gap_2()
            .child(div().text_size(px(12.)).text_color(rgb(ACCENT)).child(error))
            .when(self.preferences.session.is_none(), |view| {
                view.child(div().text_size(px(11.)).text_color(rgb(MUTED))
                    .child("The existing file is kept unchanged. Fix or back it up and restart to enable saving."))
            })
            .when(self.preferences.error.is_some() && self.preferences.session.is_some(), |view| {
                view.child(div().flex().gap_3()
                    .child(control("retry-preferences", "Retry save and close", false)
                        .disabled(self.operation_running || self.cleanup.busy || self.preferences.saving)
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.request_close(window, cx) { window.remove_window(); }
                        })))
                    .child(control("discard-preferences", "Close without saving", false)
                        .disabled(self.operation_running || self.cleanup.busy || self.preferences.saving)
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.allow_close(cx) && !this.preferences.saving {
                                this.preferences.saved = true;
                                window.remove_window();
                            }
                        }))))
            })
    }
}
