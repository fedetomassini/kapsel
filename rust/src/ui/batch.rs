use super::*;
use gpui_component::checkbox::Checkbox;
use kapsel::packages::Outcome;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    Running,
    Done,
    Unchanged,
    Restart,
    Failed(Option<i32>),
    Skipped,
    Cancelled,
}

impl State {
    fn label(self) -> &'static str {
        match self {
            Self::Waiting => "Pending",
            Self::Running => "Running",
            Self::Done => "Completed",
            Self::Unchanged => "No change",
            Self::Restart => "Restart required",
            Self::Failed(_) => "Failed",
            Self::Skipped => "Skipped · hidden or unverified",
            Self::Cancelled => "Cancelled",
        }
    }
}

#[derive(Default)]
pub(in crate::ui) struct Batch {
    pub(in crate::ui) checked: BTreeSet<usize>,
    jobs: Vec<(Job, State)>,
    // Stays active during the inventory scan, including the final scan after cancellation.
    active: bool,
    expanded: bool,
}

#[derive(Default)]
struct Summary<'a> {
    running: Option<&'a Job>,
    waiting: usize,
    failed: usize,
    cancelled: usize,
    skipped: usize,
    restart: bool,
}

impl Batch {
    fn summary(&self) -> Summary<'_> {
        let mut summary = Summary::default();
        for (job, state) in &self.jobs {
            match state {
                State::Running => summary.running = Some(job),
                State::Waiting => summary.waiting += 1,
                State::Failed(_) => summary.failed += 1,
                State::Cancelled => summary.cancelled += 1,
                State::Skipped => summary.skipped += 1,
                State::Restart => summary.restart = true,
                State::Done | State::Unchanged => {}
            }
        }
        summary
    }

    pub(in crate::ui) fn active(&self) -> bool {
        self.active
    }
    pub(in crate::ui) fn has_jobs(&self) -> bool {
        !self.jobs.is_empty()
    }

    fn cancel_pending(&mut self) {
        for (_, state) in &mut self.jobs {
            if *state == State::Waiting {
                *state = State::Cancelled;
            }
        }
    }

    pub(super) fn worker_failed(&mut self) {
        if self.active {
            self.finish(State::Failed(None));
            self.expanded = true;
            self.active = false;
        }
    }

    fn finish(&mut self, result: State) {
        if let Some((_, state)) = self.jobs.iter_mut().find(|(_, s)| *s == State::Running) {
            *state = result;
        }
        if matches!(result, State::Restart | State::Failed(None)) {
            self.cancel_pending();
        }
    }
}

impl CatalogView {
    pub(in crate::ui) fn can_change_selection(&self) -> bool {
        !self.visible.is_empty()
            && !self.operation_running
            && !self.batch.active
            && !self.updates.installing
            && self.pending_operation.is_none()
    }

    pub(in crate::ui) fn set_checked(
        &mut self,
        index: Option<usize>,
        checked: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.can_change_selection() {
            return;
        }
        match index {
            Some(i) if checked && self.visible.binary_search(&i).is_ok() => {
                self.batch.checked.insert(i);
            }
            Some(i) => {
                self.batch.checked.remove(&i);
            }
            None if checked => self.batch.checked.extend(self.visible.iter().copied()),
            None => self.batch.checked.clear(),
        }
        cx.notify();
    }

    pub(in crate::ui) fn batch_checkbox(
        &self,
        index: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Checkbox {
        let checked = &self.batch.checked;
        let all = !checked.is_empty() && checked.len() == self.visible.len();
        let label = index.map_or_else(
            || "Select all visible applications".to_owned(),
            |i| format!("Select {}", self.applications[i].name),
        );
        Checkbox::new(("batch-select", index.unwrap_or(self.applications.len())))
            .checked(index.map_or(all, |i| checked.contains(&i)))
            .indeterminate(index.is_none() && !all && !checked.is_empty())
            .accessibility_label(label.clone())
            .tooltip(label)
            .disabled(!self.can_change_selection())
            .on_change(cx.listener(move |this, value: &bool, _, cx| {
                cx.stop_propagation();
                this.set_checked(index, *value, cx);
            }))
    }

    // Counts are rendered frequently. Only construct command arguments for an actual review.
    fn batch_indices(&self, action: Action, retry: bool) -> impl Iterator<Item = usize> + '_ {
        let mut ids = BTreeSet::new();
        let failures = self.batch.jobs.iter().filter_map(move |(job, state)| {
            (matches!(state, State::Failed(_))
                && job.command.provider == self.provider
                && job.command.action == action
                && self.visible.binary_search(&job.index).is_ok())
            .then_some(job.index)
        });
        let indices: Box<dyn Iterator<Item = usize> + '_> = if retry {
            Box::new(failures)
        } else {
            Box::new(self.batch.checked.iter().copied())
        };
        indices.filter(move |&i| {
            let app = &self.applications[i];
            let Some(id) = self.provider_id(app) else {
                return false;
            };
            let eligible = match action {
                Action::Install => {
                    self.inventory.fresh(self.provider) && self.package_target(app, action).is_ok()
                }
                Action::Upgrade => self.update_candidate(app).is_some(),
                Action::Uninstall => false,
            };
            eligible
                && PackageCommand::valid_id(self.provider, id)
                && ids.insert(id.to_ascii_lowercase())
        })
    }

    fn review_batch(
        &mut self,
        action: Action,
        retry: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if (retry && !self.batch.checked.is_empty())
            || !self.package_actions_available()
            || self.pending_operation.is_some()
        {
            return;
        }
        let jobs: Result<Vec<_>, _> = self
            .batch_indices(action, retry)
            .map(|i| self.prepare_job(i, action))
            .collect();
        match jobs {
            Ok(jobs) if !jobs.is_empty() => {
                // Capture exclusions with the plan so redraws never reinterpret a retry
                // as a new selection or vice versa.
                let requested = if retry {
                    self.batch.summary().failed
                } else {
                    self.batch.checked.len()
                };
                let excluded = requested - jobs.len();
                self.review(PendingOperation::Batch { jobs, excluded }, window, cx);
            }
            Ok(_) => {}
            Err(error) => {
                self.feedback = Some(error);
                cx.notify();
            }
        }
    }

    fn batch_target_matches(&self, job: &Job) -> bool {
        // An absent match only proves eligibility for a batch install after a fresh scan.
        self.inventory.fresh(self.provider)
            && job.command.action != Action::Uninstall
            && self.target_matches(job)
    }

    pub(super) fn start_batch(&mut self, jobs: Vec<Job>, cx: &mut Context<Self>) {
        if jobs.is_empty() || jobs.iter().any(|job| !self.batch_target_matches(job)) {
            self.feedback =
                Some("Selection or inventory changed. Refresh and review again.".into());
            cx.notify();
            return;
        }
        self.batch = Batch {
            jobs: jobs.into_iter().map(|job| (job, State::Waiting)).collect(),
            active: true,
            ..Default::default()
        };
        self.advance_batch(cx);
    }

    pub(in crate::ui) fn advance_batch(&mut self, cx: &mut Context<Self>) {
        // A failed scan can invalidate all remaining jobs. Walk them once, stopping
        // at the first dispatch; only its completion may trigger the next scan.
        for position in 0..self.batch.jobs.len() {
            let (job, state) = &self.batch.jobs[position];
            if *state != State::Waiting {
                continue;
            }
            if !self.batch_target_matches(job) {
                self.batch.jobs[position].1 = State::Skipped;
                continue;
            }
            let job = job.clone();
            self.batch.jobs[position].1 = State::Running;
            self.run_package(job, cx);
            return;
        }
        self.batch.active = false;
        self.operation_running = false;
        self.batch.expanded = true;
        cx.notify();
    }

    pub(super) fn finish_batch_item(&mut self, cx: &mut Context<Self>) {
        let state =
            self.activity
                .result
                .as_ref()
                .map_or(State::Failed(None), |result| match result.outcome {
                    Outcome::Completed => State::Done,
                    Outcome::AlreadyInstalled | Outcome::Unchanged => State::Unchanged,
                    Outcome::RestartRequired => State::Restart,
                    Outcome::Failed => State::Failed(Some(result.exit_code)),
                });
        self.batch.finish(state);
        // Inventory takes the lock synchronously before returning to the event loop.
        self.refresh_inventory(cx);
        if !self.inventory.busy {
            self.batch.cancel_pending();
            self.advance_batch(cx);
        }
    }

    pub(in crate::ui) fn batch_actions(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut row = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_wrap()
            .child(format!("{} selected", self.batch.checked.len()))
            .child(
                control("batch-clear", "Clear", false)
                    .disabled(!self.can_change_selection())
                    .on_click(cx.listener(|this, _, _, cx| this.set_checked(None, false, cx))),
            );
        if !self.inventory.fresh(self.provider) {
            return row.child(section_label("Refresh inventory to verify targets."));
        }
        for action in [Action::Install, Action::Upgrade] {
            if action == Action::Install && self.inventory.view != inventory::View::All {
                continue;
            }
            let count = self.batch_indices(action, false).count();
            row = row.child(
                Button::new(action.label())
                    .primary()
                    .compact()
                    .label(format!("{} ({count})…", action.label()))
                    .disabled(count == 0 || !self.package_actions_available())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.review_batch(action, false, window, cx)
                    })),
            );
        }
        row
    }

    pub(in crate::ui) fn queue_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let jobs = &self.batch.jobs;
        let total = jobs.len();
        let Summary {
            running,
            waiting,
            failed,
            cancelled,
            skipped,
            restart,
        } = self.batch.summary();
        let finished = total - waiting - usize::from(running.is_some());
        let mut header = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_wrap()
            .child(
                control("queue-toggle", "Queue", self.batch.expanded).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.batch.expanded = !this.batch.expanded;
                        cx.notify();
                    },
                )),
            )
            .child(format!("{finished}/{total} · {failed} failed"))
            .when(skipped > 0, |row| row.child(format!("· {skipped} skipped")))
            .when(cancelled > 0, |row| {
                row.child(format!("· {cancelled} cancelled"))
            })
            .when(restart, |row| {
                row.child(div().text_color(rgb(ACCENT)).child("Restart required"))
            });
        if self.batch.active {
            header = header.child(
                control("queue-stop", "Cancel pending", false)
                    .disabled(waiting == 0)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.batch.cancel_pending();
                        cx.notify();
                    })),
            );
        } else {
            if failed > 0 && self.batch.checked.is_empty() {
                let action = jobs[0].0.command.action;
                let count = self.batch_indices(action, true).count();
                let retry = Button::new("queue-retry")
                    .secondary()
                    .compact()
                    .label(format!("Retry failed ({count})…"))
                    .tooltip("Review visible failed targets with the original provider and fresh inventory")
                    .disabled(count == 0 || !self.package_actions_available())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.review_batch(action, true, window, cx)
                    }));
                header = header.child(retry);
            }
            header = header.child(control("queue-dismiss", "Dismiss", false).on_click(
                cx.listener(|this, _, _, cx| {
                    if !this.batch.active {
                        this.batch.jobs.clear();
                        cx.notify();
                    }
                }),
            ));
        }
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_size(px(12.))
            .child(header)
            .child(
                div()
                    .h(px(4.))
                    .rounded(px(2.))
                    .overflow_hidden()
                    .bg(rgb(BORDER))
                    .child(
                        div()
                            .h_full()
                            .bg(rgb(ACCENT))
                            .w(gpui::relative(finished as f32 / total as f32)),
                    ),
            );
        if self.batch.active {
            let current = running
                .map(|job| {
                    format!(
                        "{} · {} · {}",
                        job.command.action.label(),
                        job.name,
                        self.activity.clock()
                    )
                })
                .unwrap_or_else(|| "Refreshing inventory…".into());
            panel = panel.child(div().truncate().child(current));
        }
        panel.when(self.batch.expanded, |view| {
            view.child(
                div()
                    .id("queue-items")
                    .max_h(px(116.))
                    .overflow_y_scroll()
                    .children(jobs.iter().map(|(job, state)| {
                        div()
                            .flex()
                            .gap_2()
                            .py_1()
                            .child(div().flex_1().min_w_0().truncate().child(job.name.clone()))
                            .child(
                                div()
                                    .text_color(rgb(match state {
                                        State::Failed(_) | State::Restart => crate::theme::DANGER,
                                        State::Done => SUCCESS,
                                        State::Running => ACCENT,
                                        _ => MUTED,
                                    }))
                                    .child(match state {
                                        State::Failed(Some(code)) => format!("Failed · {code}"),
                                        _ => state.label().to_owned(),
                                    }),
                            )
                    })),
            )
        })
    }

    pub(super) fn batch_confirmation(card: gpui::Div, jobs: &[Job], excluded: usize) -> gpui::Div {
        let first = &jobs[0];
        let title = format!(
            "{} {} packages via {}?",
            first.command.action.label(),
            jobs.len(),
            first.command.provider.display_name()
        );
        let commands = div()
            .id("batch-commands")
            .max_h(px(180.))
            .overflow_y_scroll()
            .bg(rgb(SURFACE))
            .p_2()
            .children(jobs.iter().map(|job| {
                div()
                    .py_1()
                    .text_size(px(13.))
                    .child(job.name.clone())
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child(job.command.display()),
                    )
            }));
        card.child(div().text_size(px(18.)).font_weight(gpui::FontWeight::SEMIBOLD).child(title))
            .when(excluded > 0, |view| {
                let message = format!("{excluded} excluded: hidden, ineligible or duplicate packages.");
                view.child(div().text_size(px(13.)).text_color(rgb(ACCENT)).child(message))
            })
            .child(div().text_size(px(13.)).child("Only the packages below will run, one at a time. Source and package agreements are accepted. Installers may request elevation. Cancelling stops pending items only."))
            .child(commands)
            .child(section_label("Hidden or changed targets are skipped. A required restart cancels pending items."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kapsel::packages::Provider;

    fn queue() -> Batch {
        let jobs = [State::Done, State::Running, State::Waiting]
            .into_iter()
            .enumerate()
            .map(|(index, state)| {
                let package_id = format!("Example.Package{index}");
                (
                    Job {
                        index,
                        name: package_id.clone(),
                        command: PackageCommand::new(
                            Provider::Winget,
                            Action::Install,
                            &package_id,
                        )
                        .unwrap(),
                        package_id,
                        target: Target::Install,
                    },
                    state,
                )
            })
            .collect();
        Batch {
            active: true,
            jobs,
            ..Default::default()
        }
    }

    #[test]
    fn cancellation_keeps_running_job_and_previous_results() {
        let mut batch = queue();
        batch.cancel_pending();
        let summary = batch.summary();
        assert_eq!(summary.cancelled, 1);
        assert_eq!(summary.waiting, 0);
        assert_eq!(summary.running.map(|job| job.index), Some(1));
        assert!(batch.jobs[0].1 == State::Done);
        assert!(batch.jobs[1].1 == State::Running);
        batch.finish(State::Failed(Some(1603)));
        assert!(batch.jobs[1].1 == State::Failed(Some(1603)));
        assert!(batch.jobs[2].1 == State::Cancelled);
    }

    #[test]
    fn restart_or_worker_loss_stops_dispatch_but_provider_failure_does_not() {
        for state in [State::Restart, State::Failed(None), State::Failed(Some(1))] {
            let mut batch = queue();
            batch.finish(state);
            assert!(batch.jobs[1].1 == state);
            let next = if state == State::Failed(Some(1)) {
                State::Waiting
            } else {
                State::Cancelled
            };
            assert!(batch.jobs[2].1 == next);
        }
    }
}
