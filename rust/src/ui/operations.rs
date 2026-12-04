use super::activity::{ActivityTab, Operation};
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

impl CatalogView {
    pub(crate) fn allow_close(&mut self, cx: &mut Context<Self>) -> bool {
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
            || self.updates.open
            || self.updates.installing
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
            || self.updates.open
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
        self.activity.reset_preview();
        self.activity.result = None;
        self.activity.tab = ActivityTab::Summary;
        self.activity.elapsed = Duration::ZERO;
        self.activity.error = None;
        self.activity.operation = Some(Operation {
            name: pending.name,
            provider: pending.command.provider,
            action: pending.command.action,
            command: pending.command.display(),
        });
        self.feedback = None;
        self.activity_open = true;
        window.focus(&self.list_focus);
        let (sender, receiver) = mpsc::sync_channel(1);
        let started = Instant::now();
        let runner = self.package_runner;
        let worker = std::thread::Builder::new()
            .name("kapsel-package".into())
            .spawn(move || {
                let _ = sender.send(runner(&pending.command));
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
                let result = match receiver.try_recv() {
                    Ok(result) => Some(result),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => Some(Err(
                        "Worker disconnected. Check the provider and logs before retrying.".into(),
                    )),
                };
                let complete = result.is_some();
                if this
                    .update(cx, |this, cx| {
                        this.activity.elapsed = started.elapsed();
                        if let Some(result) = result {
                            this.operation_running = false;
                            this.feedback = None;
                            match result {
                                Ok(result) => {
                                    this.activity.result = Some(result);
                                }
                                Err(error) => this.activity.error = Some(error),
                            }
                            this.refresh_inventory(cx);
                        }
                        cx.notify();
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
