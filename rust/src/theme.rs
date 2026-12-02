use gpui::{App, px, rgb};
use gpui_component::{Theme, ThemeMode, scroll::ScrollbarShow};

pub const BACKGROUND: u32 = 0x181818;
pub const SIDEBAR: u32 = 0x131313;
pub const SURFACE: u32 = 0x202020;
pub const HOVER: u32 = 0x252525;
pub const BORDER: u32 = 0x2c2c2c;
pub const TEXT: u32 = 0xe4e4e4;
pub const MUTED: u32 = 0xa1a1a1;
pub const ACCENT: u32 = 0xf0bd94;
pub const SELECTION: u32 = 0x302821;
pub const SUCCESS: u32 = 0xb2c4aa;
pub const INFO: u32 = 0x9abde0;
pub const WARNING: u32 = 0xe5c07b;
pub const DANGER: u32 = 0xe59898;

pub fn init(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let fonts = cx.text_system().all_font_names();
    let mono = if fonts.iter().any(|name| name == "JetBrains Mono") {
        "JetBrains Mono"
    } else {
        "Consolas"
    };
    let theme = Theme::global_mut(cx);
    theme.font_family = "Segoe UI".into();
    theme.font_size = px(14.);
    theme.mono_font_family = mono.into();
    theme.radius = px(4.);
    theme.shadow = false;
    theme.scrollbar_show = ScrollbarShow::Always;
    let colors = &mut theme.colors;
    colors.background = rgb(BACKGROUND).into();
    colors.foreground = rgb(TEXT).into();
    colors.border = rgb(BORDER).into();
    colors.input = rgb(BORDER).into();
    colors.ring = rgb(ACCENT).into();
    colors.caret = rgb(ACCENT).into();
    colors.selection = rgb(SELECTION).into();
    colors.primary = rgb(ACCENT).into();
    colors.primary_foreground = rgb(SIDEBAR).into();
    colors.primary_hover = rgb(0xf5cbaa).into();
    colors.primary_active = rgb(0xd7a580).into();
    colors.secondary = rgb(SURFACE).into();
    colors.secondary_foreground = rgb(TEXT).into();
    colors.secondary_hover = rgb(HOVER).into();
    colors.secondary_active = rgb(SELECTION).into();
    colors.danger = rgb(DANGER).into();
    colors.danger_foreground = rgb(SIDEBAR).into();
    colors.danger_hover = rgb(0xf0aaaa).into();
    colors.danger_active = rgb(0xcc8080).into();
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
    colors.scrollbar_thumb = rgb(0x484848).into();
    colors.scrollbar_thumb_hover = rgb(0x686868).into();
}
