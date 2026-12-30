use super::*;
use kapsel::inventory::Snapshot;
use kapsel::packages::Provider;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, UNIX_EPOCH};

pub(super) type Scanner = fn(Provider, Arc<AtomicBool>) -> Result<Snapshot, String>;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum View {
    #[default]
    All,
    Installed,
    Updates,
}

#[derive(Default)]
pub(super) struct ProviderState {
    snapshot: Option<Snapshot>,
    catalog_installed: usize,
    catalog_updates: usize,
    error: Option<String>,
}

#[derive(Default)]
pub(super) struct Inventory {
    providers: [ProviderState; 2],
    pub(super) busy: bool,
    pub(super) view: View,
    cancel: Option<Arc<AtomicBool>>,
}

impl Inventory {
    fn current_snapshot(&self, provider: Provider) -> Option<&Snapshot> {
        let state = self.state(provider);
        // Keep stale rows for display, but never authorize actions from them.
        if self.busy || state.error.is_some() {
            return None;
        }
        state.snapshot.as_ref().filter(|snapshot| snapshot.fresh())
    }

    pub(super) fn fresh(&self, provider: Provider) -> bool {
        self.current_snapshot(provider).is_some()
    }

    pub(super) fn unavailable(&self, provider: Provider) -> bool {
        let state = self.state(provider);
        state.error.is_some()
            || (self.view == View::Updates
                && state.snapshot.as_ref().is_some_and(|s| s.updates.is_err()))
    }

    pub(super) fn installed(
        &self,
        provider: Provider,
        id: &str,
    ) -> Option<&kapsel::inventory::Package> {
        self.current_snapshot(provider)?
            .installed
            .packages
            .get(&id.to_ascii_lowercase())
    }

    pub(super) fn candidate(
        &self,
        provider: Provider,
        id: &str,
    ) -> Option<&kapsel::inventory::Package> {
        self.current_snapshot(provider)?.candidate(id)
    }

    pub(super) fn invalidate(&mut self) {
        for state in &mut self.providers {
            if state.snapshot.is_some() {
                state.error = Some(
                    "Software may have changed. Refresh required before another update or uninstall.".into(),
                );
            }
        }
    }

    fn index(provider: Provider) -> usize {
        match provider {
            Provider::Winget => 0,
            Provider::Chocolatey => 1,
        }
    }

    fn state(&self, provider: Provider) -> &ProviderState {
        &self.providers[Self::index(provider)]
    }
}

pub(super) fn relative_age(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    if seconds < 5 {
        "just now".into()
    } else if seconds < 60 {
        format!("{seconds}s ago")
    } else if seconds < 3600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86400 {
        format!("{}h ago", seconds / 3600)
    } else {
        format!("{}d ago", seconds / 86400)
    }
}

impl CatalogView {
    /// Compact sidebar badges: `*` marks a stale/refreshing snapshot, `!` a failed
    /// check with no snapshot, `–` not checked, `n/a` unavailable updates, and numbers
    /// include zero to distinguish an empty provider result.
    pub(super) fn sidebar_inventory_badges(&self) -> (String, String, String, String) {
        let state = self.inventory.state(self.provider);
        let busy = self.inventory.busy;
        let stale =
            busy || state.error.is_some() || state.snapshot.as_ref().is_some_and(|s| !s.fresh());
        let mark = |value: String| if stale { format!("{value}*") } else { value };
        let installed = match (&state.snapshot, &state.error) {
            (Some(_), _) => mark(state.catalog_installed.to_string()),
            (None, Some(_)) => "!".into(),
            (None, None) if busy => "…".into(),
            (None, None) => "–".into(),
        };
        let updates = match (&state.snapshot, &state.error) {
            (Some(snapshot), _) => match &snapshot.updates {
                Ok(_) => mark(state.catalog_updates.to_string()),
                Err(_) => "n/a".into(),
            },
            (None, Some(_)) => "!".into(),
            (None, None) if busy => "…".into(),
            (None, None) => "–".into(),
        };
        let detail = if let Some(error) = &state.error {
            format!("Check failed: {error}")
        } else if let Some(snapshot) = &state.snapshot {
            format!(
                "Checked {} · {}",
                relative_age(snapshot.started.elapsed()),
                if stale { "stale" } else { "fresh" }
            )
        } else if busy {
            "Checking…".into()
        } else {
            "Not checked".into()
        };
        let installed_tip = format!("Installed · {installed} · {detail}");
        let updates_tip = format!("Updates · {updates} · {detail}");
        (installed, installed_tip, updates, updates_tip)
    }

    pub(super) fn choose_provider(&mut self, provider: Provider, cx: &mut Context<Self>) {
        if self.operation_running
            || self.inventory.busy
            || self.preferences.saving
            || self.updates.installing
            || self.pending_operation.is_some()
        {
            return;
        }
        if self.provider != provider {
            self.batch.checked.clear();
        }
        self.provider = provider;
        self.refilter(cx);
        self.ensure_inventory(cx);
    }

    pub(super) fn ensure_inventory(&mut self, cx: &mut Context<Self>) {
        if !self.inventory.fresh(self.provider) {
            self.refresh_inventory(cx);
        }
    }
    pub(super) fn installed_package(
        &self,
        app: &Application,
    ) -> Option<&kapsel::inventory::Package> {
        self.inventory
            .installed(self.provider, self.provider_id(app)?)
    }
    pub(super) fn cancel_inventory(&mut self) {
        if let Some(cancel) = &self.inventory.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
    pub(super) fn update_candidate(
        &self,
        app: &Application,
    ) -> Option<&kapsel::inventory::Package> {
        self.inventory
            .candidate(self.provider, self.provider_id(app)?)
    }

    pub(super) fn provider_id<'a>(&self, app: &'a Application) -> Option<&'a str> {
        match self.provider {
            Provider::Winget => app.winget_id.as_deref(),
            Provider::Chocolatey => app.choco_id.as_deref(),
        }
    }

    pub(super) fn can_install(&self, app: &Application) -> bool {
        // Expiration can revoke an action, but must never turn Update into Install.
        self.inventory.view == View::All
            && self.provider_id(app).is_some_and(|id| {
                self.inventory
                    .state(self.provider)
                    .snapshot
                    .as_ref()
                    .is_none_or(|snapshot| !snapshot.conflicts_with_install(id))
            })
    }

    pub(super) fn inventory_matches(&self, app: &Application) -> bool {
        let state = self.inventory.state(self.provider);
        let id = self
            .provider_id(app)
            .unwrap_or_default()
            .to_ascii_lowercase();
        match self.inventory.view {
            View::All => true,
            View::Installed => state
                .snapshot
                .as_ref()
                .is_some_and(|s| s.installed.packages.contains_key(&id)),
            // Keep unverified/pinned candidates visible for review, but never enable their action.
            View::Updates => state
                .snapshot
                .as_ref()
                .and_then(|s| s.updates.as_ref().ok())
                .is_some_and(|s| s.packages.contains_key(&id)),
        }
    }

    pub(super) fn inventory_label(&self, app: &Application) -> String {
        let Some(id) = self.provider_id(app) else {
            return "Not supported by this provider".into();
        };
        let state = self.inventory.state(self.provider);
        let Some(snapshot) = &state.snapshot else {
            return "Not checked".into();
        };
        let key = id.to_ascii_lowercase();
        let old = !snapshot.fresh() || state.error.is_some() || self.inventory.busy;
        let suffix = if old {
            " · previous result, recheck required"
        } else {
            ""
        };
        let Some(installed) = snapshot.installed.packages.get(&key) else {
            if snapshot.conflicts_with_install(id) {
                return format!("Installation unclear · check provider records{suffix}");
            }
            return format!("Not detected{suffix} · may still be installed");
        };
        let update = snapshot
            .updates
            .as_ref()
            .ok()
            .and_then(|u| u.packages.get(&key));
        if let Some(update) = update {
            let available = update.available.as_deref().unwrap_or("Unknown");
            let guard = if update.pinned {
                " · pinned"
            } else if self.update_candidate(app).is_none() {
                " · review required"
            } else {
                ""
            };
            format!("{} → {available}{guard}{suffix}", installed.installed)
        } else {
            format!(
                "Installed {} · {}{suffix}",
                installed.installed,
                if snapshot.updates.is_err() {
                    "updates unknown"
                } else {
                    "no update reported"
                }
            )
        }
    }

    pub(super) fn refresh_inventory(&mut self, cx: &mut Context<Self>) {
        if self.updates.installing
            || self.inventory.busy
            || self.operation_running
            || self.pending_operation.is_some()
            || self.cleanup.busy
            || self.cleanup.plan.is_some()
            || self.preferences.saving
        {
            return;
        }
        let provider = self.provider;
        self.inventory.busy = true;
        let cancel = Arc::new(AtomicBool::new(false));
        self.inventory.cancel = Some(cancel.clone());
        let scanner = self.inventory_scanner;
        let task = cx
            .background_executor()
            .spawn(async move { scanner(provider, cancel) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.inventory.busy = false;
                this.inventory.cancel = None;
                let index = Inventory::index(provider);
                match result {
                    Ok(snapshot) => {
                        // Count matching catalog rows once per scan, before display filters.
                        let mut catalog_installed = 0;
                        let mut catalog_updates = 0;
                        for id in this
                            .applications
                            .iter()
                            .filter_map(|app| this.provider_id(app))
                        {
                            let key = id.to_ascii_lowercase();
                            catalog_installed +=
                                usize::from(snapshot.installed.packages.contains_key(&key));
                            catalog_updates += usize::from(
                                snapshot
                                    .updates
                                    .as_ref()
                                    .is_ok_and(|list| list.packages.contains_key(&key)),
                            );
                        }
                        this.inventory.providers[index] = ProviderState {
                            snapshot: Some(snapshot),
                            catalog_installed,
                            catalog_updates,
                            error: None,
                        };
                    }
                    Err(error) => this.inventory.providers[index].error = Some(error),
                }
                this.refilter(cx);
                if this.batch.active() {
                    this.advance_batch(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn inventory_controls(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.inventory.state(self.provider);
        let needs_attention = state.error.is_some()
            || state
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| !snapshot.fresh() || snapshot.updates.is_err());
        let status = if self.batch.active() && self.inventory.busy {
            format!(
                "Checking {} before continuing the queue…",
                self.provider.display_name()
            )
        } else if self.batch.active() {
            format!(
                "{} · Inventory will refresh after this package.",
                self.provider.display_name()
            )
        } else if self.inventory.busy {
            format!(
                "Checking {}… Cancel stops only this read-only query.",
                self.provider.display_name()
            )
        } else if let Some(error) = &state.error {
            error.clone()
        } else if let Some(snapshot) = &state.snapshot {
            let seconds = snapshot
                .checked_at
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                % 86400;
            let age = relative_age(snapshot.started.elapsed());
            let updates = match &snapshot.updates {
                Ok(list) => format!("Updates: {}", list.packages.len()),
                Err(error) => format!("Updates unavailable: {error}"),
            };
            format!(
                "{} totals · Installed: {} · {updates} · checked {:02}:{:02} UTC ({age}){}",
                self.provider.display_name(),
                snapshot.installed.packages.len(),
                seconds / 3600,
                seconds / 60 % 60,
                if snapshot.fresh() { "" } else { " · STALE" }
            )
        } else {
            "Not checked. Provider scope only; no complete Windows inventory is implied.".into()
        };
        let omitted = state.snapshot.as_ref().map_or(0, |s| {
            s.installed.omitted + s.updates.as_ref().map_or(0, |u| u.omitted)
        });
        div().flex().flex_col().gap_2()
            .child(div().flex().gap_2().items_center()
                .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child("Provider"))
                .children([Provider::Winget, Provider::Chocolatey].into_iter().map(|provider| {
                    control(provider.name(), provider.display_name(), self.provider == provider)
                        .disabled(self.operation_running || self.inventory.busy || self.preferences.saving)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.choose_provider(provider, cx);
                        }))
                }))
                .child(div().flex_1())
                .child(Button::new("refresh-inventory")
                    .icon(UiIcon::Refresh)
                    .loading_icon(UiIcon::Refresh)
                    .when(self.inventory.busy, |button| button.label("Checking…"))
                    .ghost()
                    .loading(self.inventory.busy)
                    .h(px(34.))
                    .flex_shrink_0()
                    .tooltip("Check for updates and refresh installed applications. Does not install software.")
                    .disabled(self.inventory.busy || self.operation_running || self.preferences.saving || self.pending_operation.is_some() || self.cleanup.busy || self.cleanup.plan.is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_inventory(cx))))
                .when(self.inventory.busy && !self.batch.active(), |view| view.child(control("cancel-inventory", "Cancel check", false)
                    .on_click(cx.listener(|this, _, _, _| {
                         this.cancel_inventory();
                    })))))
            .child(div().text_size(px(12.)).text_color(rgb(if needs_attention { ACCENT } else { MUTED })).child(status))
            .when(omitted > 0, |view| view.child(div().text_size(px(11.)).text_color(rgb(ACCENT))
                .child(format!("{omitted} output rows unverified. Missing rows do not mean uninstalled or up to date."))))
    }

    pub(super) fn start_inventory_clock(cx: &mut Context<Self>) {
        cx.spawn(async |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        if this
                            .inventory
                            .providers
                            .iter()
                            .any(|state| state.snapshot.is_some())
                        {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
}
