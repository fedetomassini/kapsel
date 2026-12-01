#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod brand;
mod theme;
mod ui;

use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, px,
    size,
};
use gpui_component::Root;
use kapsel::catalog::{BUNDLED_CATALOG, parse_catalog};
use kapsel::preferences::{self, MIN_HEIGHT, MIN_WIDTH, WindowRect};

fn main() {
    match std::env::args().nth(1).as_deref() {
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
    Application::new()
        .with_assets(brand::Branding)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            theme::init(cx);
            ui::bind_keys(cx);
            cx.on_window_closed(|cx| {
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
            if let Err(error) = opened {
                eprintln!("Cannot open the Kapsel window: {error}");
                cx.quit();
                return;
            }
            cx.activate(true);
        });
}
