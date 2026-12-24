use super::activity::{ActivityTab, Operation};
use super::*;
use crate::theme::DANGER;
use gpui::{MouseButton, Timer, rgba};
use kapsel::packages::{Action, PackageCommand, Provider};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

pub(super) struct PendingOperation {
    name: String,
    package_id: String,
    command: PackageCommand,
    target: Option<(String, String)>,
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
            || self.settings.is_some()
            || self.updates.installing
            || self.inventory.busy
            || self.pending_operation.is_some()
            || self.cleanup.busy
            || self.cleanup.plan.is_some()
            || self.preferences.saving
        {
            return;
        }
        if action == Action::Install && self.inventory.view != inventory::View::All {
            return;
        }
        let Some(app) = self
            .visible
            .iter()
            .map(|&i| &self.applications[i])
            .find(|app| Some(app.key.as_str()) == self.selected_key.as_deref())
        else {
            return;
        };
        let id = match self.provider {
            Provider::Winget => app.winget_id.as_deref(),
            Provider::Chocolatey => app.choco_id.as_deref(),
        };
        let Some(id) = id else { return };
        if action == Action::Install && self.installed_package(app).is_some() {
            self.feedback =
                Some("This application is already detected as installed by this provider.".into());
            cx.notify();
            return;
        }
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
        } else if action == Action::Uninstall {
            let Some(installed) = self.installed_package(app) else {
                self.feedback = Some(
                    "Check installed applications first. Uninstall requires a fresh, exact provider match.".into(),
                );
                cx.notify();
                return;
            };
            Some((id.to_owned(), installed.installed.clone()))
        } else {
            None
        };
        let command = if let Some((_, version)) = &target
            && action == Action::Upgrade
        {
            PackageCommand::upgrade_to(self.provider, id, version)
        } else {
            PackageCommand::new(self.provider, action, id)
        };
        match command {
            Ok(command) => {
                self.pending_operation = Some(PendingOperation {
                    package_id: id.to_owned(),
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
                    } else if action == Action::Uninstall {
                        format!("{} (installed {})", app.name, target.as_ref().unwrap().1)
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
            || self.settings.is_some()
            || self.updates.installing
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
            && (match pending.command.action {
                Action::Upgrade => self
                    .inventory
                    .candidate(pending.command.provider, id)
                    .and_then(|package| package.available.as_deref()),
                Action::Uninstall => self
                    .inventory
                    .installed(pending.command.provider, id)
                    .map(|package| package.installed.as_str()),
                Action::Install => None,
            }) != Some(target.as_str())
        {
            self.feedback =
                Some("The provider result expired or changed. Refresh and confirm again.".into());
            cx.notify();
            return;
        }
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
        self.activity_open = true;
        window.focus(&self.list_focus);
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
            self.activity.elapsed = started.elapsed();
            cx.notify();
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                Timer::after(Duration::from_millis(250)).await;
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
                            // Invalidate an in-flight snapshot and load the final bytes, even if paused.
                            this.refresh_completed_activity(cx);
                            this.refresh_inventory(cx);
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
        let app = self
            .applications
            .iter()
            .find(|app| Some(app.key.as_str()) == self.selected_key.as_deref());
        let supported = app.is_some_and(|app| match self.provider {
            Provider::Winget => app.winget_id.is_some(),
            Provider::Chocolatey => app.choco_id.is_some(),
        });
        let installed = app.is_some_and(|app| self.installed_package(app).is_some());
        let updatable = app.is_some_and(|app| self.update_candidate(app).is_some());
        let disabled = self.operation_running
            || self.inventory.busy
            || self.cleanup.busy
            || self.preferences.saving
            || !supported;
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
                supported
                    && !self.operation_running
                    && (installed || self.inventory.view == inventory::View::All),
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
                        .dropdown_menu_with_anchor(gpui::Corner::TopRight, move |menu, _, _| {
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
                .child(div().text_size(px(13.)).child(if pending.command.action == Action::Uninstall {
                    "This removes the selected application using the shown provider. The uninstaller may remove its settings or data; Kapsel cannot restore them. Dependencies are not explicitly requested for removal. Elevation may be required; Kapsel does not elevate itself or bypass policy."
                } else {
                    "This changes software on your computer. The provider downloads files and runs its installer. Source/package agreements are accepted by this command. Elevation may be required; Kapsel does not elevate itself or bypass policy."
                }))
                .child(div().p_3().bg(rgb(SURFACE)).text_size(px(12.)).child(pending.command.display()))
                .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child("You cannot close Kapsel while the provider is active. No automatic retry or forced installer termination."))
                .child(div().flex().gap_3()
                    .child(control("cancel-package", "Cancel · Esc", false).on_click(cx.listener(|this, _, window, cx| {
                        this.pending_operation = None; window.focus(&this.list_focus); cx.notify();
                    })))
                    .child(control("confirm-package", if pending.command.action == Action::Uninstall { "Uninstall · Ctrl+Enter" } else { "Confirm · Ctrl+Enter" }, true)
                        .when(pending.command.action == Action::Uninstall, |button| button.danger())
                        .on_click(cx.listener(|this, _, window, cx| {
                        this.start_operation(window, cx);
                    })))))
    }
}
