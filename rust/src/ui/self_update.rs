use super::activity::Tone;
use super::*;
use kapsel::self_update::{self as updater, CheckFrequency, Handoff, PreparedUpdate, Release};

pub(crate) type Checker = fn() -> Result<Option<Release>, String>;

pub(super) struct Updates {
    technical: bool,
    pub(super) installing: bool,
    pub(super) handoff: Option<Handoff>,
    checker: Option<Checker>,
    pub(super) checking: bool,
    downloading: bool,
    pub(super) settings_busy: bool,
    startup: bool,
    frequency: CheckFrequency,
    last_check: Option<u64>,
    startup_error: Option<String>,
    pub(super) confirm: bool,
    pub(super) release: Option<Release>,
    prepared: Option<PreparedUpdate>,
    pub(super) status: String,
    tone: Tone,
    supported: Result<std::path::PathBuf, String>,
}

impl Updates {
    fn finish_startup_save(&mut self, enabled: bool, result: Result<(), String>) {
        self.settings_busy = false;
        self.startup_error = result.err();
        if self.startup_error.is_none() {
            self.startup = enabled;
        }
    }

    pub(super) fn available(&self) -> bool {
        self.release.is_some()
    }
    pub(super) fn startup_enabled(&self) -> bool {
        self.startup
    }
    pub(super) fn frequency_due(&self, now: u64) -> bool {
        if !self.startup || self.checker.is_none() {
            return false;
        }
        updater::UpdateSettings {
            check_on_startup: true,
            frequency: self.frequency,
            last_check: self.last_check,
        }
        .due(now)
    }

    fn finish_frequency_save(&mut self, frequency: CheckFrequency, result: Result<(), String>) {
        self.settings_busy = false;
        if result.is_ok() {
            self.frequency = frequency;
            self.startup_error = None;
        } else {
            self.startup_error = result.err();
        }
    }

    pub(super) fn new(checker: Option<Checker>) -> Self {
        let settings = if checker.is_some() {
            updater::load_settings()
        } else {
            updater::UpdateSettings::default()
        };
        Self {
            technical: false,
            installing: false,
            handoff: None,
            checker,
            checking: false,
            downloading: false,
            settings_busy: false,
            startup: checker.is_some() && settings.check_on_startup,
            frequency: settings.frequency,
            last_check: settings.last_check,
            startup_error: None,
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
    pub(super) fn start_app_check(&mut self, cx: &mut Context<Self>) {
        if self.updates.checking
            || self.updates.downloading
            || self.updates.installing
            || self.updates.settings_busy
            || self.updates.prepared.is_some()
        {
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
        let task = cx.background_executor().spawn(async move {
            let result = checker();
            let checked_at = unix_now();
            let saved = updater::record_last_check_unix(checked_at);
            (result, checked_at, saved)
        });
        cx.spawn(async move |this, cx| {
            let (result, checked_at, saved) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.updates.checking = false;
                this.updates.last_check = Some(checked_at);
                this.updates.startup_error = saved.err();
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
        if self.updates.settings_busy
            || self.updates.installing
            || self.updates.checking
            || self.updates.downloading
            || self.updates.checker.is_none()
        {
            return;
        }
        let enabled = !self.updates.startup;
        self.updates.settings_busy = true;
        self.updates.startup_error = None;
        let task = cx
            .background_executor()
            .spawn(async move { updater::set_startup_enabled(enabled) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.updates.finish_startup_save(enabled, result);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn change_frequency(&mut self, frequency: CheckFrequency, cx: &mut Context<Self>) {
        if self.updates.settings_busy
            || self.updates.installing
            || self.updates.checking
            || self.updates.downloading
            || self.updates.checker.is_none()
            || self.updates.frequency == frequency
        {
            return;
        }
        self.updates.settings_busy = true;
        self.updates.startup_error = None;
        let task = cx
            .background_executor()
            .spawn(async move { updater::set_check_frequency(frequency) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.updates.finish_frequency_save(frequency, result);
                cx.notify();
            });
        })
        .detach();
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

    pub(super) fn update_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let busy = self.updates.checking
            || self.updates.downloading
            || self.updates.installing
            || self.updates.settings_busy;
        let mut content = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.))
                            .child(format!("Kapsel {}", env!("CARGO_PKG_VERSION"))),
                    )
                    .child(
                        Button::new("check-kapsel-update")
                            .secondary()
                            .label(if self.updates.checking {
                                "Checking…"
                            } else {
                                "Check for updates"
                            })
                            .icon(UiIcon::Refresh)
                            .when(!self.updates.available(), |b| b.primary())
                            .disabled(busy || self.updates.prepared.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.start_app_check(cx))),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .py_2()
                    .bg(rgb(SURFACE))
                    .border_l_2()
                    .border_color(rgb(self.updates.tone.color()))
                    .text_size(px(12.))
                    .text_color(rgb(self.updates.tone.color()))
                    .child(self.updates.status.clone()),
            );
        if let Some(release) = &self.updates.release {
            content = content.child(div().child(format!("What’s new in Kapsel {}", release.version)))
                .child(div().id("kapsel-release-notes").h(px(140.)).overflow_y_scroll().p_3().bg(rgb(SIDEBAR))
                    .text_size(px(12.)).child(release.notes.chars().take(32 * 1024).collect::<String>()))
                .when(release.notes.chars().nth(32 * 1024).is_some(), |view| view.child(
                    div().text_size(px(11.)).text_color(rgb(MUTED))
                        .child("Release notes preview is limited. Read the full changelog on GitHub Releases.")))
                .child({
                    let url = format!("https://github.com/{}/releases/tag/v{}", updater::REPOSITORY, release.version);
                    control("kapsel-official-notes", "Official release notes", false)
                        .icon(UiIcon::External)
                        .on_click(move |_, _, cx| cx.open_url(&url))
                })
                .when(!self.updates.confirm, |view| view.child(div().flex().gap_2()
                    .when(self.updates.prepared.is_none(), |row| row.child(
                        Button::new("download-kapsel-update").primary().icon(UiIcon::Install)
                            .label(format!("Download update · {:.1} MiB", release.size as f64 / 1048576.))
                            .disabled(busy || self.updates.supported.is_err())
                            .on_click(cx.listener(|this, _, _, cx| this.download_app_update(cx)))))
                    .when(self.updates.prepared.is_some(), |row| row.child(
                        Button::new("confirm-kapsel-update").primary().label("Apply and restart")
                            .disabled(!self.can_apply_update())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.can_apply_update() { this.updates.confirm = true; cx.notify(); }
                            }))))));
            if let Err(error) = &self.updates.supported {
                content = content.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(error.clone()),
                );
            }
        }
        if self.updates.confirm {
            content = content.child(div().p_3().border_1().border_color(rgb(ACCENT)).flex().flex_col().gap_2()
                .child("Save preferences, close Kapsel, apply the verified update and restart?")
                .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(
                    "Data and unrelated files are not replaced. Previous managed files remain in a rollback directory. All provider/inventory/log tasks must finish first."))
                .child(div().flex().gap_3()
                    .child(control("cancel-kapsel-update", "Cancel", false)
                        .on_click(cx.listener(|this, _, _, cx| { this.updates.confirm = false; cx.notify(); })))
                    .child(control("apply-kapsel-update", "Save, apply and restart", true)
                        .disabled(!self.can_apply_update())
                        .on_click(cx.listener(|this, _, window, cx| this.apply_app_update(cx, window))))));
        }
        let last_check = self
            .updates
            .last_check
            .map(format_utc)
            .unwrap_or_else(|| "Never".into());
        content.child(settings::row("Automatic Kapsel update checks", if self.updates.settings_busy {"Saving update preference…"} else {"Check published releases in the background. Downloads and installation always require your approval."},
            gpui_component::switch::Switch::new("startup-kapsel-check").checked(self.updates.startup)
                .disabled(busy || self.updates.checker.is_none() || self.updates.confirm)
                .on_click(cx.listener(|this, _, _, cx| this.toggle_startup_check(cx)))))
            .child(settings::row(
                "Check frequency",
                "Frequency is measured from the last completed check. Manual disables automatic checks.",
                div().flex().gap_1().children(CheckFrequency::OPTIONS.map(|frequency| {
                    control(frequency.key(), frequency.name(), self.updates.frequency == frequency)
                        .disabled(busy || self.updates.checker.is_none() || !self.updates.startup || self.updates.confirm)
                        .on_click(cx.listener(move |this, _, _, cx| this.change_frequency(frequency, cx)))
                })),
            ))
            .child(div().text_size(px(11.)).text_color(rgb(MUTED)).child(format!("Last check: {last_check} · read-only status, never uploaded.")))
            .when_some(self.updates.startup_error.clone(),|view,error|view.child(div().text_size(px(12.)).text_color(rgb(crate::theme::DANGER)).child(error)))
            .child(div().flex().gap_3().child(settings::link("What's new", "/blob/main/.github/CHANGELOG.md"))
                .child(settings::link("Release history","/releases")))
            .child(div().flex().child(control("update-technical","Technical details", false)
                .icon(if self.updates.technical {UiIcon::Down} else {UiIcon::Right})
                .on_click(cx.listener(|this,_,_,cx| { this.updates.technical = !this.updates.technical; cx.notify(); }))))
            .when(self.updates.technical, |view| view
                .child(section_label("Windows x64 · Unsigned portable builds. Kapsel verifies the ZIP against the SHA-256 digest from GitHub over HTTPS. This is not an independent publisher signature."))
                .when_some(self.updates.release.as_ref(), |view,release| view.child(
                    div().text_size(px(12.)).font_family(cx.theme().mono_font_family.clone()).child(format!("SHA-256: {}",release.sha256)))))
    }
}

pub(super) fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn format_utc(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        seconds / 3_600 % 24,
        seconds / 60 % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_preference_feedback_preserves_the_last_check() {
        let mut updates = Updates::new(None);
        updates.status = "Offline".into();
        updates.tone = Tone::Danger;
        updates.finish_startup_save(true, Err("Read only".into()));
        assert!(!updates.startup);
        assert_eq!(updates.startup_error.as_deref(), Some("Read only"));
        updates.finish_startup_save(true, Ok(()));
        assert!(updates.startup && updates.startup_error.is_none());
        assert_eq!(updates.status, "Offline");
        assert!(matches!(updates.tone, Tone::Danger));
    }
}
