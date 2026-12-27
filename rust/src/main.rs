#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod brand;
mod theme;
mod ui;

use gpui::{
    App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};
use gpui_component::Root;
use kapsel::catalog::{BUNDLED_CATALOG, parse_catalog};
use kapsel::preferences::{self, MIN_HEIGHT, MIN_WIDTH, WindowRect};

#[cfg(windows)]
fn report_update_failure(id: &str, error: &str) {
    if id.is_empty()
        || id.len() >= 80
        || !id.bytes().all(|byte| byte.is_ascii_digit() || byte == b'-')
    {
        return;
    }
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let Some(stage) = executable.parent() else {
        return;
    };
    if !stage
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with(".kapsel-update-"))
        || !stage.join(format!("permit-{id}")).is_file()
    {
        return;
    }
    // Before saved-close, the parent UI reports errors. Afterwards there is no parent window left.
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            window: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }
    let text: Vec<u16> = format!("Kapsel could not complete its update.\n\n{error}\n\nHelper logs and retained backups:\n{}\n\nPortable Data was not replaced.", stage.display())
        .encode_utf16().chain(Some(0)).collect();
    let caption: Vec<u16> = "Kapsel update".encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x10);
    }
}

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let restart = if arguments
        .first()
        .is_some_and(|argument| argument == "--apply-self-update")
    {
        let result = if arguments.len() == 3 {
            arguments[1]
                .parse::<u32>()
                .map_err(|_| "Invalid parent process.".to_string())
                .and_then(|pid| kapsel::self_update::helper_main(pid, &arguments[2]))
        } else {
            Err("Invalid helper arguments.".into())
        };
        if let Err(error) = result {
            eprintln!("{error}");
            #[cfg(windows)]
            if let Some(id) = arguments.get(2) {
                report_update_failure(id, &error);
            }
            std::process::exit(1);
        }
        return;
    } else if arguments
        .first()
        .is_some_and(|argument| argument == "--update-restart")
    {
        if arguments.len() != 3 {
            std::process::exit(2);
        }
        Some((arguments[1].clone(), arguments[2].clone()))
    } else {
        None
    };
    match arguments.first().map(String::as_str) {
        Some("--update-restart") => {}
        Some("--version" | "version") => {
            println!("Kapsel {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("--help" | "-h" | "help") => {
            println!(
                "Kapsel\nUsage: kapsel [--help | --version]\nLaunch without arguments to open the desktop app."
            );
            return;
        }
        Some(_) => {
            eprintln!("Unknown argument. Use --help.");
            std::process::exit(2);
        }
        None => {}
    }
    let applications = match parse_catalog(BUNDLED_CATALOG) {
        Ok(applications) => applications,
        Err(error) => {
            eprintln!("Kapsel could not start: {error}");
            std::process::exit(1);
        }
    };

    let preferences = preferences::path().and_then(|path| preferences::load(&path));
    gpui_platform::application()
        .with_assets(brand::Branding)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            theme::init(cx);
            ui::bind_keys(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let displays: Vec<_> = cx
                .displays()
                .iter()
                .map(|display| {
                    let bounds = display.bounds();
                    WindowRect {
                        left: f32::from(bounds.origin.x).round() as i32,
                        top: f32::from(bounds.origin.y).round() as i32,
                        width: f32::from(bounds.size.width).round() as i32,
                        height: f32::from(bounds.size.height).round() as i32,
                    }
                })
                .collect();
            let restored = preferences
                .as_ref()
                .ok()
                .filter(|preferences| preferences.remember_window())
                .and_then(|preferences| preferences.window)
                .and_then(|window| window.restore(&displays));
            let bounds = restored
                .map(|state| {
                    let rectangle = Bounds::new(
                        point(px(state.bounds.left as f32), px(state.bounds.top as f32)),
                        size(
                            px(state.bounds.width as f32),
                            px(state.bounds.height as f32),
                        ),
                    );
                    if state.maximized {
                        WindowBounds::Maximized(rectangle)
                    } else {
                        WindowBounds::Windowed(rectangle)
                    }
                })
                .unwrap_or_else(|| {
                    let size = cx
                        .primary_display()
                        .map(|display| {
                            let bounds = display.bounds();
                            size(
                                px(f32::from(bounds.size.width).clamp(MIN_WIDTH as f32, 1280.)),
                                px(f32::from(bounds.size.height).clamp(MIN_HEIGHT as f32, 800.)),
                            )
                        })
                        .unwrap_or_else(|| size(px(1280.), px(800.)));
                    WindowBounds::Windowed(Bounds::centered(None, size, cx))
                });
            let opened = cx.open_window(
                WindowOptions {
                    window_bounds: Some(bounds),
                    window_min_size: Some(size(px(MIN_WIDTH as f32), px(MIN_HEIGHT as f32))),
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
                            applications,
                            preferences.map(Some),
                            kapsel::logs::directory(),
                            ui::Runners {
                                packages: kapsel::packages::execute,
                                inventory: kapsel::inventory::scan,
                                self_update: Some(kapsel::self_update::check),
                            },
                            window,
                            cx,
                        )
                    });
                    let close_view = view.downgrade();
                    window.on_window_should_close(cx, move |window, cx| {
                        close_view
                            .update(cx, |view, cx| view.request_close(window, cx))
                            .unwrap_or(true)
                    });
                    cx.new(|cx| Root::new(view, window, cx))
                },
            );
            cx.spawn(async move |cx| {
                let opened = opened.await;
                cx.update(move |cx| {
                    let handle = match opened {
                        Ok(handle) => handle,
                        Err(error) => {
                            eprintln!("Cannot open the Kapsel window: {error}");
                            cx.quit();
                            return;
                        }
                    };
                    if let Some((stage, id)) = &restart {
                        let (stage, id) = (stage.clone(), id.clone());
                        if handle
                            .update(cx, |_, window, _| {
                                window.on_next_frame(move |_, cx| {
                            if let Err(error) =
                                kapsel::self_update::acknowledge_restart(&stage, &id)
                            {
                                eprintln!(
                                    "Updated application cannot acknowledge startup: {error}"
                                );
                                cx.quit();
                            }
                        });
                            })
                            .is_err()
                        {
                            eprintln!(
                                "Cannot schedule updated application startup acknowledgement."
                            );
                            cx.quit();
                            return;
                        }
                    }
                    cx.activate(true);
                });
            })
            .detach();
        });
}
