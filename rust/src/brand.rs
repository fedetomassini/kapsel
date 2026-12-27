#[path = "brand/apps.rs"]
mod apps;
#[path = "brand/icons.rs"]
mod icons;
pub use icons::UiIcon;

use crate::theme::rgb;
use gpui::{AssetSource, Div, Img, SharedString, div, img, prelude::*, px};
use image::{GrayImage, ImageEncoder, Rgba, RgbaImage, imageops::FilterType};
use std::borrow::Cow;

fn app_asset(path: &str) -> Option<&'static [u8]> {
    apps::ASSETS
        .binary_search_by_key(&path, |(path, _)| *path)
        .ok()
        .map(|index| apps::ASSETS[index].1)
}

fn physical_size(size: f32, scale: f32) -> u32 {
    // Match GPUI's paint_image device-pixel size rounding.
    (size * scale).ceil() as u32
}

fn rasterize_mark(pixels: u32, ink: u8) -> gpui::Result<Vec<u8>> {
    let source = image::load_from_memory_with_format(
        include_bytes!("../../assets/logo.png"),
        image::ImageFormat::Png,
    )?
    .into_rgba8();
    // The approved symbol is white. Filter coverage only, not RGB against transparent black:
    // straight-alpha interpolation would darken its antialiased edges.
    let alpha = GrayImage::from_fn(source.width(), source.height(), |x, y| {
        image::Luma([source.get_pixel(x, y)[3]])
    });
    let alpha = image::imageops::resize(&alpha, pixels, pixels, FilterType::Lanczos3);
    let raster = RgbaImage::from_fn(pixels, pixels, |x, y| {
        Rgba([ink, ink, ink, alpha.get_pixel(x, y)[0]])
    });
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png).write_image(
        raster.as_raw(),
        pixels,
        pixels,
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(png)
}

pub struct Branding;
impl AssetSource for Branding {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = icons::ASSETS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        if path == "branding/logo.png" {
            return Ok(Some(Cow::Borrowed(
                include_bytes!("../../assets/logo.png").as_slice(),
            )));
        }
        if let Some((pixels, file)) = path
            .strip_prefix("branding/")
            .and_then(|path| path.split_once('/'))
        {
            let ink = match file {
                "logo.png" => 255,
                "logo-ink.png" => 24,
                _ => return Ok(None),
            };
            let Ok(pixels @ 1..=1024) = pixels.parse::<u32>() else {
                return Ok(None);
            };
            return Ok(Some(Cow::Owned(rasterize_mark(pixels, ink)?)));
        }
        if let Some(bytes) = app_asset(path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        let Some((pixels, file)) = path
            .strip_prefix("apps/")
            .and_then(|path| path.split_once('/'))
        else {
            return Ok(None);
        };
        let Ok(pixels @ 1..=1024) = pixels.parse::<u32>() else {
            return Ok(None);
        };
        let Some(bytes) = app_asset(&format!("apps/{file}")) else {
            return Ok(None);
        };
        // GPUI's full-color asset loader rasterizes SVGs at 2x their viewport.
        // Set half the desired DEVICE size so its final texture is exactly 1:1, not
        // a 512px texture reduced by a non-mipmapped GPU sampler. Keep the viewBox
        // untouched: resvg still draws the original vector geometry in full color.
        let viewport = pixels as f32 / 2.;
        let svg = std::str::from_utf8(bytes)?.replacen(
            " width=\"256\" height=\"256\"",
            &format!(" width=\"{viewport}\" height=\"{viewport}\""),
            1,
        );
        Ok(Some(Cow::Owned(svg.into_bytes())))
    }
    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut paths = Vec::new();
        if matches!(path, "" | "icons") {
            paths.extend(icons::ASSETS.iter().map(|(path, _)| (*path).into()));
        }
        if matches!(path, "" | "branding") {
            paths.push("branding/logo.png".into());
        }
        if matches!(path, "" | "apps") {
            paths.extend(apps::ASSETS.iter().map(|(path, _)| (*path).into()));
        }
        Ok(paths)
    }
}

pub fn mark(size: f32, scale: f32) -> Img {
    let file = if crate::theme::light_background() {
        "logo-ink.png"
    } else {
        "logo.png"
    };
    img(SharedString::from(format!(
        "branding/{}/{file}",
        physical_size(size, scale)
    )))
    .size(px(size))
    .flex_shrink_0()
}

pub fn application_icon(key: &str, name: &str, size: f32, scale: f32) -> Div {
    let frame = div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center();
    match apps::APPLICATIONS.binary_search_by_key(&key, |(key, _)| *key) {
        Ok(index) => {
            let file = apps::APPLICATIONS[index].1.strip_prefix("apps/").unwrap();
            // GPUI caches by resource path, sharing equal physical sizes and selecting
            // a new raster when moving the window to a display with different DPI.
            let tile = match (crate::theme::light_background(), file) {
                (true, name) if name.ends_with("dark.svg") => Some(0x252525),
                (false, "posh.svg" | "team-viewer.svg" | "autohotkey.svg" | "rustup.svg") => {
                    Some(0xf5f5f5)
                }
                _ => None,
            };
            let size = if tile.is_some() { size * 0.8 } else { size };
            let path = format!("apps/{}/{file}", physical_size(size, scale));
            let frame =
                frame.when_some(tile, |frame, color| frame.rounded_md().bg(gpui::rgb(color)));
            frame.child(
                img(SharedString::from(path))
                    .size(px(size))
                    .object_fit(gpui::ObjectFit::Contain),
            )
        }
        Err(_) => frame
            .rounded_md()
            .bg(rgb(crate::theme::SURFACE))
            .text_color(rgb(crate::theme::MUTED))
            .text_size(px(size * 0.45))
            .child(
                name.chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string(),
            ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_viewports_follow_device_pixels_without_changing_geometry_or_colors() {
        for (size, scale, expected) in [
            (28., 1., 28),
            (28., 1.1, 31),
            (28., 1.25, 35),
            (32., 1.5, 48),
            (48., 2., 96),
            (48., 3., 144),
        ] {
            assert_eq!(physical_size(size, scale), expected);
        }
        let original = Branding.load("apps/firefox.svg").unwrap().unwrap();
        let original = std::str::from_utf8(&original).unwrap();
        for size in [28., 32., 48.] {
            for scale in [1., 1.1, 1.25, 1.5, 1.75, 2., 3.] {
                let pixels = physical_size(size, scale);
                let path = format!("apps/{pixels}/firefox.svg");
                let bytes = Branding.load(&path).unwrap().unwrap();
                let svg = std::str::from_utf8(&bytes).unwrap();
                let viewport = pixels as f32 / 2.;
                assert_eq!(
                    svg,
                    original.replace(
                        " width=\"256\" height=\"256\"",
                        &format!(" width=\"{viewport}\" height=\"{viewport}\"")
                    )
                );
            }
        }
    }

    #[test]
    fn raster_requests_cannot_load_external_or_unbounded_assets() {
        for path in [
            "apps/0/firefox.svg",
            "apps/1025/firefox.svg",
            "apps/-1/firefox.svg",
            "apps/NaN/firefox.svg",
            "apps/32/../logo.png",
            "apps/32/missing.svg",
            "apps/32/https://example.org/logo.svg",
            "branding/0/logo.png",
            "branding/1025/logo.png",
            "branding/../logo.png",
        ] {
            assert!(Branding.load(path).unwrap().is_none(), "{path}");
        }
    }

    #[test]
    fn resizing_helium_keeps_the_full_background_rectangle() {
        let bytes = Branding.load("apps/32/helium.svg").unwrap().unwrap();
        assert!(
            std::str::from_utf8(&bytes)
                .unwrap()
                .contains("<rect width=\"256\" height=\"256\"")
        );
    }

    #[test]
    fn kapsel_mark_has_exact_resolution_and_white_antialiased_edges() {
        let original = image::load_from_memory(include_bytes!("../../assets/logo.png"))
            .unwrap()
            .into_rgba8();
        assert!(original.pixels().all(|p| p[3] == 0 || p.0[..3] == [255; 3]));
        for size in [24., 34.] {
            for scale in [1., 1.1, 1.25, 1.5, 1.75, 2., 3.] {
                let pixels = physical_size(size, scale);
                let bytes = Branding
                    .load(&format!("branding/{pixels}/logo.png"))
                    .unwrap()
                    .unwrap();
                let raster = image::load_from_memory(&bytes).unwrap().into_rgba8();
                assert_eq!(raster.dimensions(), (pixels, pixels));
                assert!(raster.pixels().all(|p| p.0[..3] == [255; 3]));
                assert!(raster.pixels().any(|p| p[3] == 0));
                assert!(raster.pixels().any(|p| p[3] == 255));
                assert!(raster.pixels().any(|p| p[3] > 0 && p[3] < 255));
            }
        }
    }
}
