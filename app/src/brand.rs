//! The recordbox logo, which the C library draws (c/ui/logo.h) wherever the app shows its name as a logo, and the mark as
//! the app icon. The SVG files of both in `assets/brand/` are for the manual.

use crate::keep::Keep as _;
use crate::c_draw::Draw;
use crate::pictures::Picture;
use crate::gui::{Color32, ColorImage, TextureId};
use crate::context::Context;
use crate::ui::Ui;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;

/// Mark and wordmark, `fill="currentColor"`.
pub const LOGO_SVG: &str = include_str!("../assets/brand/recordbox-logo.svg");
/// The app icon (a record split along its middle on a rounded tile), small-size drawing:
/// the mark of the logo, the manual's page icon.
pub const MARK_SVG: &str = include_str!("../assets/brand/recordbox-icon.svg");
/// The app icon as pictures, for the window: the regular one and the one for
/// the system's dark appearance.
const ICON_PNG: &[u8] = include_bytes!("../assets/brand/recordbox-icon-512.png");
const ICON_DARK_PNG: &[u8] = include_bytes!("../assets/brand/recordbox-icon-dark-512.png");
/// Width / height of the logo's view box (616 x 83 units).
pub const LOGO_ASPECT: f32 = 616.0 / 83.0;

extern "C" {
    fn logo_draw(rgba: *mut u8, width: i32, height: i32, word: Color32) -> bool;
}

/// Its pixels, drawn by the C library (c/ui/logo.h).
fn draw_logo([w, h]: [usize; 2], word: Color32) -> Option<ColorImage> {
    let mut rgba = vec![0; 4 * w * h];
    // SAFETY: there is room for w x h pixels.
    unsafe { logo_draw(rgba.as_mut_ptr(), w as i32, h as i32, word) }.then(|| ColorImage::from_rgba_premultiplied([w, h], &rgba))
}

/// The logo with its word in colour `c`, as a picture for something `height` points tall.
pub fn logo_texture(ctx: &Context, c: Color32, height: f32) -> Option<TextureId> {
    type Drawn = Arc<Mutex<HashMap<([usize; 2], Color32), Picture>>>;
    let scale = ctx.pixels_per_point();
    let size = [height * LOGO_ASPECT, height].map(|v| (v * scale).round().max(1.0) as usize);
    let drawn: Drawn = ctx.kept(|d| d.get_or::<Drawn>(crate::gui::Id::new("logo"), Default::default).clone());
    let mut drawn = drawn.lock();
    if !drawn.contains_key(&(size, c)) {
        drawn.insert((size, c), Picture::new(ctx, draw_logo(size, c)?, true));
    }
    drawn.get(&(size, c)).map(|t| t.id())
}

/// The logo in the flow of a page.
pub fn logo(ui: &mut Ui, c: Color32, height: f32) {
    let r = ui.allocate_exact_size(crate::gui::vec2(height * LOGO_ASPECT, height), crate::gui::Sense::hover()).0;
    if let Some(t) = logo_texture(ui.ctx(), c, height) {
        ui.painter().picture(t, r, Color32::WHITE);
    }
}

/// The app icon as RGBA pixels, for the window icon. `dark`: the variant for the
/// system's dark appearance.
pub fn app_icon(dark: bool) -> Option<crate::gui::IconData> {
    let img = image::load_from_memory(if dark { ICON_DARK_PNG } else { ICON_PNG }).ok()?.to_rgba8();
    let (width, height) = (img.width(), img.height());
    Some(crate::gui::IconData { rgba: img.into_raw(), width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_and_icon_render() {
        let img = draw_logo([616, 83], Color32::WHITE).unwrap();
        let at = |x: usize, y: usize| img.pixels[y * 616 + x];
        // The tile is where the sign stands, in its own colour (not that of the word).
        let tile = at(30 - 19, 300 - 278);
        assert!(tile.a() == 255 && tile.g() > 220 && tile.b() < 90, "tile {tile:?}");
        // The record on it, and its label.
        let on_sign = |x: f32, y: f32| at((2.0 + x * 75.0 / 1024.0) as usize, (5.8 + y * 75.0 / 1024.0) as usize);
        assert!(on_sign(300.0, 440.0).r() < 60 && on_sign(740.0, 600.0).r() < 60 && on_sign(472.0, 450.0).g() > 230);
        // A letter ("d"), what is inside of it, and nothing between the letters.
        assert!(at(434 - 19, 40) == Color32::WHITE && at(410 - 19, 322 - 278).a() == 0 && at(445 - 19, 10).a() == 0);
        // In the colour that was asked for, in any size.
        for h in [1, 2, 7, 14, 21, 44] {
            let img = draw_logo([(h as f32 * LOGO_ASPECT).round() as usize, h], Color32::from_rgb(200, 0, 0)).unwrap();
            assert!(h < 14 || img.pixels[img.size[0] / 4..].iter().any(|p| p.r() > 150 && p.g() == 0));
        }
        for dark in [false, true] {
            let m = super::app_icon(dark).unwrap();
            assert_eq!((m.width, m.height), (512, 512));
        }
    }
}
