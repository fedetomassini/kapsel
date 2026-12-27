use gpui::{App, Window, px};
use gpui_component::{Theme, ThemeMode, scroll::ScrollbarMode};
use std::{borrow::Cow, cell::Cell};

#[derive(Clone, Copy)]
pub enum Role {
    Background,
    Sidebar,
    Surface,
    Hover,
    Border,
    Text,
    Muted,
    Accent,
    Selection,
    Success,
    Info,
    Warning,
    Danger,
}
pub use Role::{
    Accent as ACCENT, Background as BACKGROUND, Border as BORDER, Danger as DANGER, Hover as HOVER,
    Info as INFO, Muted as MUTED, Selection as SELECTION, Sidebar as SIDEBAR, Success as SUCCESS,
    Surface as SURFACE, Text as TEXT, Warning as WARNING,
};

#[derive(Clone, Copy)]
pub struct Scheme {
    pub name: &'static str,
    light: [u32; 3],
    dark: [u32; 3],
}

// Background, foreground and primary. Secondary surfaces inherit the palette tint.
#[rustfmt::skip]
pub const SCHEMES: [Scheme; 15] = [
    Scheme { name: "Kapsel",     light: [0xfaf6f2,0x302821,0x975025], dark: [0x181818,0xe4e4e4,0xf0bd94] },
    Scheme { name: "Cobalt",     light: [0xf2f2f4,0x202024,0x3b5de8], dark: [0x09090a,0xececef,0x456af6] },
    Scheme { name: "OLED",       light: [0xefeff0,0x151515,0x688eff], dark: [0x000000,0xf5f5f5,0x688eff] },
    Scheme { name: "Gruvbox",    light: [0xf2e5bc,0x3c3836,0x458588], dark: [0x282828,0xebdbb2,0x458588] },
    Scheme { name: "Linear",     light: [0xf2f4f8,0x191b23,0x5e6ad2], dark: [0x080a0f,0xe6e7ef,0x606acc] },
    Scheme { name: "Absolutely", light: [0xf3f3f1,0x292824,0xc65b3a], dark: [0x252523,0xf5eee9,0xe07a5f] },
    Scheme { name: "GitHub",     light: [0xf6f8fa,0x1f2328,0x0969da], dark: [0x0d1117,0xe6edf3,0x58a6ff] },
    Scheme { name: "Evernight",  light: [0xf4ebed,0x301922,0xaa194f], dark: [0x000000,0xf6e5eb,0xe27284] },
    Scheme { name: "Everforest", light: [0xf4f0d9,0x374342,0x8da101], dark: [0x252c30,0xd3c6aa,0xa7c080] },
    Scheme { name: "Catppuccin",light: [0xeff1f5,0x4c4f69,0x8839ef], dark: [0x11111b,0xcdd6f4,0xcba6f7] },
    Scheme { name: "Hub",        light: [0xefeff0,0x242424,0xd97b00], dark: [0x000000,0xeeeeee,0xff9000] },
    Scheme { name: "Lagoon",     light: [0xedfaf8,0x123633,0x00766c], dark: [0x092325,0xdbf7f2,0x47dfc6] },
    Scheme { name: "Orchid",     light: [0xfcf3fc,0x39213c,0x922b90], dark: [0x25172b,0xf4e5f8,0xef99ed] },
    Scheme { name: "Nord",       light: [0xeceff4,0x2e3440,0x5e81ac], dark: [0x2e3440,0xeceff4,0x88c0d0] },
    Scheme { name: "Solarized",  light: [0xfdf6e3,0x073642,0x268bd2], dark: [0x002b36,0xeee8d5,0x2aa198] },
];

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Mode {
    System,
    Light,
    #[default]
    Dark,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Appearance {
    pub scheme: usize,
    pub mode: Mode,
}

impl Appearance {
    pub fn load(name: &str, mode: &str) -> Self {
        // Preserve selections saved by early 1.6.10 builds.
        let name = if name == "Capy" { "Cobalt" } else { name };
        Self {
            scheme: SCHEMES
                .iter()
                .position(|s| s.name == name)
                .unwrap_or_default(),
            mode: Mode::ALL
                .into_iter()
                .find(|m| m.label() == mode)
                .unwrap_or_default(),
        }
    }

    pub fn dark(self, window: &Window) -> bool {
        match self.mode {
            Mode::System => ThemeMode::from(window.appearance()).is_dark(),
            Mode::Light => false,
            Mode::Dark => true,
        }
    }

    pub fn apply(self, window: &mut Window, cx: &mut App) {
        let dark = self.dark(window);
        if Theme::global(cx).mode.is_dark() != dark {
            let theme = Theme::global(cx);
            let family = theme.font_family.clone();
            let mono = theme.mono_font_family.clone();
            Theme::change(
                if dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                },
                None,
                cx,
            );
            configure(family, mono, cx);
        }
        apply_colors(palettes(dark)[self.scheme], cx);
        window.refresh();
    }
}

fn mix(a: u32, b: u32, percent: u32) -> u32 {
    let channel = |shift: u32| {
        (((a >> shift) & 255) * (100 - percent) + ((b >> shift) & 255) * percent + 50) / 100
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

fn luminance(color: u32) -> f32 {
    let linear = |shift: u32| {
        let v = ((color >> shift) & 255) as f32 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
}

fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[derive(Clone, Copy)]
pub struct Palette {
    dark: bool,
    // Indexed by Role in declaration order.
    colors: [u32; 13],
    primary: u32,
}

pub fn palettes(dark: bool) -> &'static [Palette; SCHEMES.len()] {
    use std::sync::LazyLock;
    static LIGHT: LazyLock<[Palette; SCHEMES.len()]> =
        LazyLock::new(|| SCHEMES.map(|s| s.palette(false)));
    static DARK: LazyLock<[Palette; SCHEMES.len()]> =
        LazyLock::new(|| SCHEMES.map(|s| s.palette(true)));
    if dark { &DARK } else { &LIGHT }
}

impl Scheme {
    pub fn palette(self, dark: bool) -> Palette {
        let [bg, text, primary] = if dark { self.dark } else { self.light };
        if dark && self.name == "Kapsel" {
            return Palette {
                dark,
                colors: [
                    bg, 0x131313, 0x202020, 0x252525, 0x2c2c2c, text, 0xa1a1a1, primary, 0x302821,
                    0xb2c4aa, 0x9abde0, 0xe5c07b, 0xe59898,
                ],
                primary,
            };
        }
        let sidebar = mix(bg, if dark { 0 } else { text }, if dark { 18 } else { 4 });
        let surface = if dark {
            mix(bg, text, 5)
        } else {
            mix(bg, 0xffffff, 70)
        };
        let hover = mix(bg, text, 8);
        let selection = mix(bg, primary, if dark { 16 } else { 11 });
        let readable = |color| {
            (0..=20)
                .map(|i| mix(color, text, i * 5))
                .find(|&c| {
                    [bg, sidebar, surface, hover, selection]
                        .into_iter()
                        .all(|b| contrast(c, b) >= 4.5)
                })
                .unwrap_or(text)
        };
        Palette {
            dark,
            primary,
            colors: [
                bg,
                sidebar,
                surface,
                hover,
                mix(bg, text, 16),
                text,
                readable(mix(bg, text, 55)),
                readable(primary),
                selection,
                readable(0x53aa70),
                readable(0x579bd9),
                readable(0xd79731),
                readable(0xe2616a),
            ],
        }
    }
}

impl Palette {
    pub fn swatches(self) -> [u32; 6] {
        let [bg, _, surface, _, border, text, muted, ..] = self.colors;
        [bg, surface, border, muted, text, self.primary]
    }
}

// Custom elements and GPUI components share one application theme on the UI thread.
thread_local! { static ACTIVE: Cell<Palette> = Cell::new(SCHEMES[0].palette(true)); }

impl Role {
    pub fn value(self) -> u32 {
        ACTIVE.get().colors[self as usize]
    }
}

pub fn rgb(role: Role) -> gpui::Rgba {
    gpui::rgb(role.value())
}

pub fn soft_text() -> gpui::Rgba {
    gpui::rgb(mix(TEXT.value(), MUTED.value(), 24))
}

pub fn light_background() -> bool {
    !ACTIVE.get().dark
}

pub fn init(cx: &mut App) {
    // Register the static faces once, before the first window measures text.
    let family = match cx.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")),
    ]) {
        Ok(()) => "Inter",
        Err(error) => {
            eprintln!("Could not load Inter, using Segoe UI: {error}");
            "Segoe UI"
        }
    };
    Theme::change(ThemeMode::Dark, None, cx);
    let fonts = cx.text_system().all_font_names();
    let mono = if fonts.iter().any(|name| name == "JetBrains Mono") {
        "JetBrains Mono"
    } else {
        "Consolas"
    };
    configure(family.into(), mono.into(), cx);
    apply_colors(palettes(true)[0], cx);
}

fn configure(family: gpui::SharedString, mono: gpui::SharedString, cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.font_family = family;
        theme.font_size = px(14.);
        theme.mono_font_family = mono;
        theme.radius = px(4.);
        theme.shadow = false;
        theme.scrollbar_mode = ScrollbarMode::Always;
    });
}

fn apply_colors(palette: Palette, cx: &mut App) {
    ACTIVE.set(palette);
    Theme::update(cx, |theme| {
        let colors = &mut theme.colors;
        let primary = palette.primary;
        let ink = if contrast(primary, 0) > contrast(primary, 0xffffff) {
            0
        } else {
            0xffffff
        };
        let highlight = ink ^ 0xffffff;
        colors.background = rgb(BACKGROUND).into();
        colors.foreground = rgb(TEXT).into();
        colors.border = rgb(BORDER).into();
        colors.input = rgb(BORDER).into();
        colors.ring = rgb(ACCENT).into();
        colors.caret = rgb(ACCENT).into();
        colors.selection = rgb(SELECTION).into();
        colors.primary = gpui::rgb(primary).into();
        colors.primary_foreground = gpui::rgb(ink).into();
        colors.primary_hover = gpui::rgb(mix(primary, highlight, 10)).into();
        colors.primary_active = gpui::rgb(mix(primary, highlight, 18)).into();
        colors.secondary = rgb(SURFACE).into();
        colors.secondary_foreground = rgb(TEXT).into();
        colors.secondary_hover = rgb(HOVER).into();
        colors.secondary_active = rgb(SELECTION).into();
        colors.danger = rgb(DANGER).into();
        colors.danger_foreground = rgb(SIDEBAR).into();
        colors.danger_hover = gpui::rgb(mix(DANGER.value(), TEXT.value(), 10)).into();
        colors.danger_active = gpui::rgb(mix(DANGER.value(), TEXT.value(), 18)).into();
        // GPUI Component 1.x reads dedicated button colors, including for ghost hover.
        colors.button = colors.secondary;
        colors.button_foreground = colors.secondary_foreground;
        colors.button_hover = colors.secondary_hover;
        colors.button_active = colors.secondary_active;
        colors.button_secondary = colors.secondary;
        colors.button_secondary_foreground = colors.secondary_foreground;
        colors.button_secondary_hover = colors.secondary_hover;
        colors.button_secondary_active = colors.secondary_active;
        colors.button_primary = colors.primary;
        colors.button_primary_foreground = colors.primary_foreground;
        colors.button_primary_hover = colors.primary_hover;
        colors.button_primary_active = colors.primary_active;
        colors.button_danger = colors.danger;
        colors.button_danger_foreground = colors.danger_foreground;
        colors.button_danger_hover = colors.danger_hover;
        colors.button_danger_active = colors.danger_active;
        colors.accent = rgb(SELECTION).into();
        colors.accent_foreground = rgb(ACCENT).into();
        colors.muted = rgb(SURFACE).into();
        colors.muted_foreground = rgb(MUTED).into();
        colors.list = rgb(BACKGROUND).into();
        colors.list_hover = rgb(HOVER).into();
        colors.list_active = rgb(SELECTION).into();
        colors.list_active_border = rgb(ACCENT).into();
        colors.title_bar = rgb(SIDEBAR).into();
        colors.title_bar_border = rgb(BORDER).into();
        colors.popover = rgb(SIDEBAR).into();
        colors.popover_foreground = rgb(TEXT).into();
        colors.switch = gpui::rgb(mix(BACKGROUND.value(), TEXT.value(), 30)).into();
        colors.switch_thumb = gpui::rgb(ink).into();
        colors.scrollbar_thumb = gpui::rgb(mix(BACKGROUND.value(), TEXT.value(), 26)).into();
        colors.scrollbar_thumb_hover = gpui::rgb(mix(BACKGROUND.value(), TEXT.value(), 42)).into();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_names_round_trip_and_text_stays_readable() {
        assert_eq!(
            SCHEMES[Appearance::load("Capy", "Light").scheme].name,
            "Cobalt"
        );
        assert_eq!(
            Appearance::load("unknown", "unknown"),
            Appearance::default()
        );
        for (scheme, item) in SCHEMES.iter().enumerate() {
            for mode in Mode::ALL {
                assert_eq!(
                    Appearance::load(item.name, mode.label()),
                    Appearance { scheme, mode }
                );
            }
            for dark in [false, true] {
                let p = palettes(dark)[scheme];
                for role in [TEXT, MUTED, ACCENT, SUCCESS, INFO, WARNING, DANGER] {
                    for base in [BACKGROUND, SIDEBAR, SURFACE, HOVER, SELECTION] {
                        assert!(
                            contrast(p.colors[role as usize], p.colors[base as usize]) >= 4.5,
                            "{} dark={dark} role={} base={}",
                            item.name,
                            role as usize,
                            base as usize
                        );
                    }
                }
            }
        }
    }
}
