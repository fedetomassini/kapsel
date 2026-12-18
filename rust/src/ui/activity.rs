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
    pub(super) fn color(self) -> u32 {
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

#[derive(Default)]
pub(super) struct ActivityState {
    pub(super) operation: Option<Operation>,
    pub(super) result: Option<kapsel::packages::ProcessResult>,
    pub(super) logs: Option<kapsel::packages::ProcessLogs>,
    pub(super) error: Option<String>,
    pub(super) elapsed: Duration,
    pub(super) tab: ActivityTab,
    pub(super) preview: String,
    pub(super) preview_error: Option<String>,
    pub(super) truncated: bool,
    pub(super) loading: bool,
    pub(super) reading: bool,
    pub(super) paused: bool,
    last_read: Option<Instant>,
    request: u64,
    expanded: bool,
    pub(super) technical: bool,
    wrap: bool,
    pub(super) scroll: ScrollHandle,
}

impl ActivityState {
    pub(super) fn reset_preview(&mut self) {
        self.request += 1;
        self.loading = false;
        self.last_read = None;
        self.preview.clear();
        self.preview_error = None;
        self.truncated = false;
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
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
                match self.result.as_ref().map(|result| result.exit_code as u32) {
                    Some(0x80070005) => {
                        "Access denied. Check permissions and system policy before trying again."
                    }
                    Some(0x800704c7) => {
                        "Windows reported that the operation was canceled. Check the installed version before trying again."
                    }
                    Some(0x8a150030)
                        if self.operation.as_ref().is_some_and(|op| {
                            op.provider == Provider::Winget && op.action == Action::Uninstall
                        }) =>
                    {
                        "WinGet could not remove the application. Check Output and Diagnostics. For MSI errors, see Windows Event Viewer → Application → MsiInstaller."
                    }
                    _ => {
                        "Check Output and Diagnostics for the provider's explanation. Verify the installed version before trying again."
                    }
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
        .bg(rgba((color << 8) | 0x18))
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
        .bg(rgba((color << 8) | 0x0c))
        .text_size(px(12.))
        .text_color(rgb(color))
        .child(message.into())
}

impl CatalogView {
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
                this.activity.loading = false;
                match preview {
                    Ok(preview) => {
                        let at_bottom = this.activity.scroll.offset().y
                            <= -this.activity.scroll.max_offset().height + px(1.);
                        this.activity.preview = preview.text;
                        this.activity.truncated = preview.truncated;
                        this.activity.preview_error = None;
                        // Follow output only if the user has not scrolled up to inspect older text.
                        if !this.activity.paused && at_bottom {
                            this.activity.scroll.scroll_to_bottom();
                        }
                    }
                    Err(error) => {
                        this.activity.preview.clear();
                        this.activity.truncated = false;
                        this.activity.preview_error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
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
            gpui::Corner::TopRight,
            move |mut menu, _, cx| {
                let Some(view) = owner.upgrade() else {
                    return menu;
                };
                view.update(cx, |this, cx| {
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
                        menu = menu.separator().item(
                            PopupMenuItem::new("Word wrap")
                                .checked(this.activity.wrap)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.activity.wrap = !this.activity.wrap;
                                    cx.notify();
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

    pub(super) fn activity_panel(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (label, tone, _) = self.activity.status(self.operation_running);
        let available = f32::from(window.bounds().size.height);
        // Keep the catalog toolbar and a row accessible, even at the minimum window size.
        let preference_banner = if self.preferences.error.is_some() || self.preferences.saving {
            80.
        } else {
            0.
        };
        let max_height = (available - 70. - 320. - preference_banner).clamp(160., 480.);
        let height = if self.activity.expanded {
            max_height
        } else {
            max_height.min(260.)
        };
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
                            operation.provider.name(),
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
            .when(max_height > 260., |bar| {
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
                    .child(self.activity.preview.clone()),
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
