use super::*;
use gpui::{MouseButton, Timer, rgba};
use kapsel::packages::{Action, PackageCommand, Provider};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

pub(super) struct PendingOperation {
    name: String,
    command: PackageCommand,
    target: Option<(String, String)>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ActivityTab {
    #[default]
    Summary,
    Stdout,
    Stderr,
}

#[derive(Default)]
pub(super) struct ActivityState {
    pub(super) result: Option<kapsel::packages::ProcessResult>,
    pub(super) tab: ActivityTab,
    pub(super) preview: String,
    pub(super) loading: bool,
    request: u64,
}

impl CatalogView {
    pub(super) fn select_activity_tab(&mut self, tab: ActivityTab, cx: &mut Context<Self>) {
        self.activity.request += 1;
        self.activity.tab = tab;
        self.activity.loading = false;
        self.activity.preview.clear();
        if tab == ActivityTab::Summary {
            cx.notify();
            return;
        }
        let Some(result) = &self.activity.result else {
            return;
        };
        let path = match tab {
            ActivityTab::Stdout => result.stdout.clone(),
            ActivityTab::Stderr => result.stderr.clone(),
            ActivityTab::Summary => unreachable!(),
        };
        self.activity.loading = true;
        let request = self.activity.request;
        let task = cx
            .background_executor()
            .spawn(async move { kapsel::logs::read_preview(&path) });
        cx.spawn(async move |this, cx| {
            let preview = task.await;
            let _ = this.update(cx, |this, cx| {
                // A new operation or tab selection makes an older read irrelevant.
                if this.activity.request != request {
                    return;
                }
                this.activity.loading = false;
                this.activity.preview = match preview {
                    Ok(preview) => {
                        let text = if preview.text.is_empty() {
                            "This log is empty.".into()
                        } else {
                            preview.text
                        };
                        if preview.truncated {
                            format!(
                                "Showing the first 64 KiB; log truncated for preview.\n\n{text}"
                            )
                        } else {
                            text
                        }
                    }
                    Err(error) => error,
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn allow_close(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.operation_running && !self.cleanup.busy && !self.inventory.busy {
            return true;
        }
        if !self.inventory.busy {
            self.activity_open = true;
        }
        self.feedback = Some(if self.inventory.busy {
            "Cancel the inventory check or wait for it to finish.".into()
        } else if self.cleanup.busy {
            "Wait for the log task to finish.".into()
        } else {
            "Wait for the provider to finish. The installer will not be terminated.".into()
        });
        cx.notify();
        false
    }

    pub(super) fn request_operation(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.operation_running
            || self.inventory.busy
            || self.pending_operation.is_some()
            || self.cleanup.busy
            || self.cleanup.plan.is_some()
            || self.preferences.saving
        {
            return;
        }
        let Some(app) = self
            .applications
            .iter()
            .find(|app| Some(app.key.as_str()) == self.selected_key.as_deref())
        else {
            return;
        };
        let id = match self.provider {
            Provider::Winget => app.winget_id.as_deref(),
            Provider::Chocolatey => app.choco_id.as_deref(),
        };
        let Some(id) = id else { return };
        let target = if action == Action::Upgrade {
            let Some(candidate) = self.update_candidate(app) else {
                self.feedback = Some(
                    "Check updates first. A fresh, unambiguous, unpinned target is required."
                        .into(),
                );
                cx.notify();
                return;
            };
            Some((id.to_owned(), candidate.available.clone().unwrap()))
        } else {
            None
        };
        let command = if let Some((_, version)) = &target {
            PackageCommand::upgrade_to(self.provider, id, version)
        } else {
            PackageCommand::new(self.provider, action, id)
        };
        match command {
            Ok(command) => {
                self.pending_operation = Some(PendingOperation {
                    name: if let Some(candidate) = self
                        .update_candidate(app)
                        .filter(|_| action == Action::Upgrade)
                    {
                        format!(
                            "{} ({} → {})",
                            app.name,
                            candidate.installed,
                            candidate.available.as_deref().unwrap()
                        )
                    } else {
                        app.name.clone()
                    },
                    command,
                    target,
                });
                window.focus(&self.operation_focus);
            }
            Err(error) => self.feedback = Some(error),
        }
        cx.notify();
    }

    pub(super) fn start_operation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.operation_running
            || self.inventory.busy
            || self.cleanup.busy
            || self.cleanup.plan.is_some()
            || self.preferences.saving
        {
            return;
        }
        let Some(pending) = self.pending_operation.take() else {
            return;
        };
        if let Some((id, target)) = &pending.target
            && self
                .inventory
                .candidate(pending.command.provider, id)
                .and_then(|package| package.available.as_deref())
                != Some(target.as_str())
        {
            self.feedback =
                Some("The update result expired or changed. Refresh and confirm again.".into());
            cx.notify();
            return;
        }
        self.inventory.invalidate();
        self.operation_running = true;
        self.activity.request += 1;
        self.activity.result = None;
        self.activity.tab = ActivityTab::Summary;
        self.activity.preview.clear();
        self.activity.loading = false;
        self.feedback = None;
        self.activity_open = true;
        self.operation_status = format!(
            "{} {} via {}…\n{}\nThe provider manages downloads and any installer/elevation prompts.",
            pending.command.action.label(),
            pending.name,
            pending.command.provider.name(),
            pending.command.display()
        );
        window.focus(&self.list_focus);
        let (sender, receiver) = mpsc::sync_channel(1);
        let started = Instant::now();
        let command_text = pending.command.display();
        let runner = self.package_runner;
        let worker = std::thread::Builder::new()
            .name("kapsel-package".into())
            .spawn(move || {
                let _ = sender.send(runner(&pending.command));
            });
        if let Err(error) = worker {
            self.operation_running = false;
            self.operation_status = format!("Cannot start package worker: {error}");
            cx.notify();
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                Timer::after(Duration::from_millis(250)).await;
                let result = match receiver.try_recv() {
                    Ok(result) => Some(result),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => Some(Err("Worker disconnected. Check the provider and logs before retrying.".into())),
                };
                let complete = result.is_some();
                if this.update(cx, |this, cx| {
                    if let Some(result) = result {
                        this.operation_running = false;
                        this.feedback = None;
                        this.operation_status = match result {
                            Ok(result) => {
                                let status = format!("{:?} · Exit code {} · {}s\n{}\nstdout: {}\nstderr: {}\nSelect stdout or stderr to preview output. Logs may contain private information.",
                                    result.outcome, result.exit_code, started.elapsed().as_secs(), command_text,
                                    result.stdout.display(), result.stderr.display());
                                this.activity.result = Some(result);
                                status
                            },
                            Err(error) => format!("Failed: {error}\n{command_text}"),
                        };
                        this.refresh_inventory(cx);
                    } else {
                        this.operation_status = format!("Running · {}s\n{}\nDownloads and installation are managed by the provider. Check for hidden elevation/installer windows.\nClosing and overlapping operations are blocked. The active process is never killed.",
                            started.elapsed().as_secs(), command_text);
                    }
                    cx.notify();
                }).is_err() || complete { break; }
            }
        }).detach();
        cx.notify();
    }

    pub(super) fn package_controls(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let app = self
            .applications
            .iter()
            .find(|app| Some(app.key.as_str()) == self.selected_key.as_deref());
        let supported = app.is_some_and(|app| match self.provider {
            Provider::Winget => app.winget_id.is_some(),
            Provider::Chocolatey => app.choco_id.is_some(),
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .truncate()
                    .child(app.map_or_else(
                        || "Select an application".into(),
                        |app| format!("Actions for {}", app.name),
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .children([Provider::Winget, Provider::Chocolatey].into_iter().map(
                        |provider| {
                            control(provider.name(), provider.name(), self.provider == provider)
                                .disabled(
                                    self.operation_running
                                        || self.inventory.busy
                                        || self.preferences.saving,
                                )
                                .when(self.operation_running, |button| button.opacity(0.45))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.operation_running
                                        || this.inventory.busy
                                        || this.preferences.saving
                                    {
                                        return;
                                    }
                                    this.provider = provider;
                                    this.refilter(cx);
                                }))
                        },
                    ))
                    .child(div().flex_1())
                    .children(
                        [Action::Install, Action::Upgrade]
                            .into_iter()
                            .map(|action| {
                                Button::new(action.label())
                                    .label(action.label())
                                    .when(action == Action::Install, |button| button.primary())
                                    .when(action == Action::Upgrade, |button| button.tooltip("Check for updates first. Update requires fresh, matching installed and available versions with no pin."))
                                    .h(px(34.))
                                    .disabled(
                                        self.operation_running
                                            || self.inventory.busy
                                            || (action == Action::Upgrade
                                                && app.is_none_or(|app| {
                                                    self.update_candidate(app).is_none()
                                                }))
                                            || self.cleanup.busy
                                            || self.preferences.saving
                                            || !supported,
                                    )
                                    .when(
                                        self.operation_running
                                            || self.cleanup.busy
                                            || self.preferences.saving
                                            || !supported,
                                        |button| button.opacity(0.45),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.request_operation(action, window, cx)
                                    }))
                            }),
                    )
                    .child(
                        control("activity", "Activity", self.activity_open).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.activity_open = !this.activity_open;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }

    pub(super) fn activity_panel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .h(px(175.))
            .flex_shrink_0()
            .bg(rgb(SIDEBAR))
            .border_t_1()
            .border_color(rgb(BORDER))
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(section_label("Package activity"))
                    .child(
                        div().flex().gap_2().children(
                            [
                                (ActivityTab::Summary, "Summary"),
                                (ActivityTab::Stdout, "stdout"),
                                (ActivityTab::Stderr, "stderr"),
                            ]
                            .into_iter()
                            .map(|(tab, label)| {
                                control(label, label, self.activity.tab == tab)
                                    .disabled(
                                        tab != ActivityTab::Summary
                                            && self.activity.result.is_none(),
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.select_activity_tab(tab, cx)
                                    }))
                            }),
                        ),
                    )
                    .child(
                        control("review-old-logs", "Review old logs", false)
                            .disabled(
                                self.operation_running
                                    || self.cleanup.busy
                                    || self.preferences.saving,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.review_old_logs(cx))),
                    )
                    .child(
                        control("close-activity", "Hide", false).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.activity_open = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .when_some(self.cleanup.status.clone(), |panel, status| {
                panel.child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(MUTED))
                        .child(status),
                )
            })
            .child(
                div()
                    .id("activity-output")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .text_size(px(12.))
                    .child(if self.activity.tab == ActivityTab::Summary {
                        self.operation_status.clone()
                    } else if self.activity.loading {
                        "Reading log…".into()
                    } else {
                        self.activity.preview.clone()
                    }),
            )
    }

    pub(super) fn confirmation(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let pending = self
            .pending_operation
            .as_ref()
            .expect("confirmation rendered only for pending operations");
        div().id("package-confirmation").absolute().inset_0().occlude().bg(rgba(0x000000aa))
            .flex().items_center().justify_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().track_focus(&self.operation_focus).w(px(580.)).p_5().rounded(px(8.))
                .bg(rgb(BACKGROUND)).border_1().border_color(rgb(BORDER)).flex().flex_col().gap_4()
                .child(div().text_size(px(18.)).child(format!("{} {}?", pending.command.action.label(), pending.name)))
                .child(div().text_size(px(13.)).child("This changes software on your computer. The provider downloads files and runs its installer. Source/package agreements are accepted by this command. Elevation may be required; Kapsel does not elevate itself or bypass policy."))
                .child(div().p_3().bg(rgb(SURFACE)).text_size(px(12.)).child(pending.command.display()))
                .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child("You cannot close Kapsel while the provider is active. No automatic retry or forced installer termination."))
                .child(div().flex().gap_3()
                    .child(control("cancel-package", "Cancel · Esc", false).on_click(cx.listener(|this, _, window, cx| {
                        this.pending_operation = None; window.focus(&this.list_focus); cx.notify();
                    })))
                    .child(control("confirm-package", "Confirm · Ctrl+Enter", true).on_click(cx.listener(|this, _, window, cx| {
                        this.start_operation(window, cx);
                    })))))
    }
}
