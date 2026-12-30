use super::*;
use crate::theme::{DANGER, INFO, WARNING};
use gpui::rgba;
use kapsel::packages::{Action, Outcome, Provider};
use std::{
    path::Path,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ActivityTab {
    #[default]
    Summary,
    Stdout,
    Stderr,
}

#[derive(Clone, Copy)]
pub(super) enum Tone {
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}

impl Tone {
    pub(super) fn color(self) -> crate::theme::Role {
        match self {
            Self::Neutral => MUTED,
            Self::Info => INFO,
            Self::Success => SUCCESS,
            Self::Warning => WARNING,
            Self::Danger => DANGER,
        }
    }
}

pub(super) struct Operation {
    pub(super) name: String,
    pub(super) package_id: String,
    pub(super) started: std::time::SystemTime,
    pub(super) provider: Provider,
    pub(super) action: Action,
    pub(super) command: String,
}

pub(super) struct ActivityState {
    pub(super) operation: Option<Operation>,
    pub(super) result: Option<kapsel::packages::ProcessResult>,
    pub(super) logs: Option<kapsel::packages::ProcessLogs>,
    pub(super) error: Option<String>,
    pub(super) elapsed: Duration,
    pub(super) tab: ActivityTab,
    pub(super) preview: SharedString,
    pub(super) preview_error: Option<String>,
    pub(super) truncated: bool,
    pub(super) loading: bool,
    pub(super) reading: bool,
    pub(super) paused: bool,
    last_read: Option<Instant>,
    request: u64,
    expanded: bool,
    pub(super) technical: bool,
    pub(super) wrap: bool,
    pub(super) auto_scroll: bool,
    pub(super) timestamps: bool,
    line_stamps: Vec<Option<std::time::SystemTime>>,
    stamped_preview: std::cell::OnceCell<SharedString>,
    pub(super) log_summary: Option<Result<kapsel::logs::LogSummary, String>>,
    summary_request: u64,
    pub(super) scroll: ScrollHandle,
}

impl Default for ActivityState {
    fn default() -> Self {
        Self {
            operation: None,
            result: None,
            logs: None,
            error: None,
            elapsed: Duration::ZERO,
            tab: ActivityTab::Summary,
            preview: "".into(),
            preview_error: None,
            truncated: false,
            loading: false,
            reading: false,
            paused: false,
            last_read: None,
            request: 0,
            expanded: false,
            technical: false,
            wrap: false,
            auto_scroll: true,
            timestamps: false,
            line_stamps: Vec::new(),
            stamped_preview: Default::default(),
            log_summary: None,
            summary_request: 0,
            scroll: ScrollHandle::new(),
        }
    }
}

impl ActivityState {
    pub(super) fn reset_preview(&mut self) {
        self.request += 1;
        self.loading = false;
        self.last_read = None;
        self.preview = "".into();
        self.line_stamps.clear();
        self.stamped_preview.take();
        self.preview_error = None;
        self.truncated = false;
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
    }

    pub(super) fn failed(&self) -> bool {
        self.error.is_some()
            || matches!(
                self.result.as_ref().map(|result| &result.outcome),
                Some(Outcome::Failed | Outcome::RestartRequired)
            )
    }

    fn display_preview(&self) -> SharedString {
        if !self.timestamps {
            return self.preview.clone();
        }
        self.stamped_preview
            .get_or_init(|| {
                let mut text = String::new();
                for (index, line) in self.preview.lines().enumerate() {
                    if index > 0 {
                        text.push('\n');
                    }
                    match self.line_stamps.get(index).copied().flatten() {
                        Some(time) => {
                            let seconds = time
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_secs();
                            text.push_str(&format!(
                                "[{:02}:{:02}:{:02} UTC] ",
                                seconds / 3600 % 24,
                                seconds / 60 % 60,
                                seconds % 60
                            ));
                        }
                        None => text.push_str("[earlier] "),
                    }
                    text.push_str(line);
                }
                text.into()
            })
            .clone()
    }

    pub(super) fn summary_text(&self) -> String {
        match &self.log_summary {
            None => "Logs: measuring…".into(),
            Some(Err(_)) => "Logs: unavailable".into(),
            Some(Ok(summary)) if summary.missing => "Logs: no files yet".into(),
            Some(Ok(summary)) if summary.files == 0 && summary.inaccessible == 0 => {
                "Logs: no files yet".into()
            }
            Some(Ok(summary)) => format!(
                "Logs: {} files · {}{}",
                summary.files,
                kapsel::logs::format_bytes(summary.bytes),
                if summary.inaccessible > 0 {
                    format!(" · {} unreadable", summary.inaccessible)
                } else {
                    String::new()
                }
            ),
        }
    }

    pub(super) fn copyable_preview(&self) -> Option<&str> {
        (self.tab != ActivityTab::Summary
            && !self.loading
            && self.preview_error.is_none()
            && !self.preview.is_empty())
        .then_some(self.preview.as_str())
    }

    pub(super) fn clock(&self) -> String {
        let seconds = self.elapsed.as_secs();
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }

    pub(super) fn status(&self, running: bool) -> (&'static str, Tone, &'static str) {
        if running {
            return (
                "Running",
                Tone::Info,
                "Check for a separate installer or Windows permission prompt. Keep Kapsel open until the operation finishes.",
            );
        }
        if self.error.is_some() {
            return (
                "Could not complete",
                Tone::Danger,
                "Check the provider and logs before trying again. Kapsel does not retry automatically.",
            );
        }
        match self.result.as_ref().map(|result| &result.outcome) {
            Some(Outcome::Completed) => (
                "Completed",
                Tone::Success,
                "The provider reported success. Check the refreshed inventory to verify the result.",
            ),
            Some(Outcome::Unchanged) => (
                "No changes",
                Tone::Neutral,
                "The provider reported no changes for this request.",
            ),
            Some(Outcome::AlreadyInstalled) => (
                "Already installed",
                Tone::Info,
                "The provider reported that this package is already installed.",
            ),
            Some(Outcome::RestartRequired) => (
                "Restart required",
                Tone::Warning,
                "The provider reported that a restart is required. Kapsel will not restart your computer.",
            ),
            Some(Outcome::Failed) => (
                "Failed",
                Tone::Danger,
                match (&self.operation, &self.result) {
                    (Some(op), Some(result)) => {
                        kapsel::packages::failure_hint(op.provider, op.action, result.exit_code)
                    }
                    _ => "Check Output and Diagnostics before trying again.",
                },
            ),
            None => (
                "No operations yet",
                Tone::Neutral,
                "Select an application and confirm Install, Update or Uninstall to see its activity here.",
            ),
        }
    }

    fn log_path(&self) -> Option<&Path> {
        match self.tab {
            ActivityTab::Stdout => self
                .logs
                .as_ref()
                .map(|logs| logs.stdout.as_path())
                .or_else(|| self.result.as_ref().map(|result| result.stdout.as_path())),
            ActivityTab::Stderr => self
                .logs
                .as_ref()
                .map(|logs| logs.stderr.as_path())
                .or_else(|| self.result.as_ref().map(|result| result.stderr.as_path())),
            ActivityTab::Summary => None,
        }
    }
}

fn badge(label: impl Into<SharedString>, tone: Tone) -> gpui::Div {
    let color = tone.color();
    div()
        .px_2()
        .py_1()
        .rounded(px(4.))
        .flex_shrink_0()
        .text_size(px(11.))
        .text_color(rgb(color))
        .bg(rgba((color.value() << 8) | 0x18))
        .child(label.into())
}

fn notice(message: impl Into<SharedString>, tone: Tone) -> gpui::Div {
    let color = tone.color();
    div()
        .px_3()
        .py_2()
        .rounded(px(4.))
        .border_l_2()
        .border_color(rgb(color))
        .bg(rgba((color.value() << 8) | 0x0c))
        .text_size(px(12.))
        .text_color(rgb(color))
        .child(message.into())
}

fn update_line_stamps(
    old: &str,
    old_stamps: &[Option<std::time::SystemTime>],
    new: &str,
    live: bool,
    now: std::time::SystemTime,
) -> Vec<Option<std::time::SystemTime>> {
    let new_count = new.lines().count();
    if new == old {
        let mut stamps = old_stamps.to_vec();
        stamps.resize(new_count, None);
        return stamps;
    }
    let stamp = live.then_some(now);
    if old.is_empty() || !new.starts_with(old) {
        return vec![stamp; new_count];
    }
    let old_count = old.lines().count();
    let mut stamps = old_stamps.to_vec();
    stamps.resize(old_count.min(new_count), None);
    while stamps.len() < new_count {
        stamps.push(stamp);
    }
    stamps.truncate(new_count);
    stamps
}

impl CatalogView {
    pub(super) fn refresh_log_summary(&mut self, cx: &mut Context<Self>) {
        let directory = match &self.log_directory {
            Ok(directory) => directory.clone(),
            Err(error) => {
                self.activity.log_summary = Some(Err(error.clone()));
                return;
            }
        };
        self.activity.summary_request += 1;
        let request = self.activity.summary_request;
        self.activity.log_summary = None;
        let task = cx
            .background_executor()
            .spawn(async move { kapsel::logs::summarize(&directory) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.activity.summary_request != request {
                    return;
                }
                this.activity.log_summary = Some(result);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn open_logs_directory(&mut self, cx: &mut Context<Self>) {
        match &self.log_directory {
            Ok(directory) if directory.exists() => cx.reveal_path(directory),
            Ok(directory) => {
                if let Some(parent) = directory.parent() {
                    cx.reveal_path(parent);
                }
                self.feedback =
                    Some("The logs folder is created by the next provider operation.".into());
                cx.notify();
            }
            Err(error) => {
                self.feedback = Some(error.clone());
                cx.notify();
            }
        }
    }

    pub(super) fn toggle_activity_flag(&mut self, flag: CatalogFlag, cx: &mut Context<Self>) {
        if self.preferences.saving || self.updates.installing {
            return;
        }
        let enabled = match flag {
            CatalogFlag::ActivityAutoScroll => {
                self.activity.auto_scroll = !self.activity.auto_scroll;
                self.activity.auto_scroll
            }
            CatalogFlag::ActivityTimestamps => {
                self.activity.timestamps = !self.activity.timestamps;
                self.activity.timestamps
            }
            _ => return,
        };
        if let Some(session) = &mut self.preferences.session {
            session.set_catalog_flag(flag, enabled);
        }
        cx.notify();
    }

    pub(super) fn select_activity_tab(&mut self, tab: ActivityTab, cx: &mut Context<Self>) {
        self.activity.reset_preview();
        self.activity.tab = tab;
        self.activity.loading = self.activity.log_path().is_some();
        self.read_activity_preview(cx);
        cx.notify();
    }

    pub(super) fn refresh_live_activity(&mut self, cx: &mut Context<Self>) {
        if self.operation_running
            && self.activity_open
            && !self.activity.paused
            && self
                .activity
                .last_read
                .is_none_or(|time| time.elapsed() >= Duration::from_millis(500))
        {
            self.read_activity_preview(cx);
        }
    }

    pub(super) fn refresh_completed_activity(&mut self, cx: &mut Context<Self>) {
        // Reject a snapshot captured before completion without discarding the user's scroll position.
        self.activity.request += 1;
        self.read_activity_preview(cx);
        if self.activity_open || self.settings == Some(Page::Activity) {
            self.refresh_log_summary(cx);
        }
    }

    fn read_activity_preview(&mut self, cx: &mut Context<Self>) {
        if self.activity.reading {
            return;
        }
        let Some(path) = self.activity.log_path().map(Path::to_owned) else {
            return;
        };
        self.activity.reading = true;
        self.activity.last_read = Some(Instant::now());
        let request = self.activity.request;
        let task = cx
            .background_executor()
            .spawn(async move { kapsel::logs::read_preview(&path) });
        cx.spawn(async move |this, cx| {
            let preview = task.await;
            let _ = this.update(cx, |this, cx| {
                this.activity.reading = false;
                // Keep at most one disk read in flight, even across tab/operation changes.
                if this.activity.request != request {
                    this.read_activity_preview(cx);
                    return;
                }
                // The initial read must always replace the loading state, even for an empty log.
                let was_loading = std::mem::take(&mut this.activity.loading);
                match preview {
                    Ok(preview) => {
                        if !was_loading
                            && this.activity.preview_error.is_none()
                            && this.activity.truncated == preview.truncated
                            && this.activity.preview == preview.text
                        {
                            return;
                        }
                        let at_bottom = this.activity.scroll.offset().y
                            <= -this.activity.scroll.max_offset().y + px(1.);
                        let live = this.operation_running;
                        let now = std::time::SystemTime::now();
                        this.activity.line_stamps = update_line_stamps(
                            &this.activity.preview,
                            &this.activity.line_stamps,
                            &preview.text,
                            live,
                            now,
                        );
                        this.activity.preview = preview.text.into();
                        this.activity.stamped_preview.take();
                        this.activity.truncated = preview.truncated;
                        this.activity.preview_error = None;
                        // Follow output only if enabled, not paused, and the user has not scrolled up.
                        if !this.activity.paused && this.activity.auto_scroll && at_bottom {
                            this.activity.scroll.scroll_to_bottom();
                        }
                    }
                    Err(error) => {
                        if !was_loading && this.activity.preview_error.as_ref() == Some(&error) {
                            return;
                        }
                        this.activity.preview = "".into();
                        this.activity.line_stamps.clear();
                        this.activity.stamped_preview.take();
                        this.activity.truncated = false;
                        this.activity.preview_error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn copy_activity_output(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.activity.copyable_preview() else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        self.feedback = Some(if self.activity.truncated {
            "Copied preview only (latest 64 KiB).".into()
        } else {
            "Copied log preview.".into()
        });
        cx.notify();
    }

    fn activity_summary(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (_, tone, hint) = self.activity.status(self.operation_running);
        let mut content = div().flex().flex_col().gap_3().child(notice(
            self.activity.error.clone().unwrap_or_else(|| hint.into()),
            tone,
        ));
        if let Some(operation) = &self.activity.operation {
            let mut metadata = div()
                .flex()
                .items_center()
                .gap_4()
                .text_size(px(12.))
                .text_color(rgb(MUTED))
                .child(format!("Package   {}", operation.package_id));
            if let Ok(start) = operation.started.duration_since(std::time::UNIX_EPOCH) {
                let time = |duration: Duration| {
                    let s = duration.as_secs();
                    format!("{:02}:{:02}:{:02} UTC", s / 3600 % 24, s / 60 % 60, s % 60)
                };
                metadata = metadata.child(format!("Started   {}", time(start)));
                if !self.operation_running {
                    metadata = metadata.child(format!(
                        "Finished   {}",
                        time(start + self.activity.elapsed)
                    ));
                }
            }
            content = content.child(metadata).child(
                div().flex().child(
                    control("activity-details", "Technical details", false)
                        .ghost()
                        .icon(if self.activity.technical {
                            UiIcon::Down
                        } else {
                            UiIcon::Right
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.activity.technical = !this.activity.technical;
                            cx.notify();
                        })),
                ),
            );
        }
        if !self.activity.technical {
            return content;
        }
        if let Some(result) = &self.activity.result {
            content = content.child(div().text_size(px(12.)).child(format!(
                "Exit code: {} (0x{:08X})",
                result.exit_code, result.exit_code
            )));
        }
        if let Some(operation) = &self.activity.operation {
            content = content.child(section_label("Command")).child(
                div()
                    .p_3()
                    .rounded(px(4.))
                    .bg(rgb(SURFACE))
                    .text_size(px(12.))
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(operation.command.clone()),
            );
        }
        if let Some(logs) = &self.activity.logs {
            content = content.child(div().text_size(px(11.)).text_color(rgb(MUTED)).child(
                format!(
                    "stdout: {}\nstderr: {}",
                    logs.stdout.display(),
                    logs.stderr.display()
                ),
            ));
        }
        content
    }

    fn activity_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let owner = cx.weak_entity();
        icon_control("activity-menu", UiIcon::More, "Activity options").dropdown_menu_with_anchor(
            gpui::Anchor::TopRight,
            move |mut menu, _, cx| {
                let Some(view) = owner.upgrade() else {
                    return menu;
                };
                view.update(cx, |this, cx| {
                    menu = menu
                        .item(PopupMenuItem::new(this.activity.summary_text()).disabled(true))
                        .item(PopupMenuItem::new("Open logs folder").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.open_logs_directory(cx);
                                this.refresh_log_summary(cx);
                            },
                        )))
                        .separator();
                    if this.activity.log_path().is_some() {
                        menu = menu
                            .item(
                                PopupMenuItem::new("Copy preview")
                                    .disabled(this.activity.copyable_preview().is_none())
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.copy_activity_output(cx)),
                                    ),
                            )
                            .item(PopupMenuItem::new("Copy log path").on_click(cx.listener(
                                |this, _, _, cx| {
                                    if let Some(path) = this.activity.log_path() {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            path.display().to_string(),
                                        ));
                                        this.feedback = Some("Copied log path.".into());
                                        cx.notify();
                                    }
                                },
                            )));
                    }
                    if this.activity.operation.is_some() {
                        menu = menu.item(PopupMenuItem::new("Copy command").on_click(cx.listener(
                            |this, _, _, cx| {
                                if let Some(operation) = &this.activity.operation {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        operation.command.clone(),
                                    ));
                                    this.feedback =
                                        Some("Copied command. Nothing was executed.".into());
                                    cx.notify();
                                }
                            },
                        )));
                    }
                    if this.activity.log_path().is_some() {
                        menu = menu
                            .separator()
                            .item(
                                PopupMenuItem::new("Word wrap")
                                    .checked(this.activity.wrap)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_wrap(cx);
                                    })),
                            )
                            .item(
                                PopupMenuItem::new("Auto-scroll output")
                                    .checked(this.activity.auto_scroll)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_activity_flag(
                                            CatalogFlag::ActivityAutoScroll,
                                            cx,
                                        );
                                    })),
                            )
                            .item(
                                PopupMenuItem::new("Observed timestamps")
                                    .checked(this.activity.timestamps)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_activity_flag(
                                            CatalogFlag::ActivityTimestamps,
                                            cx,
                                        );
                                    })),
                            );
                        if !this.operation_running || this.activity.paused {
                            menu = menu.item(
                                PopupMenuItem::new("Reload")
                                    .disabled(this.activity.reading)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.select_activity_tab(this.activity.tab, cx)
                                    })),
                            );
                        }
                    }
                    if this.activity.operation.is_some() {
                        menu = menu.separator();
                    }
                    menu.item(
                        PopupMenuItem::new("Review old logs…")
                            .disabled(
                                this.operation_running
                                    || this.inventory.busy
                                    || this.cleanup.busy
                                    || this.preferences.saving,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.review_old_logs(cx))),
                    )
                })
            },
        )
    }

    pub(super) fn activity_layout(&self, available: f32) -> (f32, bool) {
        if !self.activity_open {
            return (0., false);
        }
        let max_height = (available - 320.).clamp(160., 480.);
        let compact_height = (available - 420.).clamp(160., 260.);
        let height = if self.activity.expanded {
            max_height
        } else {
            compact_height
        };
        (height, max_height > compact_height)
    }

    pub(super) fn activity_panel(
        &self,
        height: f32,
        expandable: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (label, tone, _) = self.activity.status(self.operation_running);
        let output = self.activity.tab != ActivityTab::Summary;
        let running = self.operation_running;
        let paused = self.activity.paused;
        let operation = self.activity.operation.as_ref();
        let symbol = match tone {
            Tone::Success => UiIcon::Completed,
            Tone::Danger => UiIcon::Failed,
            Tone::Warning => UiIcon::Refresh,
            _ => UiIcon::Activity,
        };
        let mut header = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                Icon::new(symbol)
                    .size(px(17.))
                    .text_color(rgb(tone.color())),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .truncate()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(operation.map_or_else(
                        || "Activity".to_string(),
                        |op| format!("{} · {}", op.action.label(), op.name),
                    )),
            );
        if let Some(operation) = operation {
            header = header
                .child(badge(label, tone))
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(format!(
                            "{}   ·   {}",
                            operation.provider.display_name(),
                            self.activity.clock()
                        )),
                );
        } else {
            header = header.child(div().flex_1());
        }
        if running && output {
            header = header.child(
                icon_control(
                    "pause-activity-log",
                    if paused { UiIcon::Play } else { UiIcon::Pause },
                    if paused {
                        "Resume live preview"
                    } else {
                        "Pause preview only. The operation keeps running."
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.activity.paused = !this.activity.paused;
                    this.refresh_live_activity(cx);
                    cx.notify();
                })),
            );
        }
        header = header
            .child(self.activity_menu(cx))
            .when(expandable, |bar| {
                bar.child(
                    icon_control(
                        "expand-activity",
                        if self.activity.expanded {
                            UiIcon::Compact
                        } else {
                            UiIcon::Expand
                        },
                        if self.activity.expanded {
                            "Compact"
                        } else {
                            "Expand"
                        },
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.activity.expanded = !this.activity.expanded;
                        cx.notify();
                    })),
                )
            })
            .child(
                icon_control(
                    "close-activity",
                    UiIcon::Close,
                    "Hide Activity without canceling the operation",
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.activity_open = false;
                    cx.notify();
                })),
            );
        let tabs = div()
            .flex()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(rgb(BORDER))
            .children(
                [
                    (ActivityTab::Summary, "activity-summary", "Overview"),
                    (ActivityTab::Stdout, "activity-stdout", "Output"),
                    (ActivityTab::Stderr, "activity-stderr", "Diagnostics"),
                ]
                .into_iter()
                .map(|(tab, id, label)| {
                    let selected = self.activity.tab == tab;
                    let disabled = tab != ActivityTab::Summary
                        && self.activity.logs.is_none()
                        && self.activity.result.is_none();
                    div()
                        .border_b_2()
                        .border_color(rgb(if selected { ACCENT } else { SIDEBAR }))
                        .child(
                            Button::new(id)
                                .ghost()
                                .compact()
                                .label(label)
                                .h(px(28.))
                                .text_color(rgb(if selected { TEXT } else { MUTED }))
                                .disabled(disabled)
                                .when(disabled, |button| button.opacity(0.45))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_activity_tab(tab, cx)
                                })),
                        )
                }),
            )
            .child(div().flex_1())
            .when(output && running, |tabs| {
                tabs.child(if paused {
                    badge("Preview paused", Tone::Warning)
                } else {
                    badge("Live", Tone::Info)
                })
            });
        let raw_preview = self.activity.tab != ActivityTab::Summary
            && !self.activity.loading
            && self.activity.preview_error.is_none()
            && !self.activity.preview.is_empty();
        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .when(raw_preview && !self.activity.wrap, |view| {
                view.flex_shrink_0()
            })
            .when(!raw_preview || self.activity.wrap, |view| {
                view.w_full().min_w_0()
            });
        if self.activity.tab == ActivityTab::Summary {
            body = body.child(self.activity_summary(cx));
        } else if self.activity.loading {
            body = body.child(notice("Reading log preview…", Tone::Info));
        } else if let Some(error) = &self.activity.preview_error {
            body = body.child(notice(error.clone(), Tone::Danger));
        } else if self.activity.preview.is_empty() {
            body = body.child(notice(
                if self.operation_running {
                    "Waiting for provider output. Providers may buffer text or show prompts in another window."
                } else {
                    "This log is empty. No output was recorded in this stream."
                },
                Tone::Neutral,
            ));
        } else {
            body = body.child(
                div()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(px(12.))
                    .line_height(px(19.))
                    .when(!self.activity.wrap, |line| line.whitespace_nowrap())
                    .child(self.activity.display_preview()),
            );
        }
        let footer = div().flex().items_center().gap_3()
            .child(div().flex_1().min_w_0().text_size(px(11.)).text_color(rgb(MUTED))
                .child(if self.activity.tab == ActivityTab::Stderr {
                    "stderr  ·  Diagnostics may include informational messages. Check for private data before sharing."
                } else {
                    "stdout  ·  Check for private data before sharing logs."
                }))
            .when(raw_preview && self.activity.truncated, |row| row.child(badge("Latest 64 KiB only", Tone::Warning)))
            .when(raw_preview, |row| row.child(
                icon_control("activity-latest", UiIcon::Latest, "Jump to latest output").h(px(20.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.activity.scroll.scroll_to_bottom();
                        cx.notify();
                    }))));
        div()
            .h(px(height))
            .flex_shrink_0()
            .bg(rgb(SIDEBAR))
            .border_t_1()
            .border_color(rgb(BORDER))
            .flex()
            .flex_col()
            .px_4()
            .py_2()
            .gap_1()
            .child(header)
            .child(tabs)
            .when_some(self.cleanup.status.clone(), |panel, (message, tone)| {
                panel.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(notice(message, tone).flex_1().min_w_0())
                        .child(
                            control("dismiss-cleanup-status", "Dismiss", false)
                                .disabled(self.cleanup.busy)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.cleanup.busy {
                                        this.cleanup.status = None;
                                        cx.notify();
                                    }
                                })),
                        ),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(
                        div()
                            .id("activity-output")
                            .size_full()
                            .flex()
                            .items_start()
                            .overflow_scroll()
                            .track_scroll(&self.activity.scroll)
                            .p_3()
                            .bg(rgb(BACKGROUND))
                            .rounded(px(4.))
                            .child(body),
                    )
                    .scrollbar(
                        &self.activity.scroll,
                        gpui_component::scroll::ScrollbarAxis::Both,
                    ),
            )
            .when(output, |panel| panel.child(footer))
    }
}
