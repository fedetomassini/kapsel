use gpui::{AssetSource, Img, SharedString, Styled, img, px};
use std::borrow::Cow;

pub struct Branding;
impl AssetSource for Branding {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok((path == "branding/logo.png")
            .then(|| Cow::Borrowed(include_bytes!("../../assets/logo.png").as_slice())))
    }
    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(if matches!(path, "" | "branding") {
            vec!["branding/logo.png".into()]
        } else {
            vec![]
        })
    }
}

pub fn mark(size: f32) -> Img {
    img("branding/logo.png").size(px(size))
}
