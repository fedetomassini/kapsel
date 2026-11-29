#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[path = "../../rust/src/brand.rs"]
mod brand;
#[path = "../../rust/src/theme.rs"]
mod theme;
mod ui {
    include!("../../rust/src/ui.rs");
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

fn main() {
    Application::new().with_assets(brand::Branding).run(|cx| {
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
                            Ok(Default::default()),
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
        if std::env::args().any(|arg| arg == "--check-shortcuts") {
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
        }
        cx.activate(true);
    });
}
