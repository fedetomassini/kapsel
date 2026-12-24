use gpui::SharedString;
use gpui_component::IconNamed;

#[derive(Clone, Copy)]
pub enum UiIcon {
    Menu,
    Settings,
    Keyboard,
    External,
    Exit,
    Community,
    Bug,
    Code,
    Catalog,
    Installed,
    Refresh,
    Favorite,
    Install,
    Update,
    Uninstall,
    Activity,
    Search,
    Info,
    Details,
    Reset,
    More,
    Expand,
    Compact,
    Close,
    Pause,
    Play,
    Completed,
    Failed,
    Down,
    Right,
    Latest,
}

impl IconNamed for UiIcon {
    fn path(self) -> SharedString {
        match self {
            Self::Menu => "icons/menu.svg",
            Self::Settings => "icons/settings.svg",
            Self::Keyboard => "icons/keyboard.svg",
            Self::External => "icons/external-link.svg",
            Self::Exit => "icons/log-out.svg",
            Self::Community => "icons/message-square.svg",
            Self::Bug => "icons/bug.svg",
            Self::Code => "icons/code-xml.svg",
            Self::Catalog => "icons/layout-grid.svg",
            Self::Installed => "icons/package-check.svg",
            Self::Refresh => "icons/refresh-cw.svg",
            Self::Favorite => "icons/star.svg",
            Self::Install => "icons/download.svg",
            Self::Update => "icons/arrow-up.svg",
            Self::Uninstall => "icons/trash.svg",
            Self::Activity => "icons/activity.svg",
            Self::Search => "icons/search.svg",
            Self::Info => "icons/info.svg",
            Self::Details => "icons/panel-right.svg",
            Self::Reset => "icons/rotate-ccw.svg",
            Self::More => "icons/ellipsis.svg",
            Self::Expand => "icons/maximize-2.svg",
            Self::Compact => "icons/minimize-2.svg",
            Self::Close => "icons/x.svg",
            Self::Pause => "icons/pause.svg",
            Self::Play => "icons/play.svg",
            Self::Completed => "icons/circle-check.svg",
            Self::Failed => "icons/circle-x.svg",
            Self::Down => "icons/chevron-down.svg",
            Self::Right => "icons/chevron-right.svg",
            Self::Latest => "icons/arrow-down.svg",
        }
        .into()
    }
}

pub(super) const ASSETS: &[(&str, &[u8])] = &[
    (
        "icons/menu.svg",
        include_bytes!("../../../assets/ui/menu.svg"),
    ),
    (
        "icons/settings.svg",
        include_bytes!("../../../assets/ui/settings.svg"),
    ),
    (
        "icons/keyboard.svg",
        include_bytes!("../../../assets/ui/keyboard.svg"),
    ),
    (
        "icons/external-link.svg",
        include_bytes!("../../../assets/ui/external-link.svg"),
    ),
    (
        "icons/log-out.svg",
        include_bytes!("../../../assets/ui/log-out.svg"),
    ),
    (
        "icons/message-square.svg",
        include_bytes!("../../../assets/ui/message-square.svg"),
    ),
    (
        "icons/bug.svg",
        include_bytes!("../../../assets/ui/bug.svg"),
    ),
    (
        "icons/code-xml.svg",
        include_bytes!("../../../assets/ui/code-xml.svg"),
    ),
    (
        "icons/ellipsis.svg",
        include_bytes!("../../../assets/ui/ellipsis.svg"),
    ),
    (
        "icons/maximize-2.svg",
        include_bytes!("../../../assets/ui/maximize-2.svg"),
    ),
    (
        "icons/minimize-2.svg",
        include_bytes!("../../../assets/ui/minimize-2.svg"),
    ),
    ("icons/x.svg", include_bytes!("../../../assets/ui/x.svg")),
    (
        "icons/pause.svg",
        include_bytes!("../../../assets/ui/pause.svg"),
    ),
    (
        "icons/play.svg",
        include_bytes!("../../../assets/ui/play.svg"),
    ),
    (
        "icons/circle-check.svg",
        include_bytes!("../../../assets/ui/circle-check.svg"),
    ),
    (
        "icons/circle-x.svg",
        include_bytes!("../../../assets/ui/circle-x.svg"),
    ),
    (
        "icons/chevron-down.svg",
        include_bytes!("../../../assets/ui/chevron-down.svg"),
    ),
    (
        "icons/chevron-right.svg",
        include_bytes!("../../../assets/ui/chevron-right.svg"),
    ),
    (
        "icons/arrow-down.svg",
        include_bytes!("../../../assets/ui/arrow-down.svg"),
    ),
    (
        "icons/layout-grid.svg",
        include_bytes!("../../../assets/ui/layout-grid.svg"),
    ),
    (
        "icons/package-check.svg",
        include_bytes!("../../../assets/ui/package-check.svg"),
    ),
    (
        "icons/refresh-cw.svg",
        include_bytes!("../../../assets/ui/refresh-cw.svg"),
    ),
    (
        "icons/star.svg",
        include_bytes!("../../../assets/ui/star.svg"),
    ),
    (
        "icons/download.svg",
        include_bytes!("../../../assets/ui/download.svg"),
    ),
    (
        "icons/arrow-up.svg",
        include_bytes!("../../../assets/ui/arrow-up.svg"),
    ),
    (
        "icons/trash.svg",
        include_bytes!("../../../assets/ui/trash.svg"),
    ),
    (
        "icons/activity.svg",
        include_bytes!("../../../assets/ui/activity.svg"),
    ),
    (
        "icons/search.svg",
        include_bytes!("../../../assets/ui/search.svg"),
    ),
    (
        "icons/info.svg",
        include_bytes!("../../../assets/ui/info.svg"),
    ),
    (
        "icons/panel-right.svg",
        include_bytes!("../../../assets/ui/panel-right.svg"),
    ),
    (
        "icons/rotate-ccw.svg",
        include_bytes!("../../../assets/ui/rotate-ccw.svg"),
    ),
];
