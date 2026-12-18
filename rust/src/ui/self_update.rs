use super::activity::Tone;
use super::*;
use kapsel::self_update::{self as updater, Handoff, PreparedUpdate, Release};

pub(crate) type Checker = fn() -> Result<Option<Release>, String>;

pub(super) struct Updates {
    pub(super) open: bool,
    pub(super) installing: bool,
    pub(super) handoff: Option<Handoff>,
    checker: Option<Checker>,
    pub(super) checking: bool,
    downloading: bool,
    settings_busy: bool,
    startup: bool,
    confirm: bool,
    pub(super) release: Option<Release>,
    prepared: Option<PreparedUpdate>,
    pub(super) status: String,
    tone: Tone,
    supported: Result<std::path::PathBuf, String>,
}

impl Updates {
    pub(super) fn available(&self) -> bool {
        self.release.is_some()
    }
    pub(super) fn startup_enabled(&self) -> bool {
        self.startup
    }
    pub(super) fn new(checker: Option<Checker>) -> Self {
        Self {
            open: false,
            installing: false,
            handoff: None,
            checker,
            checking: false,
            downloading: false,
            settings_busy: false,
            startup: checker.is_some() && updater::startup_enabled(),
            confirm: false,
            release: None,
            prepared: None,
            status: "Kapsel update checks are separate from catalog package updates.".into(),
            tone: Tone::Neutral,
            supported: updater::portable_target(),
        }
    }
}

impl CatalogView {
    pub(super) fn open_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending_operation.is_some() || self.cleanup.plan.is_some() || self.quick_open {
            return;
        }
        self.updates.open = true;
        window.focus(&self.operation_focus);
        cx.notify();
    }

    pub(super) fn close_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.updates.installing {
            return;
        }
        self.updates.open = false;
        self.updates.confirm = false;
        window.focus(&self.list_focus);
        cx.notify();
    }

    pub(super) fn start_app_check(&mut self, cx: &mut Context<Self>) {
        if self.updates.checking || self.updates.downloading || self.updates.installing {
            return;
        }
        let Some(checker) = self.updates.checker else {
            self.updates.status = "Update networking is disabled in this injected fixture.".into();
            self.updates.tone = Tone::Neutral;
            cx.notify();
            return;
        };
        self.updates.checking = true;
        self.updates.release = None;
        self.updates.prepared = None;
        self.updates.confirm = false;
        self.updates.status = "Checking published stable Kapsel releases on GitHub…".into();
        self.updates.tone = Tone::Info;
        let task = cx.background_executor().spawn(async move { checker() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.updates.checking = false;
                match result {
                    Ok(Some(release)) => {
                        this.updates.status = format!(
                            "Kapsel {} is available. Review the notes before downloading.",
                            release.version
                        );
                        this.updates.release = Some(release);
                        this.updates.tone = Tone::Info;
                    }
                    Ok(None) => {
                        this.updates.status = "No newer stable Kapsel version was found.".into();
                        this.updates.tone = Tone::Success;
                    }
                    Err(error) => {
                        this.updates.status = error;
                        this.updates.tone = Tone::Warning;
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn toggle_startup_check(&mut self, cx: &mut Context<Self>) {
        if self.updates.settings_busy || self.updates.installing || self.updates.checker.is_none() {
            return;
        }
        let enabled = !self.updates.startup;
        self.updates.settings_busy = true;
        let task = cx
            .background_executor()
            .spawn(async move { updater::set_startup_enabled(enabled) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.updates.settings_busy = false;
                match result {
                    Ok(()) => {
                        this.updates.startup = enabled;
                        this.updates.status = if enabled { "Checks enabled for future launches. No automatic downloads or installation." }
                            else { "Startup checks disabled. Manual checks remain available." }.into();
                        this.updates.tone = Tone::Neutral;
                    }
                    Err(error) => { this.updates.status = error; this.updates.tone = Tone::Danger; }
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn download_app_update(&mut self, cx: &mut Context<Self>) {
        if self.updates.checking
            || self.updates.downloading
            || self.updates.installing
            || self.updates.supported.is_err()
            || self.updates.checker.is_none()
        {
            return;
        }
        let Some(release) = self.updates.release.clone() else {
            return;
        };
        self.updates.downloading = true;
        self.updates.prepared = None;
        self.updates.status =
            "Downloading and verifying the complete portable ZIP (maximum 64 MiB)…".into();
        self.updates.tone = Tone::Info;
        let task = cx
            .background_executor()
            .spawn(async move { updater::download(release) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.updates.downloading = false;
                match result {
                    Ok(prepared) => {
                        this.updates.prepared = Some(prepared);
                        this.updates.status = "Download verified. Kapsel has not been replaced. Choose Apply and restart when ready.".into();
                        this.updates.tone = Tone::Success;
                    }
                    Err(error) => { this.updates.status = error; this.updates.tone = Tone::Danger; }
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn can_apply_update(&self) -> bool {
        self.updates.prepared.is_some()
            && !self.updates.installing
            && !self.updates.downloading
            && !self.updates.checking
            && !self.updates.settings_busy
            && !self.operation_running
            && !self.inventory.busy
            && !self.cleanup.busy
            && self.pending_operation.is_none()
            && self.cleanup.plan.is_none()
            && !self.preferences.saving
            && self.preferences.error.is_none()
            && self.preferences.session.is_some()
    }

    fn apply_app_update(&mut self, cx: &mut Context<Self>, window: &Window) {
        if !self.updates.confirm || !self.can_apply_update() {
            return;
        }
        let Some(prepared) = self.updates.prepared.clone() else {
            return;
        };
        self.updates.installing = true;
        self.updates.confirm = false;
        self.updates.status =
            "Preparing the restart helper. No installed files have been changed…".into();
        self.updates.tone = Tone::Info;
        let handle = window.window_handle();
        let task = cx
            .background_executor()
            .spawn(async move { updater::launch_helper(&prepared) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = cx.update_window(handle, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    match result {
                        Ok(handoff) => {
                            this.updates.handoff = Some(handoff);
                            this.updates.status =
                                "Saving preferences before update and restart…".into();
                            if this.request_close(window, cx) {
                                window.remove_window();
                            }
                        }
                        Err(error) => {
                            this.updates.installing = false;
                            this.updates.status = error;
                            this.updates.tone = Tone::Danger;
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();
        cx.notify();
    }

    /// No permit means the helper cannot mutate the installation, even if normal close later succeeds.
    pub(super) fn authorize_update_close(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(handoff) = self.updates.handoff.take() else {
            return true;
        };
        match updater::permit_restart(&handoff) {
            Ok(()) => {
                self.updates.installing = false;
                true
            }
            Err(error) => {
                self.updates.installing = false;
                self.updates.status = error;
                self.updates.tone = Tone::Danger;
                // Keep the exact just-saved snapshot; do not reload/accept an external edit here.
                self.preferences.saved = false;
                self.preferences.favorites_changed = false;
                cx.notify();
                false
            }
        }
    }

    pub(super) fn update_save_failed(&mut self) {
        if self.updates.handoff.take().is_some() {
            self.updates.installing = false;
            self.updates.status =
                "Preferences could not be saved. Update cancelled; no restart was authorized."
                    .into();
            self.updates.tone = Tone::Danger;
        }
    }

    pub(super) fn about_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut content = div().flex().flex_col().gap_3()
            .child(div().flex().items_center().justify_between()
                .child(div().text_size(px(20.)).child("About Kapsel"))
                .child(control("close-about", "Close · Esc", false).disabled(self.updates.installing)
                    .on_click(cx.listener(|this, _, window, cx| this.close_about(window, cx)))))
            .child(div().text_size(px(14.)).text_color(rgb(ACCENT))
                .child(format!("Kapsel {} · Windows x64", env!("CARGO_PKG_VERSION"))))
            .child(div().text_size(px(12.)).text_color(rgb(MUTED))
                .child("Copyright © 2026 Federico Tomassini"))
            .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(
                "Native Rust + GPUI · Unsigned portable builds. These controls update Kapsel itself, not applications in the catalog."))
            .child(div().flex().gap_2()
                .child(control("check-kapsel-update", "Check for Kapsel updates", false)
                    .disabled(self.updates.checking || self.updates.downloading || self.updates.installing)
                    .on_click(cx.listener(|this, _, _, cx| this.start_app_check(cx)))))
            .child(control("startup-kapsel-check", if self.updates.startup {
                "Startup check: On" } else { "Startup check: Off" }, self.updates.startup)
                .disabled(self.updates.settings_busy || self.updates.installing || self.updates.checker.is_none())
                .on_click(cx.listener(|this, _, _, cx| this.toggle_startup_check(cx))))
            .child(div().text_size(px(11.)).text_color(rgb(MUTED))
                .child("Startup checks contact GitHub once per launch when enabled, without credentials, telemetry or automatic installation."))
            .child(div().px_3().py_2().bg(rgb(SURFACE)).border_l_2().border_color(rgb(self.updates.tone.color()))
                .text_size(px(12.)).text_color(rgb(self.updates.tone.color())).child(self.updates.status.clone()));
        if let Some(release) = &self.updates.release {
            content = content.child(section_label("Release notes · plain text from the official repository"))
                .child(div().id("kapsel-release-notes").h(px(140.)).overflow_y_scroll().p_3().bg(rgb(SIDEBAR))
                    .text_size(px(12.)).child(release.notes.chars().take(32 * 1024).collect::<String>()))
                .when(release.notes.chars().nth(32 * 1024).is_some(), |view| view.child(
                    div().text_size(px(11.)).text_color(rgb(MUTED))
                        .child("Release notes preview is limited. Read the full changelog on GitHub Releases.")))
                .child(div().text_size(px(11.)).text_color(rgb(MUTED))
                    .child(format!("ZIP: {:.1} MiB · SHA-256: {}", release.size as f64 / (1024. * 1024.), release.sha256)))
                .child(div().text_size(px(11.)).text_color(rgb(MUTED))
                    .child("HTTPS validates GitHub and the API digest detects altered bytes. This is not an independent publisher signature."))
                .child(div().flex().gap_2()
                    .child(control("download-kapsel-update", "Download update", false)
                        .disabled(self.updates.downloading || self.updates.installing || self.updates.prepared.is_some()
                            || self.updates.supported.is_err())
                        .when(self.updates.downloading || self.updates.installing || self.updates.prepared.is_some()
                            || self.updates.supported.is_err(), |button| button.opacity(0.45))
                        .on_click(cx.listener(|this, _, _, cx| this.download_app_update(cx))))
                    .child(control("confirm-kapsel-update", "Apply and restart", true)
                        .disabled(!self.can_apply_update())
                        .when(!self.can_apply_update(), |button| button.opacity(0.45))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.can_apply_update() { this.updates.confirm = true; cx.notify(); }
                        }))));
        }
        if let Err(error) = &self.updates.supported {
            content = content.child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(error.clone()),
            );
        }
        if self.updates.confirm {
            content = content.child(div().p_3().border_1().border_color(rgb(ACCENT)).flex().flex_col().gap_2()
                .child("Save preferences, close Kapsel, apply the verified update and restart?")
                .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(
                    "Data and unrelated files are not replaced. Previous managed files remain in a rollback directory. All provider/inventory/log tasks must finish first."))
                .child(div().flex().gap_2()
                    .child(control("cancel-kapsel-update", "Cancel", false)
                        .on_click(cx.listener(|this, _, _, cx| { this.updates.confirm = false; cx.notify(); })))
                    .child(control("apply-kapsel-update", "Save, apply and restart", true)
                        .disabled(!self.can_apply_update())
                        .on_click(cx.listener(|this, _, window, cx| this.apply_app_update(cx, window))))));
        }
        div()
            .absolute()
            .inset_0()
            .bg(gpui::rgba(0x000000aa))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id("kapsel-about-overlay")
                    .w(px(760.))
                    .max_h(px(620.))
                    .overflow_y_scroll()
                    .p_5()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(BACKGROUND))
                    .child(content),
            )
    }
}
