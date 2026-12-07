use gpui::SharedString;
use gpui_component::IconNamed;

#[derive(Clone, Copy)]
pub enum UiIcon {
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
}

impl IconNamed for UiIcon {
    fn path(self) -> SharedString {
        match self {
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
        }
        .into()
    }
}

pub(super) const ASSETS: &[(&str, &[u8])] = &[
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
