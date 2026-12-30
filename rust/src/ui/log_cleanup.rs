use super::activity::Tone;
use super::*;
use kapsel::logs::retention::{CleanupPlan, Scope};

#[derive(Default)]
pub(super) struct CleanupState {
    pub(super) plan: Option<CleanupPlan>,
    pub(super) busy: bool,
    pub(super) status: Option<(String, Tone)>,
}

impl CatalogView {
    pub(super) fn review_old_logs(&mut self, cx: &mut Context<Self>) {
        self.review_logs(Scope::Old, cx);
    }

    pub(super) fn review_logs(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.updates.installing {
            return;
        }
        if self.operation_running
            || self.inventory.busy
            || self.cleanup.busy
            || self.pending_operation.is_some()
            || self.cleanup.plan.is_some()
            || self.quick_open
            || self.preferences.saving
        {
            return;
        }
        let directory = match &self.log_directory {
            Ok(directory) => directory.clone(),
            Err(error) => {
                self.cleanup.status = Some((error.clone(), Tone::Danger));
                cx.notify();
                return;
            }
        };
        let retention_days = self
            .preferences
            .session
            .as_ref()
            .map(|session| session.retention_days())
            .unwrap_or(30);
        self.cleanup.busy = true;
        self.cleanup.status = Some((
            "Reviewing logs… Nothing has been deleted.".into(),
            Tone::Info,
        ));
        let task = cx.background_executor().spawn(async move {
            kapsel::logs::retention::review_with_days(
                &directory,
                std::time::SystemTime::now(),
                scope,
                retention_days,
            )
        });
        cx.spawn(async move |this, cx| {
            let plan = task.await;
            let _ = this.update(cx, |this, cx| {
                this.cleanup.busy = false;
                match plan {
                    Ok(plan) if plan.count() > 0 => {
                        this.cleanup.status =
                            Some((format!("Log files ready for review: {}.", plan.count()), Tone::Warning));
                        this.cleanup.plan = Some(plan);
                    }
                    Ok(_) if scope == Scope::All => {
                        this.cleanup.status = Some(("No eligible logs. Nothing deleted.".into(), Tone::Neutral))
                    }
                    Ok(_) => {
                        this.cleanup.status = Some((format!(
                            "No eligible logs older than {retention_days} days. Nothing deleted."
                        ), Tone::Neutral))
                    }
                    Err(error) => this.cleanup.status = Some((error, Tone::Danger)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn cancel_log_cleanup(&mut self, cx: &mut Context<Self>) {
        self.cleanup.plan = None;
        self.cleanup.status = Some((
            "Log cleanup cancelled. Nothing deleted.".into(),
            Tone::Neutral,
        ));
        cx.notify();
    }

    pub(super) fn confirm_log_cleanup(&mut self, cx: &mut Context<Self>) {
        if self.operation_running || self.cleanup.busy || self.preferences.saving {
            return;
        }
        let Some(plan) = self.cleanup.plan.take() else {
            return;
        };
        self.cleanup.busy = true;
        self.cleanup.status = Some(("Deleting reviewed logs…".into(), Tone::Info));
        let task = cx
            .background_executor()
            .spawn(async move { kapsel::logs::retention::execute_cleanup(plan) });
        cx.spawn(async move |this, cx| {
            let report = task.await;
            let _ = this.update(cx, |this, cx| {
                this.cleanup.busy = false;
                let tone = if report.failed > 0 { Tone::Danger } else if report.skipped > 0 { Tone::Warning } else { Tone::Success };
                this.cleanup.status = Some((format!(
                    "Log cleanup: {} deleted · {} changed/missing (skipped) · {} could not be deleted.",
                    report.deleted, report.skipped, report.failed
                ), tone));
                this.refresh_log_summary(cx);
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    pub(super) fn cleanup_confirmation(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let plan = self
            .cleanup
            .plan
            .as_ref()
            .expect("rendered only for a reviewed cleanup plan");
        let (title, age) = match plan.scope {
            Scope::All => (
                "Delete all Kapsel logs?",
                "Includes recent logs and the latest operation.".to_owned(),
            ),
            Scope::Old => (
                "Delete old Kapsel logs?",
                format!("Older than {} days.", plan.retention_days()),
            ),
        };
        div().id("log-cleanup-confirmation").absolute().inset_0().occlude()
            .bg(gpui::rgba(0x000000aa)).flex().items_center().justify_center()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().w(px(580.)).p_5().rounded(px(8.)).bg(rgb(BACKGROUND))
                .border_1().border_color(rgb(BORDER)).flex().flex_col().gap_4()
                .child(div().text_size(px(18.)).text_color(rgb(crate::theme::DANGER)).child(title))
                .child(format!("Files: {} · {} KiB · {age}",
                    plan.count(), plan.bytes().div_ceil(1024)))
                .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(plan.directory().display().to_string()))
                .child("This permanently removes only reviewed Kapsel stdout/stderr logs. Changed, linked and unrelated files are excluded.")
                .child(div().flex().gap_3()
                    .child(control("cancel-log-cleanup", "Cancel · Esc", false)
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_log_cleanup(cx))))
                    .child(Button::new("confirm-log-cleanup").label("Delete reviewed logs · Ctrl+Enter").danger()
                        .disabled(self.preferences.saving)
                        .on_click(cx.listener(|this, _, _, cx| this.confirm_log_cleanup(cx))))))
    }
}
