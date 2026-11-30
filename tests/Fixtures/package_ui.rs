#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[path = "../../rust/src/brand.rs"]
mod brand;
#[path = "../../rust/src/theme.rs"]
mod theme;
mod ui {
    include!("../../rust/src/ui.rs");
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
                            .is_some_and(|text| text.contains("2 deleted"))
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
                    view.select_activity_tab(operations::ActivityTab::Stdout, cx);
                    true
                }
                3 => {
                    !view.activity.loading
                        && view
                            .activity
                            .preview
                            .contains("Simulated package operation")
                }
                4 => {
                    view.select_activity_tab(operations::ActivityTab::Stderr, cx);
                    true
                }
                5 => !view.activity.loading && view.activity.preview == "This log is empty.",
                6 => {
                    // Invalidate an outstanding stdout read by returning to Summary immediately.
                    view.select_activity_tab(operations::ActivityTab::Stdout, cx);
                    view.select_activity_tab(operations::ActivityTab::Summary, cx);
                    true
                }
                7 => {
                    view.activity.tab == operations::ActivityTab::Summary
                        && !view.activity.loading
                        && view.activity.preview.is_empty()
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

use gpui::{AppContext, Application, TitlebarOptions, WindowOptions, px, size};
use kapsel::{
    catalog::{BUNDLED_CATALOG, parse_catalog},
    packages::{Outcome, PackageCommand, ProcessResult},
};

fn simulate(_command: &PackageCommand) -> Result<ProcessResult, String> {
    println!("SIMULATED_PACKAGE_STARTED");
    std::thread::sleep(std::time::Duration::from_secs(4));
    let path = std::env::var_os("KAPSEL_DATA_DIRECTORY")
        .map(std::path::PathBuf::from)
        .ok_or("Fixture requires an isolated KAPSEL_DATA_DIRECTORY.")?;
    let stdout = path.join("simulated.stdout.log");
    let stderr = path.join("simulated.stderr.log");
    std::fs::write(&stdout, "Simulated package operation; no software changed.")
        .map_err(|e| e.to_string())?;
    std::fs::write(&stderr, "").map_err(|e| e.to_string())?;
    Ok(ProcessResult {
        outcome: Outcome::RestartRequired,
        exit_code: 3010,
        stdout,
        stderr,
    })
}

async fn wait_for_frame(window: gpui::WindowHandle<gpui_component::Root>, cx: &mut gpui::AsyncApp) {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let ready = Arc::new(AtomicBool::new(false));
    let signal = ready.clone();
    cx.update_window(window.into(), |_, window, _| {
        window.on_next_frame(move |_, _| signal.store(true, Ordering::Release));
        window.refresh();
    })
    .unwrap();
    for _ in 0..300 {
        gpui::Timer::after(std::time::Duration::from_millis(10)).await;
        if ready.load(Ordering::Acquire) {
            return;
        }
    }
    eprintln!("Timed out waiting for a rendered frame.");
    std::process::exit(1);
}

fn check_logo_rasterization() {
    use gpui::{AssetSource, ImageAssetLoader, Resource};

    Application::new().with_assets(brand::Branding).run(|cx| {
        cx.spawn(async |cx| {
            let paths = brand::Branding.list("").unwrap();
            let mut checked = 0;
            for path in paths {
                let (directory, file) = path.rsplit_once('/').unwrap();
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
                        let (load, _) = cx
                            .update(|cx| cx.fetch_asset::<ImageAssetLoader>(&source))
                            .unwrap();
                        let image = load.await.unwrap_or_else(|error| panic!("{path}: {error}"));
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
                        let (cached, first) = cx
                            .update(|cx| cx.fetch_asset::<ImageAssetLoader>(&source))
                            .unwrap();
                        assert!(!first, "Raster cache miss: {path}");
                        assert!(std::sync::Arc::ptr_eq(&image, &cached.await.unwrap()));
                        checked += 1;
                    }
                }
            }
            println!("LOGO_RASTER_CHECKS_PASSED: {checked} size/DPI cases");
            cx.update(|cx| cx.quit()).unwrap();
        })
        .detach();
    });
}

fn main() {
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
        for name in ["rust-1-1.stdout.log", "rust-1-2.stderr.log"] {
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
    let application = Application::new().with_assets(brand::Branding);
    application.run(move |cx| {
        gpui_component::init(cx);
        theme::init(cx);
        ui::bind_keys(cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let mut test_view = None;
        let test_window = cx
            .open_window(
                WindowOptions {
                    window_min_size: Some(size(px(1180.), px(700.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Kapsel".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| {
                        ui::CatalogView::new(
                            parse_catalog(BUNDLED_CATALOG).unwrap(),
                            Ok(None),
                            cleanup_root
                                .clone()
                                .or_else(|| {
                                    std::env::var_os("KAPSEL_DATA_DIRECTORY")
                                        .map(std::path::PathBuf::from)
                                })
                                .ok_or("Fixture requires an isolated log directory.".into()),
                            simulate,
                            window,
                            cx,
                        )
                    });
                    let weak = view.downgrade();
                    test_view = Some(view.clone());
                    window.on_window_should_close(cx, move |_, cx| {
                        weak.update(cx, |view, cx| view.allow_close(cx))
                            .unwrap_or(true)
                    });
                    let root = cx.new(|cx| gpui_component::Root::new(view, window, cx));
                    window.on_next_frame(|_, _| {
                        if let Some(path) = std::env::var_os("KAPSEL_DATA_DIRECTORY") {
                            std::fs::write(
                                std::path::PathBuf::from(path).join("ui-ready"),
                                b"ready",
                            )
                            .unwrap();
                        }
                    });
                    root
                },
            )
            .unwrap();
        if let Some(root) = cleanup_root.clone() {
            let view = test_view.unwrap();
            cx.spawn(async move |cx| {
                wait_for_frame(test_window, cx).await;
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
                        gpui::Timer::after(std::time::Duration::from_millis(50)).await;
                    }
                    if step == 2 {
                        assert!(root.join("rust-1-1.stdout.log").exists());
                        assert!(root.join("rust-1-2.stderr.log").exists());
                    }
                    wait_for_frame(test_window, cx).await;
                }
                assert!(!root.join("rust-1-1.stdout.log").exists());
                assert!(!root.join("rust-1-2.stderr.log").exists());
                assert_eq!(std::fs::read(root.join("unrelated.log")).unwrap(), b"keep");
                std::fs::remove_file(root.join("unrelated.log")).unwrap();
                std::fs::remove_dir(root).unwrap();
                println!("LOG_RETENTION_CHECKS_PASSED");
                cx.update(|cx| cx.quit()).unwrap();
            })
            .detach();
        } else if std::env::args().any(|arg| arg == "--check-shortcuts") {
            let view = test_view.unwrap();
            cx.spawn(async move |cx| {
                wait_for_frame(test_window, cx).await;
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
                    gpui::Timer::after(std::time::Duration::from_millis(150)).await;
                    let keys: Vec<String> = keys.strip_prefix("text:").map_or_else(
                        || vec![keys.into()],
                        |text| text.chars().map(|c| c.to_string()).collect(),
                    );
                    for key in keys {
                        cx.update_window(test_window.into(), |_, window, cx| {
                            window.dispatch_keystroke(gpui::Keystroke::parse(&key).unwrap(), cx);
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
                cx.update(|cx| cx.quit()).unwrap();
            })
            .detach();
        } else if std::env::args().any(|arg| arg == "--check-logs") {
            let view = test_view.unwrap();
            cx.spawn(async move |cx| {
                wait_for_frame(test_window, cx).await;
                for step in 0..8 {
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
                        gpui::Timer::after(std::time::Duration::from_millis(50)).await;
                    }
                    wait_for_frame(test_window, cx).await;
                    gpui::Timer::after(std::time::Duration::from_millis(100)).await;
                }
                println!("LOG_PREVIEW_CHECKS_PASSED");
                cx.update(|cx| cx.quit()).unwrap();
            })
            .detach();
        }
        cx.activate(true);
    });
}
