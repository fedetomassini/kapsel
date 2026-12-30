#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[path = "../../rust/src/brand.rs"]
mod brand;
#[path = "../../rust/src/theme.rs"]
mod theme;
mod ui {
    include!("../../rust/src/ui.rs");
    pub async fn wait_for_inventory(view: &gpui::Entity<CatalogView>, cx: &mut gpui::AsyncApp) {
        for _ in 0..200 {
            if cx.update(|cx| !view.read(cx).inventory.busy) {
                return;
            }
            cx.background_executor()
                .timer(std::time::Duration::from_millis(50))
                .await;
        }
        panic!("Injected startup inventory timed out");
    }
    pub fn show_self_update(
        view: &gpui::Entity<CatalogView>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        view.update(cx, |view, cx| {
            view.open_settings(Page::Updates, window, cx);
            view.start_app_check(cx);
        });
    }
    pub fn self_update_check_step(
        view: &gpui::Entity<CatalogView>,
        step: usize,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> bool {
        view.update(cx, |view, cx| match step {
            0 => {
                view.quick_keys(&gpui::Keystroke::parse("ctrl-,").unwrap(), window, cx);
                assert!(view.settings == Some(Page::General));
                view.quick_keys(&gpui::Keystroke::parse("down").unwrap(), window, cx);
                assert!(view.settings == Some(Page::Appearance));
                for mode in Mode::ALL {
                    for scheme in 0..SCHEMES.len() {
                        let choice = Appearance { scheme, mode };
                        view.change_appearance(choice, window, cx);
                        assert_eq!(view.appearance, choice);
                        assert_eq!(cx.theme().mode.is_dark(), choice.dark(window));
                    }
                }
                view.change_appearance(Appearance::default(), window, cx);
                view.quick_keys(&gpui::Keystroke::parse("left").unwrap(), window, cx);
                assert_eq!(view.appearance.scheme, SCHEMES.len() - 1);
                view.quick_keys(&gpui::Keystroke::parse("right").unwrap(), window, cx);
                assert_eq!(view.appearance, Appearance::default());
                view.quick_keys(&gpui::Keystroke::parse("down").unwrap(), window, cx);
                assert!(view.settings == Some(Page::Catalog));
                view.quick_keys(&gpui::Keystroke::parse("down").unwrap(), window, cx);
                view.quick_keys(&gpui::Keystroke::parse("right").unwrap(), window, cx);
                assert_eq!(view.appearance, Appearance::default());
                view.request_operation(kapsel::packages::Action::Install, window, cx);
                assert!(view.settings == Some(Page::Updates) && view.pending_operation.is_none());
                true
            }
            1 | 3 | 5 => {
                crate::SELF_UPDATE_MODE.store(
                    match step {
                        1 => 0,
                        3 => 1,
                        _ => 2,
                    },
                    std::sync::atomic::Ordering::Relaxed,
                );
                view.start_app_check(cx);
                assert!(view.updates.checking);
                assert!(
                    view.updates.release.is_none(),
                    "Do not leave stale update actions enabled"
                );
                true
            }
            2 => !view.updates.checking && view.updates.release.is_some(),
            4 => {
                !view.updates.checking
                    && view.updates.release.is_none()
                    && view.updates.status.contains("No newer")
            }
            6 => {
                !view.updates.checking
                    && view.updates.release.is_none()
                    && view.updates.status.contains("Simulated offline")
            }
            7 => {
                view.quick_keys(&gpui::Keystroke::parse("escape").unwrap(), window, cx);
                assert!(view.settings.is_none() && !view.operation_running);
                true
            }
            _ => unreachable!(),
        })
    }
    pub fn check_favorites(view: &gpui::Entity<CatalogView>, cx: &mut gpui::App) {
        view.update(cx, |view, cx| {
            let firefox = view
                .applications
                .iter()
                .position(|app| app.key == "firefox")
                .unwrap();
            view.inspect_application(firefox, cx);
            view.favorites_only = true;
            view.refilter(cx);
            assert!(view.visible.is_empty());
            view.toggle_favorite(firefox, cx);
            assert!(view.visible.contains(&firefox));
            assert!(view.preferences.favorites_changed);
            view.preferences.saving = true;
            view.toggle_favorite(firefox, cx);
            assert!(
                view.favorites.contains("firefox"),
                "Must not change the saving snapshot"
            );
            view.preferences.saving = false;
            view.toggle_favorite(firefox, cx);
            assert!(view.visible.is_empty());
            assert!(view.selected_key.is_none());
            view.toggle_favorite(firefox, cx);
            assert_eq!(view.selected_key.as_deref(), Some("firefox"));
            view.favorites_only = false;
            view.refilter(cx);
            let unsupported = view
                .applications
                .iter()
                .position(|app| view.provider_id(app).is_none())
                .unwrap();
            view.set_checked(Some(firefox), true, cx);
            view.set_checked(Some(unsupported), true, cx);
            assert_eq!(view.batch.checked.len(), 2);
            let session = view.preferences.session.as_mut().unwrap();
            session.set_catalog_flag(CatalogFlag::FavoritesFirst, true);
            session.set_catalog_flag(CatalogFlag::HideUnsupported, true);
            view.refilter(cx);
            assert_eq!(view.visible.first(), Some(&firefox));
            assert_eq!(view.selected_row(), Some(0));
            assert_eq!(view.batch.checked, BTreeSet::from([firefox]));
            assert!(!view.visible.contains(&unsupported));
            assert_eq!(
                view.catalog_matches(&CatalogFilter::default()),
                view.visible
            );
            let session = view.preferences.session.as_ref().unwrap();
            session.save(view.provider, None).unwrap();
            assert!(session.favorites.contains("unknown.key"));
        });
    }
    pub fn inventory_check_step(
        view: &gpui::Entity<CatalogView>,
        step: usize,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> bool {
        view.update(cx, |view, cx| {
            let firefox = view
                .applications
                .iter()
                .position(|app| app.key == "firefox")
                .unwrap();
            match step {
                0 => {
                    view.filter.query = "no-such-app-169".into();
                    view.refilter(cx);
                    assert!(view.visible.is_empty() && view.selected_key.is_none());
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    assert!(view.pending_operation.is_none());
                    view.filter.query.clear();
                    view.refilter(cx);
                    assert_ne!(view.selected_key.as_deref(), Some("firefox"));
                    view.inventory.view = inventory::View::Updates;
                    view.refilter(cx);
                    assert_eq!(view.selected_key.as_deref(), Some("firefox"));
                    view.reset_filters(window, cx);
                    assert_eq!(view.selected_key.as_deref(), Some("firefox"));
                    assert!(
                        view.installed_package(&view.applications[firefox])
                            .is_some(),
                        "Startup must detect installed apps without clicking Check for updates"
                    );
                    view.ensure_inventory(cx);
                    assert!(!view.inventory.busy, "Do not repeat a fresh startup scan");
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    assert!(
                        view.pending_operation.is_none(),
                        "Already-detected applications cannot start another installation"
                    );
                    view.refresh_inventory(cx);
                    assert!(view.inventory.busy);
                    assert!(!view.allow_close(cx));
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    assert!(view.pending_operation.is_none());
                    true
                }
                1 => {
                    if view.inventory.busy {
                        return false;
                    }
                    assert!(view.update_candidate(&view.applications[firefox]).is_some());
                    view.inventory.view = inventory::View::Updates;
                    view.refilter(cx);
                    assert!(view.visible.contains(&firefox));
                    view.request_operation(kapsel::packages::Action::Upgrade, window, cx);
                    assert!(view.pending_operation.is_some());
                    view.inventory.invalidate();
                    view.start_operation(window, cx);
                    assert!(
                        !view.operation_running,
                        "Invalidated confirmation must not run a provider"
                    );
                    assert!(view.pending_operation.is_none());
                    crate::INVENTORY_MODE.store(1, std::sync::atomic::Ordering::Relaxed);
                    view.refresh_inventory(cx);
                    true
                }
                2 => {
                    if view.inventory.busy {
                        return false;
                    }
                    assert!(view.update_candidate(&view.applications[firefox]).is_none());
                    assert!(
                        view.inventory_label(&view.applications[firefox])
                            .contains("previous result")
                    );
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    assert!(
                        view.pending_operation.is_none(),
                        "Stale Updates rows cannot become Install targets"
                    );
                    view.inventory.view = inventory::View::All;
                    view.refilter(cx);
                    assert!(!view.can_install(&view.applications[firefox]));
                    view.inventory.view = inventory::View::Updates;
                    view.refilter(cx);
                    view.request_operation(kapsel::packages::Action::Upgrade, window, cx);
                    assert!(view.pending_operation.is_none());
                    view.request_operation(kapsel::packages::Action::Uninstall, window, cx);
                    assert!(
                        view.pending_operation.is_none(),
                        "Failed inventory cannot authorize removal"
                    );
                    crate::INVENTORY_MODE.store(0, std::sync::atomic::Ordering::Relaxed);
                    view.refresh_inventory(cx);
                    true
                }
                3 => {
                    if view.inventory.busy {
                        return false;
                    }
                    assert!(view.update_candidate(&view.applications[firefox]).is_some());
                    view.refresh_inventory(cx);
                    view.cancel_inventory();
                    true
                }
                4 => {
                    if view.inventory.busy {
                        return false;
                    }
                    assert!(view.update_candidate(&view.applications[firefox]).is_none());
                    assert!(view.allow_close(cx));
                    crate::INVENTORY_MODE.store(2, std::sync::atomic::Ordering::Relaxed);
                    view.refresh_inventory(cx);
                    true
                }
                5 | 6 => {
                    if view.inventory.busy {
                        return false;
                    }
                    assert!(view.update_candidate(&view.applications[firefox]).is_none());
                    view.request_operation(kapsel::packages::Action::Upgrade, window, cx);
                    assert!(view.pending_operation.is_none());
                    let expected = if step == 5 {
                        "previous result"
                    } else {
                        "pinned"
                    };
                    assert!(
                        view.inventory_label(&view.applications[firefox])
                            .contains(expected)
                    );
                    view.request_operation(kapsel::packages::Action::Uninstall, window, cx);
                    assert_eq!(
                        view.pending_operation.is_some(),
                        step == 6,
                        "Expired observations must block uninstall; update pins must not"
                    );
                    view.quick_keys(&gpui::Keystroke::parse("escape").unwrap(), window, cx);
                    assert!(view.pending_operation.is_none() && !view.operation_running);
                    crate::INVENTORY_MODE.store(
                        if step == 5 { 3 } else { 4 },
                        std::sync::atomic::Ordering::Relaxed,
                    );
                    view.refresh_inventory(cx);
                    true
                }
                7 => {
                    if view.inventory.busy {
                        return false;
                    }
                    assert!(view.update_candidate(&view.applications[firefox]).is_none());
                    assert!(
                        view.inventory_label(&view.applications[firefox])
                            .contains("updates unknown")
                    );
                    view.inventory.view = inventory::View::Installed;
                    view.refilter(cx);
                    assert!(
                        view.visible.contains(&firefox),
                        "An update-query failure must not discard inventory"
                    );
                    view.request_operation(kapsel::packages::Action::Uninstall, window, cx);
                    assert!(
                        view.pending_operation.is_some(),
                        "Installed evidence survives update-source failure"
                    );
                    view.quick_keys(&gpui::Keystroke::parse("escape").unwrap(), window, cx);
                    view.provider = kapsel::packages::Provider::Chocolatey;
                    assert!(
                        view.update_candidate(&view.applications[firefox]).is_none(),
                        "Do not reuse winget evidence for Chocolatey"
                    );
                    view.request_operation(kapsel::packages::Action::Uninstall, window, cx);
                    assert!(
                        view.pending_operation.is_none(),
                        "Never reuse another provider's evidence"
                    );
                    crate::INVENTORY_MODE.store(0, std::sync::atomic::Ordering::Relaxed);
                    view.ensure_inventory(cx);
                    assert!(
                        view.inventory.busy,
                        "An unchecked provider must scan when selected"
                    );
                    true
                }
                8 => {
                    if view.inventory.busy {
                        return false;
                    }
                    assert!(view.update_candidate(&view.applications[firefox]).is_some());
                    view.provider = kapsel::packages::Provider::Winget;
                    assert!(view.update_candidate(&view.applications[firefox]).is_none());
                    view.ensure_inventory(cx);
                    assert!(
                        !view.inventory.busy,
                        "A fresh provider snapshot can be reused"
                    );
                    assert!(
                        view.installed_package(&view.applications[firefox])
                            .is_some()
                    );
                    view.refresh_inventory(cx);
                    true
                }
                9 => {
                    if view.inventory.busy {
                        return false;
                    }
                    assert!(view.update_candidate(&view.applications[firefox]).is_some());
                    view.request_operation(kapsel::packages::Action::Uninstall, window, cx);
                    assert!(view.pending_operation.is_some());
                    view.inventory.invalidate();
                    view.start_operation(window, cx);
                    assert!(!view.operation_running && view.pending_operation.is_none());
                    assert!(view.update_candidate(&view.applications[firefox]).is_none());
                    assert!(view.allow_close(cx));
                    view.refresh_inventory(cx);
                    true
                }
                10 => {
                    if view.inventory.busy {
                        return false;
                    }
                    crate::PACKAGE_MODE.store(2, std::sync::atomic::Ordering::Relaxed);
                    view.request_operation(kapsel::packages::Action::Uninstall, window, cx);
                    assert!(view.pending_operation.is_some() && !view.operation_running);
                    view.start_operation(window, cx);
                    assert!(view.operation_running && !view.allow_close(cx));
                    let operation = view.activity.operation.as_ref().unwrap();
                    assert_eq!(operation.action, kapsel::packages::Action::Uninstall);
                    assert!(operation.command.starts_with(
                        "winget uninstall --id Mozilla.Firefox --exact --interactive"
                    ));
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    assert!(
                        view.pending_operation.is_none(),
                        "No overlap while uninstalling"
                    );
                    true
                }
                11 => {
                    if view.operation_running || view.inventory.busy {
                        return false;
                    }
                    assert_eq!(
                        view.activity.result.as_ref().unwrap().outcome,
                        kapsel::packages::Outcome::Failed
                    );
                    assert!(
                        view.installed_package(&view.applications[firefox])
                            .is_some()
                    );
                    assert!(
                        view.pending_operation.is_none(),
                        "A failed uninstall must not retry automatically"
                    );
                    crate::PACKAGE_MODE.store(1, std::sync::atomic::Ordering::Relaxed);
                    view.request_operation(kapsel::packages::Action::Uninstall, window, cx);
                    assert!(
                        view.pending_operation.is_some(),
                        "Retry still requires a new confirmation"
                    );
                    view.start_operation(window, cx);
                    true
                }
                12 => {
                    if view.operation_running || view.inventory.busy {
                        return false;
                    }
                    assert_eq!(
                        view.activity.result.as_ref().unwrap().outcome,
                        kapsel::packages::Outcome::Completed
                    );
                    assert!(
                        view.installed_package(&view.applications[firefox])
                            .is_none(),
                        "Refresh must remove a package no longer reported as installed"
                    );
                    view.request_operation(kapsel::packages::Action::Uninstall, window, cx);
                    assert!(view.pending_operation.is_none());
                    assert!(view.allow_close(cx));
                    true
                }
                _ => unreachable!(),
            }
        })
    }
    pub fn retention_check_step(
        view: &gpui::Entity<CatalogView>,
        step: usize,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> bool {
        view.update(cx, |view, cx| {
            match step {
                0 | 3 => {
                    view.activity_open = true;
                    view.review_old_logs(cx);
                    assert!(view.cleanup.busy);
                    assert!(!view.allow_close(cx));
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    assert!(view.pending_operation.is_none());
                    true
                }
                1 | 4 => {
                    !view.cleanup.busy
                        && view
                            .cleanup
                            .plan
                            .as_ref()
                            .is_some_and(|plan| plan.count() == 2)
                }
                2 => {
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    assert!(view.pending_operation.is_none());
                    view.cancel_log_cleanup(cx);
                    // Confirming a cancelled plan must be a no-op.
                    view.confirm_log_cleanup(cx);
                    assert!(!view.cleanup.busy);
                    assert!(view.cleanup.plan.is_none());
                    true
                }
                5 => {
                    view.confirm_log_cleanup(cx);
                    view.confirm_log_cleanup(cx);
                    assert!(view.cleanup.busy);
                    true
                }
                6 => {
                    !view.cleanup.busy
                        && view
                            .cleanup
                            .status
                            .as_ref()
                            .is_some_and(|(text, _)| text.contains("2 deleted"))
                }
                _ => unreachable!(),
            }
        })
    }

    pub fn log_check_step(
        view: &gpui::Entity<CatalogView>,
        step: usize,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> bool {
        view.update(cx, |view, cx| {
            match step {
                0 => {
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    view.start_operation(window, cx);
                    assert!(view.operation_running);
                    true
                }
                1 => !view.operation_running && view.activity.result.is_some(),
                2 => {
                    view.select_activity_tab(activity::ActivityTab::Stdout, cx);
                    true
                }
                3 => {
                    let ready = !view.activity.loading
                        && view
                            .activity
                            .preview
                            .contains("Simulated package operation");
                    if ready {
                        assert!(view.activity.copyable_preview().is_some());
                        assert!(!view.activity.truncated);
                    }
                    ready
                }
                4 => {
                    view.select_activity_tab(activity::ActivityTab::Stderr, cx);
                    true
                }
                5 => {
                    !view.activity.loading
                        && view.activity.preview.is_empty()
                        && view.activity.preview_error.is_none()
                }
                6 => {
                    // Invalidate an outstanding stdout read by returning to Summary immediately.
                    view.select_activity_tab(activity::ActivityTab::Stdout, cx);
                    view.select_activity_tab(activity::ActivityTab::Summary, cx);
                    true
                }
                7 => {
                    view.activity.tab == activity::ActivityTab::Summary
                        && !view.activity.loading
                        && view.activity.preview.is_empty()
                }
                8 | 12 | 16 => {
                    if view.inventory.busy {
                        return false;
                    }
                    if step == 8 {
                        let operation = view.activity.operation.as_ref().unwrap();
                        assert_eq!(operation.provider, kapsel::packages::Provider::Winget);
                        let original_name = operation.name.clone();
                        view.provider = kapsel::packages::Provider::Chocolatey;
                        assert_eq!(
                            view.activity.operation.as_ref().unwrap().provider,
                            kapsel::packages::Provider::Winget
                        );
                        assert_eq!(
                            view.activity.operation.as_ref().unwrap().name,
                            original_name
                        );
                        view.provider = kapsel::packages::Provider::Winget;
                    }
                    crate::PACKAGE_MODE.store(
                        match step {
                            8 => 6,
                            12 => 7,
                            _ => 5,
                        },
                        std::sync::atomic::Ordering::Relaxed,
                    );
                    // A newly started operation must invalidate any outstanding read and its notices.
                    view.select_activity_tab(activity::ActivityTab::Stdout, cx);
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    view.start_operation(window, cx);
                    assert!(view.operation_running);
                    assert!(view.activity.result.is_none());
                    assert!(view.activity.preview.is_empty());
                    assert!(view.activity.preview_error.is_none());
                    assert!(view.activity.copyable_preview().is_none());
                    assert!(!view.activity.truncated);
                    true
                }
                9 | 13 => {
                    if view.operation_running {
                        assert!(
                            view.activity.preview.is_empty(),
                            "An obsolete read replaced the running operation"
                        );
                        return false;
                    }
                    view.activity.result.is_some()
                }
                10 | 14 => {
                    view.select_activity_tab(activity::ActivityTab::Stdout, cx);
                    assert!(
                        view.activity.copyable_preview().is_none(),
                        "Do not copy stale output while loading"
                    );
                    true
                }
                11 => {
                    if view.activity.loading {
                        return false;
                    }
                    assert!(view.activity.truncated);
                    let overflow = view.activity.scroll.max_offset();
                    // The asynchronous read can finish after the previous layout.
                    // Require both scroll ranges on a subsequent frame.
                    if !(f32::from(overflow.x) > 0. && f32::from(overflow.y) > 0.) {
                        return false;
                    }
                    assert_eq!(view.activity.preview.len(), kapsel::logs::PREVIEW_LIMIT);
                    assert!(view.activity.preview.ends_with("Final simulated output"));
                    assert!(
                        view.activity
                            .copyable_preview()
                            .unwrap()
                            .ends_with("Final simulated output")
                    );
                    assert!(
                        std::fs::metadata(&view.activity.result.as_ref().unwrap().stdout)
                            .unwrap()
                            .len()
                            > kapsel::logs::PREVIEW_LIMIT as u64
                    );
                    true
                }
                15 => {
                    if view.activity.loading {
                        return false;
                    }
                    assert!(view.activity.preview_error.is_some());
                    assert!(view.activity.preview.is_empty());
                    assert!(
                        view.activity.copyable_preview().is_none(),
                        "Never copy a read error as log output"
                    );
                    true
                }
                17 => {
                    if view.operation_running || view.inventory.busy {
                        return false;
                    }
                    assert!(
                        view.activity
                            .error
                            .as_ref()
                            .unwrap()
                            .contains("Simulated provider launch failure")
                    );
                    assert!(view.activity.result.is_none());
                    assert!(view.activity.copyable_preview().is_none());
                    assert!(view.allow_close(cx));
                    true
                }
                18 => {
                    if view.inventory.busy {
                        return false;
                    }
                    crate::PACKAGE_MODE.store(8, std::sync::atomic::Ordering::Relaxed);
                    crate::STREAM_PHASE.store(0, std::sync::atomic::Ordering::Release);
                    crate::STREAM_WRITTEN.store(0, std::sync::atomic::Ordering::Release);
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    view.start_operation(window, cx);
                    assert!(view.operation_running);
                    true
                }
                19 => {
                    if view.activity.logs.is_none() {
                        return false;
                    }
                    assert!(view.operation_running && view.activity.result.is_none());
                    assert!(
                        !view.allow_close(cx),
                        "Live preview must not unlock provider guards"
                    );
                    view.select_activity_tab(activity::ActivityTab::Stdout, cx);
                    true
                }
                20 => {
                    if view.activity.loading || !view.activity.preview.contains("Live first") {
                        return false;
                    }
                    assert!(view.operation_running && view.activity.copyable_preview().is_some());
                    view.activity.paused = true;
                    crate::STREAM_PHASE.store(1, std::sync::atomic::Ordering::Release);
                    true
                }
                21 => {
                    if crate::STREAM_WRITTEN.load(std::sync::atomic::Ordering::Acquire) < 1
                        || view.activity.reading
                    {
                        return false;
                    }
                    assert_eq!(
                        view.activity.preview, "Live first\n",
                        "Pause must freeze preview only"
                    );
                    assert!(view.operation_running, "Pause must not stop the provider");
                    view.select_activity_tab(activity::ActivityTab::Stderr, cx);
                    true
                }
                22 => {
                    if view.activity.loading {
                        return false;
                    }
                    assert!(view.activity.preview.contains("Live diagnostics"));
                    assert!(view.operation_running && view.activity.result.is_none());
                    // Manual tab changes read a snapshot even while automatic refresh is paused.
                    view.select_activity_tab(activity::ActivityTab::Stdout, cx);
                    view.activity.paused = false;
                    true
                }
                23 => {
                    if view.activity.loading {
                        return false;
                    }
                    assert!(view.activity.truncated);
                    assert!(view.activity.preview.ends_with("Live second\n"));
                    assert!(view.activity.copyable_preview().is_some());
                    view.activity_open = false;
                    crate::STREAM_PHASE.store(2, std::sync::atomic::Ordering::Release);
                    true
                }
                24 => {
                    if crate::STREAM_WRITTEN.load(std::sync::atomic::Ordering::Acquire) < 2
                        || view.activity.reading
                    {
                        return false;
                    }
                    assert!(
                        view.activity.preview.ends_with("Live second\n"),
                        "Hidden Activity must not poll"
                    );
                    view.activity_open = true;
                    cx.notify();
                    true
                }
                25 => {
                    if !view.activity.preview.ends_with("Live third\n") {
                        return false;
                    }
                    assert!(view.operation_running);
                    view.activity.paused = true;
                    true
                }
                26 => {
                    // Simulate inspection after the latest snapshot has actually been painted.
                    view.activity
                        .scroll
                        .set_offset(gpui::point(gpui::px(0.), gpui::px(-30.)));
                    crate::STREAM_PHASE.store(3, std::sync::atomic::Ordering::Release);
                    true
                }
                27 => {
                    if view.operation_running || view.activity.loading || view.activity.reading {
                        return false;
                    }
                    assert!(
                        view.activity.preview.ends_with("Live final\n"),
                        "Completion must refresh even a paused preview"
                    );
                    assert_eq!(
                        view.activity.result.as_ref().unwrap().outcome,
                        kapsel::packages::Outcome::Completed
                    );
                    assert_eq!(
                        view.activity.scroll.offset().y,
                        gpui::px(-30.),
                        "The final snapshot must preserve the user's inspection position"
                    );
                    true
                }
                28 => {
                    if view.inventory.busy {
                        return false;
                    }
                    crate::PACKAGE_MODE.store(9, std::sync::atomic::Ordering::Relaxed);
                    view.request_operation(kapsel::packages::Action::Install, window, cx);
                    view.start_operation(window, cx);
                    true
                }
                29 => {
                    if view.operation_running || view.activity.logs.is_none() {
                        return false;
                    }
                    assert!(view.activity.error.is_some() && view.activity.result.is_none());
                    view.select_activity_tab(activity::ActivityTab::Stdout, cx);
                    true
                }
                30 => {
                    if view.activity.loading {
                        return false;
                    }
                    assert!(
                        view.activity
                            .preview
                            .contains("Simulated package operation")
                    );
                    assert!(
                        view.activity.copyable_preview().is_some(),
                        "Keep created logs readable after launch failure"
                    );
                    true
                }
                _ => unreachable!(),
            }
        })
    }

    pub fn verify_search(
        view: &gpui::Entity<CatalogView>,
        window: &gpui::Window,
        cx: &gpui::App,
        open: bool,
        workspace: &str,
        quick: &str,
        focus_quick: bool,
    ) -> Result<(), String> {
        let view = view.read(cx);
        let focus = if focus_quick {
            &view.quick_input
        } else {
            &view.search
        };
        if view.quick_open != open
            || view.search.read(cx).value().as_str() != workspace
            || view.quick_input.read(cx).value().as_str() != quick
            || !focus.focus_handle(cx).is_focused(window)
        {
            return Err(format!(
                "Shortcut regression: modal={}, workspace={:?}, quick={:?}, focused={:?}, wanted={:?}, expected modal={open}, workspace={workspace:?}, quick={quick:?}, focus_quick={focus_quick}",
                view.quick_open,
                view.search.read(cx).value(),
                view.quick_input.read(cx).value(),
                window.focused(cx),
                focus.focus_handle(cx)
            ));
        }
        Ok(())
    }
}

use gpui::{AppContext, TitlebarOptions, WindowOptions, px, size};
use kapsel::{
    catalog::{BUNDLED_CATALOG, parse_catalog},
    packages::{Outcome, PackageCommand, ProcessResult},
};

static INVENTORY_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static PACKAGE_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static STREAM_PHASE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static STREAM_WRITTEN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static SELF_UPDATE_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

fn simulate_self_update() -> Result<Option<kapsel::self_update::Release>, String> {
    std::thread::sleep(std::time::Duration::from_millis(200));
    match SELF_UPDATE_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Ok(None),
        2 => Err("Simulated offline: no update conclusion can be made.".into()),
        _ => Ok(Some(kapsel::self_update::Release {
            version: "2.0.0".into(),
            notes: "Simulated Kapsel release.\n\nNo network or real package providers used.".into(),
            asset_url: "https://github.com/fedetomassini/kapsel/releases/download/v2.0.0/kapsel-2.0.0-windows-x64-msvc-portable.zip".into(),
            sha256: "a".repeat(64), size: 10 * 1024 * 1024,
        })),
    }
}

fn simulate_inventory(
    provider: kapsel::packages::Provider,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<kapsel::inventory::Snapshot, String> {
    use kapsel::inventory::{Snapshot, parse_chocolatey};
    for _ in 0..5 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Query cancelled.".into());
        }
    }
    if INVENTORY_MODE.load(std::sync::atomic::Ordering::Relaxed) == 1 {
        return Err("Simulated offline provider. Previous results must not enable updates.".into());
    }
    let id = if provider == kapsel::packages::Provider::Winget {
        "Mozilla.Firefox"
    } else {
        "firefox"
    };
    let mode = INVENTORY_MODE.load(std::sync::atomic::Ordering::Relaxed);
    let installed = if mode == 5 {
        String::new()
    } else {
        format!("{id}|130.0\n")
    };
    Ok(Snapshot {
        installed: parse_chocolatey(&installed, false)?,
        updates: if mode == 4 {
            Err("Simulated update-source failure".into())
        } else {
            Ok(parse_chocolatey(
                &format!("{id}|130.0|131.0|{}\n", mode == 3),
                true,
            )?)
        },
        checked_at: if mode == 2 {
            std::time::SystemTime::now() - kapsel::inventory::FRESH_FOR
        } else {
            std::time::SystemTime::now()
        },
        started: if mode == 2 {
            std::time::Instant::now() - kapsel::inventory::FRESH_FOR
        } else {
            std::time::Instant::now()
        },
    })
}

fn simulate(
    command: &PackageCommand,
    report_logs: &dyn Fn(kapsel::packages::ProcessLogs),
) -> Result<ProcessResult, String> {
    println!("SIMULATED_PACKAGE_STARTED");
    let mode = PACKAGE_MODE.load(std::sync::atomic::Ordering::Relaxed);
    if !matches!(mode, 8 | 10) {
        std::thread::sleep(std::time::Duration::from_secs(4));
    }
    let path = std::env::var_os("KAPSEL_DATA_DIRECTORY")
        .map(std::path::PathBuf::from)
        .ok_or("Fixture requires an isolated KAPSEL_DATA_DIRECTORY.")?;
    if !path.is_absolute() {
        return Err("Fixture requires an absolute data directory.".into());
    }
    if mode == 5 {
        return Err("Simulated provider launch failure; no software changed.".into());
    }
    let stdout = path.join(if mode == 7 {
        "missing.stdout.log"
    } else {
        "simulated.stdout.log"
    });
    let stderr = path.join("simulated.stderr.log");
    if mode != 7 {
        let text = if mode == 6 {
            format!(
                "Long simulated output\n{}\n{}\n{}\nFinal simulated output",
                "column ".repeat(300),
                "line: simulated output, no software changed.\n".repeat(1800),
                "column ".repeat(300),
            )
        } else if matches!(mode, 8 | 10) {
            "Live first\n".into()
        } else {
            "Simulated package operation; no software changed.".into()
        };
        std::fs::write(&stdout, text).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        &stderr,
        if mode == 2 {
            "Simulated provider failure. Check output before retrying."
        } else if mode == 6 {
            "Informational diagnostics; this stream does not determine the outcome."
        } else {
            ""
        },
    )
    .map_err(|e| e.to_string())?;
    report_logs(kapsel::packages::ProcessLogs {
        stdout: stdout.clone(),
        stderr: stderr.clone(),
    });
    if mode == 9 {
        return Err("Simulated launch failure after creating logs.".into());
    }
    if mode == 8 {
        use std::io::Write;
        for phase in 1..=3 {
            let started = std::time::Instant::now();
            while STREAM_PHASE.load(std::sync::atomic::Ordering::Acquire) < phase {
                if started.elapsed().as_secs() > 20 {
                    return Err("Live-output fixture phase timed out.".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let text = match phase {
                1 => format!("{}\nLive second\n", "growing output\n".repeat(6000)),
                2 => "Live third\n".into(),
                _ => "Live final\n".into(),
            };
            std::fs::OpenOptions::new()
                .append(true)
                .open(&stdout)
                .and_then(|mut file| file.write_all(text.as_bytes()))
                .map_err(|e| e.to_string())?;
            if phase == 1 {
                std::fs::write(
                    &stderr,
                    "Live diagnostics; informational, not an exit status.",
                )
                .map_err(|e| e.to_string())?;
            }
            STREAM_WRITTEN.store(phase, std::sync::atomic::Ordering::Release);
        }
    }
    if mode == 10 {
        use std::io::Write;
        for step in 1..=12 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            std::fs::OpenOptions::new()
                .append(true)
                .open(&stdout)
                .and_then(|mut file| {
                    writeln!(
                        file,
                        "Live simulated output {step}/12; no software changed."
                    )
                })
                .map_err(|e| e.to_string())?;
            std::fs::write(
                &stderr,
                format!(
                    "Informational diagnostic snapshot {step}; outcome comes from the exit code."
                ),
            )
            .map_err(|e| e.to_string())?;
        }
    }
    let (outcome, exit_code) = match mode {
        1 | 6 | 7 | 8 | 10 => (Outcome::Completed, 0),
        2 => (Outcome::Failed, 1),
        3 => (Outcome::Unchanged, -1978335189),
        4 => (Outcome::AlreadyInstalled, -1978335135),
        _ => (Outcome::RestartRequired, 3010),
    };
    if command.action == kapsel::packages::Action::Uninstall && outcome == Outcome::Completed {
        INVENTORY_MODE.store(5, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(ProcessResult {
        outcome,
        exit_code,
        stdout,
        stderr,
    })
}

fn request_test_frame(window: &mut gpui::Window) {
    window.refresh();
    // Windows does not schedule paints reliably for hidden windows. Queue the
    // normal GPUI paint handler after the current window borrow is released.
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[link(name = "user32")]
        unsafe extern "system" {
            fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
        }
        const WM_PAINT: u32 = 0x000f;
        let RawWindowHandle::Win32(handle) =
            HasWindowHandle::window_handle(window).unwrap().as_raw()
        else {
            unreachable!()
        };
        // SAFETY: the handle belongs to this live fixture window; WM_PAINT takes no pointers.
        assert_ne!(
            unsafe { PostMessageW(handle.hwnd.get(), WM_PAINT, 0, 0) },
            0
        );
    }
}

async fn wait_for_frame(window: gpui::WindowHandle<gpui_component::Root>, cx: &mut gpui::AsyncApp) {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    static FRAME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let frame = FRAME.fetch_add(1, Ordering::Relaxed) + 1;
    let ready = Arc::new(AtomicBool::new(false));
    let signal = ready.clone();
    cx.update_window(window.into(), |_, window, _| {
        window.on_next_frame(move |_, _| signal.store(true, Ordering::Release));
        request_test_frame(window);
    })
    .unwrap();
    for tick in 1..=300 {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(10))
            .await;
        if ready.load(Ordering::Acquire) {
            return;
        }
        // Retry the redraw without registering more callbacks or accepting a missing frame.
        if tick % 50 == 0 && tick < 300 {
            cx.update_window(window.into(), |_, window, _| request_test_frame(window))
                .unwrap();
        }
    }
    let scenario = std::env::args()
        .find(|arg| arg.starts_with("--check-"))
        .unwrap_or_default();
    let state = cx.update_window(window.into(), |_, window, _| {
        (
            window.is_window_active(),
            window.viewport_size(),
            window.scale_factor(),
        )
    });
    eprintln!(
        "{scenario}: timed out waiting for frame {frame}; (active, viewport, scale) = {state:?}"
    );
    std::process::exit(1);
}

fn check_logo_rasterization() {
    use gpui::{AssetSource, ImageAssetLoader, Resource};

    async fn load(cx: &gpui::AsyncApp, source: &Resource) -> std::sync::Arc<gpui::RenderImage> {
        let started = std::time::Instant::now();
        loop {
            if let Some(result) = cx.update(|cx| cx.fetch_asset::<ImageAssetLoader>(source)) {
                return result.unwrap();
            }
            assert!(started.elapsed().as_secs() < 10, "Asset load timed out");
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1))
                .await;
        }
    }

    gpui_platform::application()
        .with_assets(brand::Branding)
        .run(|cx| {
            cx.spawn(async |cx| {
                let paths = brand::Branding.list("").unwrap();
                let mut checked = 0;
                for path in paths {
                    let (directory, file) = path.rsplit_once('/').unwrap();
                    if directory == "icons" {
                        let source = Resource::Embedded(path.clone());
                        let image = load(cx, &source).await;
                        assert_eq!((image.size(0).width.0, image.size(0).height.0), (48, 48));
                        assert!(
                            image
                                .as_bytes(0)
                                .unwrap()
                                .as_chunks::<4>()
                                .0
                                .iter()
                                .any(|pixel| pixel[3] > 0),
                            "Empty UI icon: {path}"
                        );
                        checked += 1;
                        continue;
                    }
                    let sizes: &[f32] = if directory == "branding" {
                        &[24., 34.]
                    } else {
                        &[28., 32., 48.]
                    };
                    for size in sizes {
                        for scale in [1_f32, 1.1, 1.25, 1.5, 1.75, 2., 3.] {
                            let pixels = (size * scale).ceil() as i32;
                            let path = format!("{directory}/{pixels}/{file}");
                            let source = Resource::Embedded(path.clone().into());
                            let image = load(cx, &source).await;
                            let actual = image.size(0);
                            assert_eq!(
                                (actual.width.0, actual.height.0),
                                (pixels, pixels),
                                "Wrong device-pixel resolution: {path}"
                            );
                            assert!(
                                image
                                    .as_bytes(0)
                                    .unwrap()
                                    .as_chunks::<4>()
                                    .0
                                    .iter()
                                    .any(|pixel| pixel[3] > 0),
                                "Empty raster: {path}"
                            );
                            if directory == "branding" {
                                let pixels = image.as_bytes(0).unwrap().as_chunks::<4>().0;
                                assert!(
                                    pixels.iter().all(|p| p[..3] == [255; 3]),
                                    "Darkened white logo edges: {path}"
                                );
                                assert!(pixels.iter().any(|p| p[3] > 0 && p[3] < 255));
                            }
                            let cached = cx
                                .update(|cx| cx.fetch_asset::<ImageAssetLoader>(&source))
                                .unwrap_or_else(|| panic!("Raster cache miss: {path}"))
                                .unwrap();
                            assert!(std::sync::Arc::ptr_eq(&image, &cached));
                            checked += 1;
                        }
                    }
                }
                println!("LOGO_RASTER_CHECKS_PASSED: {checked} size/DPI cases");
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}

fn main() {
    let favorites_path = if std::env::args().any(|arg| arg == "--check-favorites") {
        let base = std::env::var_os("KAPSEL_DATA_DIRECTORY")
            .map(std::path::PathBuf::from)
            .expect("Set an isolated KAPSEL_DATA_DIRECTORY");
        assert!(base.is_absolute());
        let root = base.join(format!("favorites-check-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("preferences.json");
        std::fs::write(
            &path,
            br#"{"FavoriteKeys":["Unknown.Key"],"Extra":{"keep":true}}"#,
        )
        .unwrap();
        Some(path)
    } else {
        None
    };
    for argument in std::env::args().skip(1) {
        if let Some(scenario) = argument.strip_prefix("--self-update-scenario=") {
            SELF_UPDATE_MODE.store(
                match scenario {
                    "available" => 0,
                    "current" => 1,
                    "offline" => 2,
                    _ => panic!("Unknown simulated self-update scenario"),
                },
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        if let Some(scenario) = argument.strip_prefix("--activity-scenario=") {
            let mode = match scenario {
                "restart" => 0,
                "completed" => 1,
                "failed" => 2,
                "unchanged" => 3,
                "already-installed" => 4,
                "runner-error" => 5,
                "long-output" => 6,
                "missing-log" => 7,
                "live" => 10,
                _ => panic!("Unknown simulated activity scenario"),
            };
            PACKAGE_MODE.store(mode, std::sync::atomic::Ordering::Relaxed);
        }
        if let Some(scenario) = argument.strip_prefix("--inventory-scenario=") {
            let mode = match scenario {
                "fresh" => 0,
                "offline" => 1,
                "stale" => 2,
                "pinned" => 3,
                "updates-error" => 4,
                _ => panic!("Unknown simulated inventory scenario"),
            };
            INVENTORY_MODE.store(mode, std::sync::atomic::Ordering::Relaxed);
        }
    }
    if std::env::args().any(|arg| arg == "--check-icons") {
        check_logo_rasterization();
        return;
    }
    let cleanup_root = if std::env::args().any(|arg| arg == "--check-retention") {
        let base = std::env::var_os("KAPSEL_DATA_DIRECTORY")
            .map(std::path::PathBuf::from)
            .expect("Set an isolated KAPSEL_DATA_DIRECTORY");
        let root = base.join(format!(
            "retention-check-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        for name in [
            "rust-1-1.stdout.log",
            "kapsel-2-1-winget-install-Example.App.stderr.log",
        ] {
            let path = root.join(name);
            std::fs::write(&path, b"old fixture").unwrap();
            std::fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_times(std::fs::FileTimes::new().set_modified(
                    std::time::SystemTime::now()
                        - std::time::Duration::from_secs(40 * 24 * 60 * 60),
                ))
                .unwrap();
        }
        std::fs::write(root.join("unrelated.log"), b"keep").unwrap();
        Some(root)
    } else {
        None
    };
    let application = gpui_platform::application().with_assets(brand::Branding);
    application.run(move |cx| {
        gpui_component::init(cx);
        theme::init(cx);
        ui::bind_keys(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let view_slot = std::rc::Rc::new(std::cell::OnceCell::new());
        let slot = view_slot.clone();
        let initial_favorites = favorites_path.clone();
        let log_root = cleanup_root.clone();
        let automated = cfg!(windows) && std::env::args().any(|arg| arg.starts_with("--check-"));
        let test_window = cx.open_window(
            WindowOptions {
                focus: !automated,
                show: !automated,
                window_min_size: Some(size(
                    px(kapsel::preferences::MIN_WIDTH as f32),
                    px(kapsel::preferences::MIN_HEIGHT as f32),
                )),
                titlebar: Some(TitlebarOptions {
                    title: Some("Kapsel".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| {
                let view = cx.new(|cx| {
                    ui::CatalogView::new(
                        parse_catalog(BUNDLED_CATALOG).unwrap(),
                        initial_favorites
                            .as_ref()
                            .map(|path| kapsel::preferences::load(path).map(Some))
                            .unwrap_or(Ok(None)),
                        log_root
                            .clone()
                            .or_else(|| {
                                std::env::var_os("KAPSEL_DATA_DIRECTORY")
                                    .map(std::path::PathBuf::from)
                            })
                            .ok_or("Fixture requires an isolated log directory.".into()),
                        ui::Runners {
                            packages: simulate,
                            inventory: simulate_inventory,
                            self_update: std::env::args()
                                .any(|arg| {
                                    arg == "--check-self-update"
                                        || arg.starts_with("--self-update-scenario=")
                                })
                                .then_some(simulate_self_update),
                        },
                        window,
                        cx,
                    )
                });
                let weak = view.downgrade();
                assert!(slot.set(view.clone()).is_ok());
                window.on_window_should_close(cx, move |_, cx| {
                    weak.update(cx, |view, cx| view.allow_close(cx))
                        .unwrap_or(true)
                });
                let root = cx.new(|cx| gpui_component::Root::new(view, window, cx));
                window.on_next_frame(|_, _| {
                    if let Some(path) = std::env::var_os("KAPSEL_DATA_DIRECTORY") {
                        std::fs::write(std::path::PathBuf::from(path).join("ui-ready"), b"ready")
                            .unwrap();
                    }
                });
                root
            },
        );
        cx.spawn(async move |cx| {
            let test_window = test_window.await.unwrap();
            let test_view = view_slot.get().cloned();
            cx.update(move |cx| {
                if let Some(path) = favorites_path {
                    let view = test_view.unwrap();
                    cx.spawn(async move |cx| {
                        wait_for_frame(test_window, cx).await;
                        ui::wait_for_inventory(&view, cx).await;
                        cx.update(|cx| ui::check_favorites(&view, cx));
                        let restarted = kapsel::preferences::load(&path).unwrap();
                        assert!(restarted.favorites.contains("firefox"));
                        assert!(restarted.favorites.contains("unknown.key"));
                        let saved: serde_json::Value =
                            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
                        assert_eq!(saved["Extra"]["keep"], true);
                        println!("FAVORITES_CHECKS_PASSED");
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                } else if std::env::args().any(|arg| arg == "--check-inventory") {
                    let view = test_view.unwrap();
                    cx.spawn(async move |cx| {
                        wait_for_frame(test_window, cx).await;
                        ui::wait_for_inventory(&view, cx).await;
                        for step in 0..13 {
                            let started = std::time::Instant::now();
                            loop {
                                let ready = cx
                                    .update_window(test_window.into(), |_, window, cx| {
                                        ui::inventory_check_step(&view, step, window, cx)
                                    })
                                    .unwrap();
                                if ready {
                                    break;
                                }
                                assert!(
                                    started.elapsed().as_secs() < 10,
                                    "Inventory step {step} timed out"
                                );
                                cx.background_executor()
                                    .timer(std::time::Duration::from_millis(50))
                                    .await;
                            }
                            wait_for_frame(test_window, cx).await;
                        }
                        println!("INVENTORY_CHECKS_PASSED");
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                } else if let Some(root) = cleanup_root.clone() {
                    let view = test_view.unwrap();
                    cx.spawn(async move |cx| {
                        wait_for_frame(test_window, cx).await;
                        ui::wait_for_inventory(&view, cx).await;
                        for step in 0..7 {
                            let started = std::time::Instant::now();
                            loop {
                                let ready = cx
                                    .update_window(test_window.into(), |_, window, cx| {
                                        ui::retention_check_step(&view, step, window, cx)
                                    })
                                    .unwrap();
                                if ready {
                                    break;
                                }
                                assert!(
                                    started.elapsed().as_secs() < 10,
                                    "Cleanup check timed out at step {step}"
                                );
                                cx.background_executor()
                                    .timer(std::time::Duration::from_millis(50))
                                    .await;
                            }
                            if step == 2 {
                                assert!(root.join("rust-1-1.stdout.log").exists());
                                assert!(
                                    root.join("kapsel-2-1-winget-install-Example.App.stderr.log")
                                        .exists()
                                );
                            }
                            wait_for_frame(test_window, cx).await;
                        }
                        assert!(!root.join("rust-1-1.stdout.log").exists());
                        assert!(
                            !root
                                .join("kapsel-2-1-winget-install-Example.App.stderr.log")
                                .exists()
                        );
                        assert_eq!(std::fs::read(root.join("unrelated.log")).unwrap(), b"keep");
                        std::fs::remove_file(root.join("unrelated.log")).unwrap();
                        std::fs::remove_dir(root).unwrap();
                        println!("LOG_RETENTION_CHECKS_PASSED");
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                } else if std::env::args().any(|arg| arg == "--check-shortcuts") {
                    let view = test_view.unwrap();
                    cx.spawn(async move |cx| {
                        wait_for_frame(test_window, cx).await;
                        ui::wait_for_inventory(&view, cx).await;
                        let steps = [
                            ("ctrl-f", false, "", "", false),
                            ("text:7zip", false, "7zip", "", false),
                            ("ctrl-k", true, "7zip", "", true),
                            ("text:firefox", true, "7zip", "firefox", true),
                            ("ctrl-f", true, "7zip", "firefox", true),
                            ("ctrl-l", true, "7zip", "firefox", true),
                            ("ctrl-k", false, "7zip", "firefox", false),
                            ("ctrl-f", false, "7zip", "firefox", false),
                            ("ctrl-k", true, "7zip", "", true),
                            ("escape", false, "7zip", "", false),
                        ];
                        for (keys, open, workspace, quick, focus_quick) in steps {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(150))
                                .await;
                            let keys: Vec<&'static str> = keys.strip_prefix("text:").map_or_else(
                                || vec![keys],
                                |text| {
                                    text.char_indices()
                                        .map(|(i, c)| &text[i..i + c.len_utf8()])
                                        .collect()
                                },
                            );
                            for key in keys {
                                cx.update_window(test_window.into(), |_, window, cx| {
                                    window.dispatch_keystroke(
                                        gpui::Keystroke::parse(key).unwrap(),
                                        cx,
                                    );
                                })
                                .unwrap();
                                wait_for_frame(test_window, cx).await;
                            }
                            cx.update_window(test_window.into(), |_, window, cx| {
                                if let Err(error) = ui::verify_search(
                                    &view,
                                    window,
                                    cx,
                                    open,
                                    workspace,
                                    quick,
                                    focus_quick,
                                ) {
                                    eprintln!("{error}");
                                    std::process::exit(1);
                                }
                            })
                            .unwrap();
                        }
                        println!("SHORTCUT_CHECKS_PASSED");
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                } else if std::env::args().any(|arg| arg.starts_with("--self-update-scenario=")) {
                    let view = test_view.unwrap();
                    cx.spawn(async move |cx| {
                        wait_for_frame(test_window, cx).await;
                        ui::wait_for_inventory(&view, cx).await;
                        cx.update_window(test_window.into(), |_, window, cx| {
                            ui::show_self_update(&view, window, cx)
                        })
                        .unwrap();
                    })
                    .detach();
                } else if std::env::args().any(|arg| arg == "--check-self-update") {
                    let view = test_view.unwrap();
                    cx.spawn(async move |cx| {
                        wait_for_frame(test_window, cx).await;
                        ui::wait_for_inventory(&view, cx).await;
                        for step in 0..8 {
                            let started = std::time::Instant::now();
                            loop {
                                let ready = cx
                                    .update_window(test_window.into(), |_, window, cx| {
                                        ui::self_update_check_step(&view, step, window, cx)
                                    })
                                    .unwrap();
                                if ready {
                                    break;
                                }
                                assert!(
                                    started.elapsed().as_secs() < 10,
                                    "Self-update UI step {step} timed out"
                                );
                                cx.background_executor()
                                    .timer(std::time::Duration::from_millis(50))
                                    .await;
                            }
                            wait_for_frame(test_window, cx).await;
                        }
                        println!("SELF_UPDATE_UI_CHECKS_PASSED");
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                } else if std::env::args().any(|arg| arg == "--check-logs") {
                    let view = test_view.unwrap();
                    cx.spawn(async move |cx| {
                        wait_for_frame(test_window, cx).await;
                        ui::wait_for_inventory(&view, cx).await;
                        for step in 0..31 {
                            let started = std::time::Instant::now();
                            loop {
                                let ready = cx
                                    .update_window(test_window.into(), |_, window, cx| {
                                        ui::log_check_step(&view, step, window, cx)
                                    })
                                    .unwrap();
                                if ready {
                                    break;
                                }
                                if started.elapsed().as_secs() >= 10 {
                                    eprintln!("Log preview check timed out at step {step}");
                                    std::process::exit(1);
                                }
                                wait_for_frame(test_window, cx).await;
                                cx.background_executor()
                                    .timer(std::time::Duration::from_millis(50))
                                    .await;
                            }
                            wait_for_frame(test_window, cx).await;
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(100))
                                .await;
                        }
                        println!("LOG_PREVIEW_CHECKS_PASSED");
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                }
                if !automated {
                    cx.activate(true);
                }
            });
        })
        .detach();
    });
}
