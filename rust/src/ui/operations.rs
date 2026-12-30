use super::activity::{ActivityTab, Operation};
use super::*;
use crate::theme::DANGER;
use gpui::{MouseButton, rgba};
use kapsel::packages::{Action, PackageCommand};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

#[path = "batch.rs"]
mod batch;
pub(super) use batch::Batch;

pub(super) enum PendingOperation {
    Single(Job),
    Batch { jobs: Vec<Job>, excluded: usize },
}

// Keep the reviewed inventory evidence independent of labels and command formatting.
#[derive(Clone, PartialEq, Eq)]
enum Target {
    Install,
    Upgrade {
        installed: String,
        available: String,
    },
    Uninstall {
        installed: String,
    },
}

#[derive(Clone)]
pub(super) struct Job {
    index: usize,
    name: String,
    package_id: String,
    command: PackageCommand,
    target: Target,
}

enum PackageEvent {
    Logs(kapsel::packages::ProcessLogs),
    Finished(Result<kapsel::packages::ProcessResult, String>),
}

impl CatalogView {
    pub(crate) fn allow_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.updates.settings_busy {
            self.feedback = Some("Wait for the startup setting to be saved.".into());
            cx.notify();
            return false;
        }
        if self.updates.installing && self.updates.handoff.is_none() {
            self.feedback = Some("Wait for update preparation to finish.".into());
            cx.notify();
            return false;
        }
        if !self.operation_running && !self.cleanup.busy && !self.inventory.busy {
            return true;
        }
        if !self.inventory.busy {
            self.activity_open = true;
        }
        self.feedback = Some(if self.batch.active() {
            "Cancel pending packages and wait for the current operation and inventory check to finish.".into()
        } else if self.inventory.busy {
            "Cancel the inventory check or wait for it to finish.".into()
        } else if self.cleanup.busy {
            "Wait for the log task to finish.".into()
        } else {
            "Wait for the provider to finish. The installer will not be terminated.".into()
        });
        cx.notify();
        false
    }

    fn package_actions_available(&self) -> bool {
        !self.operation_running
            && !self.batch.active()
            && !self.inventory.busy
            && !self.updates.installing
            && !self.cleanup.busy
            && self.cleanup.plan.is_none()
            && !self.preferences.saving
            && self.settings.is_none()
            && !self.quick_open
    }

    pub(super) fn can_review_single(&self, app: &Application) -> bool {
        self.package_actions_available()
            && self.pending_operation.is_none()
            && self.batch.checked.is_empty()
            && self.provider_id(app).is_some()
    }

    fn package_target(&self, app: &Application, action: Action) -> Result<Target, &'static str> {
        match action {
            Action::Install if !self.can_install(app) => {
                Err("Installation unavailable. Refresh and check the provider inventory.")
            }
            Action::Install => Ok(Target::Install),
            Action::Upgrade => {
                let candidate = self.update_candidate(app).ok_or(
                    "Check updates first. A fresh, unambiguous, unpinned target is required.",
                )?;
                Ok(Target::Upgrade {
                    installed: candidate.installed.clone(),
                    available: candidate
                        .available
                        .clone()
                        .ok_or("Missing update version.")?,
                })
            }
            Action::Uninstall => {
                let package = self.installed_package(app).ok_or(
                    "Check installed applications first. Uninstall requires a fresh, exact provider match.",
                )?;
                Ok(Target::Uninstall {
                    installed: package.installed.clone(),
                })
            }
        }
    }

    fn prepare_job(&self, index: usize, action: Action) -> Result<Job, String> {
        let app = &self.applications[index];
        let id = self
            .provider_id(app)
            .ok_or("Unavailable for this provider.")?;
        let target = self.package_target(app, action)?;
        let (name, command) = match &target {
            Target::Upgrade {
                installed,
                available,
            } => (
                format!("{} ({installed} → {available})", app.name),
                PackageCommand::upgrade_to(self.provider, id, available)?,
            ),
            Target::Uninstall { installed } => (
                format!("{} (installed {installed})", app.name),
                PackageCommand::new(self.provider, action, id)?,
            ),
            Target::Install => (
                app.name.clone(),
                PackageCommand::new(self.provider, action, id)?,
            ),
        };
        Ok(Job {
            index,
            name,
            package_id: id.into(),
            command,
            target,
        })
    }

    fn target_matches(&self, job: &Job) -> bool {
        let app = &self.applications[job.index];
        job.command.provider == self.provider
            && self.visible.contains(&job.index)
            && self.provider_id(app) == Some(job.package_id.as_str())
            && self
                .package_target(app, job.command.action)
                .is_ok_and(|target| target == job.target)
    }

    fn review(&mut self, pending: PendingOperation, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_operation = Some(pending);
        window.focus(&self.operation_focus, cx);
        cx.notify();
    }

    pub(super) fn cancel_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_operation = None;
        window.focus(&self.list_focus, cx);
        cx.notify();
    }

    pub(super) fn request_operation(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.selected_index() else {
            return;
        };
        if !self.can_review_single(&self.applications[index]) {
            return;
        }
        match self.prepare_job(index, action) {
            Ok(job) => self.review(PendingOperation::Single(job), window, cx),
            Err(error) => {
                self.feedback = Some(error);
                cx.notify();
            }
        }
    }

    pub(super) fn start_operation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.package_actions_available() {
            return;
        }
        let Some(pending) = self.pending_operation.take() else {
            return;
        };
        window.focus(&self.list_focus, cx);
        match pending {
            PendingOperation::Batch { jobs, .. } => self.start_batch(jobs, cx),
            PendingOperation::Single(job) if self.target_matches(&job) => self.run_package(job, cx),
            PendingOperation::Single(_) => {
                self.feedback = Some(
                    "The provider result expired or changed. Refresh and confirm again.".into(),
                );
                cx.notify();
            }
        }
    }

    fn run_package(&mut self, pending: Job, cx: &mut Context<Self>) {
        self.inventory.invalidate();
        self.operation_running = true;
        self.activity.reset_preview();
        self.activity.result = None;
        self.activity.logs = None;
        self.activity.paused = false;
        self.activity.technical = false;
        self.activity.tab = ActivityTab::Summary;
        self.activity.elapsed = Duration::ZERO;
        self.activity.error = None;
        self.activity.operation = Some(Operation {
            name: pending.name,
            package_id: pending.package_id,
            started: std::time::SystemTime::now(),
            provider: pending.command.provider,
            action: pending.command.action,
            command: pending.command.display(),
        });
        self.feedback = None;
        if !self.batch.active() {
            self.activity_open = true;
        }
        let (sender, receiver) = mpsc::sync_channel(2);
        let started = Instant::now();
        let runner = self.package_runner;
        let worker = std::thread::Builder::new()
            .name("kapsel-package".into())
            .spawn(move || {
                let result = runner(&pending.command, &|logs| {
                    let _ = sender.send(PackageEvent::Logs(logs));
                });
                let _ = sender.send(PackageEvent::Finished(result));
            });
        if let Err(error) = worker {
            self.operation_running = false;
            self.activity.error = Some(format!("Cannot start package worker: {error}"));
            self.activity_open |= self.catalog_flag(CatalogFlag::ReopenActivityOnFailure);
            self.batch.worker_failed();
            self.refresh_inventory(cx);
            self.activity.elapsed = started.elapsed();
            cx.notify();
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let event = match receiver.try_recv() {
                    Ok(event) => Some(event),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => Some(PackageEvent::Finished(Err(
                        "Worker disconnected. Check the provider and logs before retrying.".into(),
                    ))),
                };
                let complete = matches!(event, Some(PackageEvent::Finished(_)));
                if this
                    .update(cx, |this, cx| {
                        // Poll for completion promptly, but the displayed clock only shows seconds.
                        let elapsed = started.elapsed();
                        let redraw =
                            event.is_some() || elapsed.as_secs() != this.activity.elapsed.as_secs();
                        this.activity.elapsed = elapsed;
                        if let Some(PackageEvent::Logs(logs)) = event {
                            this.activity.logs = Some(logs);
                            if this.activity_open || this.settings == Some(Page::Activity) {
                                this.refresh_log_summary(cx);
                            }
                        } else if let Some(PackageEvent::Finished(result)) = event {
                            this.operation_running = false;
                            this.feedback = None;
                            match result {
                                Ok(result) => {
                                    this.activity.logs = Some(kapsel::packages::ProcessLogs {
                                        stdout: result.stdout.clone(),
                                        stderr: result.stderr.clone(),
                                    });
                                    this.activity.result = Some(result);
                                }
                                Err(error) => this.activity.error = Some(error),
                            }
                            // Reopen Activity on failure without moving focus away from the list or modal.
                            if this.activity.failed()
                                && this.catalog_flag(CatalogFlag::ReopenActivityOnFailure)
                            {
                                this.activity_open = true;
                            }
                            // Invalidate an in-flight snapshot and load the final bytes, even if paused.
                            this.refresh_completed_activity(cx);
                            if this.batch.active() {
                                this.finish_batch_item(cx);
                            } else {
                                this.refresh_inventory(cx);
                            }
                        }
                        this.refresh_live_activity(cx);
                        if redraw {
                            cx.notify();
                        }
                    })
                    .is_err()
                    || complete
                {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn package_controls(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let app = self.selected_index().map(|index| &self.applications[index]);
        let installed = app.is_some_and(|app| self.installed_package(app).is_some());
        let updatable = app.is_some_and(|app| self.update_candidate(app).is_some());
        let disabled = !app.is_some_and(|app| self.can_review_single(app));
        let action = if updatable {
            Action::Upgrade
        } else if installed {
            Action::Uninstall
        } else {
            Action::Install
        };
        let owner = cx.weak_entity();
        let selected = self.selected_key.clone();
        let provider = self.provider;
        div()
            .flex()
            .items_center()
            .gap_2()
            .p_3()
            .when(compact, |row| row.py_1())
            .bg(rgb(SIDEBAR))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded(px(6.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .truncate()
                            .child(app.map_or_else(
                                || "Select an application".into(),
                                |app| app.name.clone(),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .truncate()
                            .child(app.map_or_else(
                                || "Select a catalog application to see its actions.".into(),
                                |app| self.inventory_label(app),
                            )),
                    ),
            )
            .when(
                app.is_some_and(|app| self.provider_id(app).is_some())
                    && !self.operation_running
                    && (installed || app.is_some_and(|app| self.can_install(app))),
                |row| {
                    let selected = selected.clone();
                    row.child(
                        Button::new(action.label())
                            .label(action.label())
                            .icon(match action {
                                Action::Install => UiIcon::Install,
                                Action::Upgrade => UiIcon::Update,
                                Action::Uninstall => UiIcon::Uninstall,
                            })
                            .when(action != Action::Uninstall, |button| button.primary())
                            .when(action == Action::Uninstall, |button| {
                                button.ghost().text_color(rgb(DANGER))
                            })
                            .h(px(32.))
                            .disabled(disabled)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if this.selected_key == selected && this.provider == provider {
                                    this.request_operation(action, window, cx)
                                }
                            })),
                    )
                },
            )
            .when(installed && updatable && !disabled, |row| {
                row.child(
                    icon_control("package-more", UiIcon::More, "More actions")
                        .dropdown_menu_with_anchor(gpui::Anchor::TopRight, move |menu, _, _| {
                            let owner = owner.clone();
                            let selected = selected.clone();
                            menu.item(PopupMenuItem::new("Uninstall…").on_click(
                                move |_, window, cx| {
                                    let _ = owner.update(cx, |this, cx| {
                                        if this.selected_key == selected
                                            && this.provider == provider
                                        {
                                            this.request_operation(Action::Uninstall, window, cx);
                                        }
                                    });
                                },
                            ))
                        }),
                )
            })
    }

    pub(super) fn confirmation(
        &self,
        pending: &PendingOperation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let card = div()
            .track_focus(&self.operation_focus)
            .p_5()
            .rounded(px(8.))
            .bg(rgb(BACKGROUND))
            .border_1()
            .border_color(rgb(BORDER))
            .flex()
            .flex_col();
        let (card, confirm) = match pending {
            PendingOperation::Single(job) => {
                let uninstall = job.command.action == Action::Uninstall;
                let label = if uninstall {
                    "Uninstall · Ctrl+Enter"
                } else {
                    "Confirm · Ctrl+Enter"
                };
                let confirm = control("confirm-package", label, true)
                    .when(uninstall, |button| button.danger());
                (
                    Self::single_confirmation(card.w(px(580.)).gap_4(), job),
                    confirm,
                )
            }
            PendingOperation::Batch { jobs, excluded } => (
                Self::batch_confirmation(card.w(px(640.)).gap_3(), jobs, *excluded),
                Button::new("batch-start")
                    .primary()
                    .label("Start queue · Ctrl+Enter"),
            ),
        };
        let buttons = div()
            .flex()
            .gap_3()
            .child(
                control("cancel-package", "Cancel · Esc", false)
                    .on_click(cx.listener(|this, _, window, cx| this.cancel_review(window, cx))),
            )
            .child(
                confirm
                    .on_click(cx.listener(|this, _, window, cx| this.start_operation(window, cx))),
            );
        div()
            .id("package-confirmation")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x000000aa))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(card.child(buttons))
    }

    fn single_confirmation(card: gpui::Div, job: &Job) -> gpui::Div {
        let title = format!("{} {}?", job.command.action.label(), job.name);
        let warning = if job.command.action == Action::Uninstall {
            "This removes the selected application using the shown provider. The uninstaller may remove its settings or data; Kapsel cannot restore them. Dependencies are not explicitly requested for removal. Elevation may be required; Kapsel does not elevate itself or bypass policy."
        } else {
            "This changes software on your computer. The provider downloads files and runs its installer. Source/package agreements are accepted by this command. Elevation may be required; Kapsel does not elevate itself or bypass policy."
        };
        card.child(div().text_size(px(18.)).font_weight(gpui::FontWeight::SEMIBOLD).child(title))
            .child(div().text_size(px(13.)).child(warning))
            .child(div().p_3().bg(rgb(SURFACE)).text_size(px(12.)).child(job.command.display()))
            .child(section_label("You cannot close Kapsel while the provider is active. No automatic retry or forced installer termination."))
    }
}
