#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod brand;
mod theme;
mod ui;

use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use gpui_component::Root;
use kapsel::catalog::{BUNDLED_CATALOG, parse_catalog};
use kapsel::preferences::read_favorites;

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

    let favorites = std::env::var_os("KAPSEL_DATA_DIRECTORY")
        .filter(|value| !value.to_string_lossy().trim().is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .filter(|value| !value.is_empty())
                .map(|path| std::path::PathBuf::from(path).join("Kapsel"))
        })
        .ok_or_else(|| "The preferences directory could not be resolved.".to_owned())
        .and_then(|path| read_favorites(&path.join("preferences.json")));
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
            let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
            let opened = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(1180.), px(700.))),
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
                            favorites,
                            kapsel::logs::directory(),
                            kapsel::packages::execute,
                            window,
                            cx,
                        )
                    });
                    let close_view = view.downgrade();
                    window.on_window_should_close(cx, move |_, cx| {
                        close_view
                            .update(cx, |view, cx| view.allow_close(cx))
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
