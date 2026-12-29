use super::{Layers, BLANK};
use crate::app::Deck;
use crate::model::Waveform;
use crate::theme::*;
use eframe::egui::{Color32, ColorImage, Context, TextureId};

fn treble(v: u8) -> f32 {
    (0.5 - 0.5 * ((v as i8 as f64 / 128.) * 3.14159265).cos()) as f32 * 128.
}

fn band_peak(cols: &[[u8; 3]]) -> f32 {
    cols.iter()
        .map(|&[l, m, h]| l as i8 as f32 + m as i8 as f32 + treble(h))
        .fold(1f32, f32::max)
        .min(128.)
}

// WidgetLoudView::create3BandsWholeImage. The overview uses a common
// peak for the three stacked bands. Its treble curve differs from the
// detail colour and needs to be applied before computing the peak.
fn stacked([l, m, h]: [u8; 3], peak: f32, height: f32) -> Layers {
    let lo = l as i8 as f32 * 1.2;
    let mid = (m as i8 as f32).mul_add(0.6, lo);
    let top = treble(h).mul_add(1.2, mid);
    // Preserve the original order of operations. The top of a lane can
    // land right on a 1/512-pixel boundary before edge coverage is rounded.
    let scale = |v: f32| {
        let top = (1. - (v + peak) * 0.5 * peak.recip()) * (height * 2.);
        (height - top).clamp(1., height.max(1.))
    };
    [
        (scale(top), Color32::WHITE),
        (scale(mid), Color32::from_rgb(255, 166, 0)),
        (scale(lo), WAVE_LOW),
    ]
}

/// What a waveform in small is drawn from, by c/ui/overview.h.
#[derive(Clone, Debug)]
pub(crate) enum Small {
    Picture(TextureId),
    /// For one that has no picture: columns 1 wide.
    Columns(Vec<Layers>),
}

pub(crate) fn small(ctx: &Context, deck: &Deck, w: &Waveform, mode: u8, width: f32, height: f32) -> Small {
    let measured = w.measured.as_deref();
    let zoom = deck.zoom.get();
    let src = if mode >= 2 {
        deck.rb_wave
            .as_ref()
            .or_else(|| measured.map(|wave| &wave.bands))
            .map(|b| b.1.as_slice())
            .filter(|b| !b.is_empty())
            .or_else(|| zoom.map(|z| z.whole.as_slice()))
            .map(Source::Bands)
    } else {
        measured
            .map(|w| w.rgb.as_slice())
            .or_else(|| zoom.map(|z| z.rgb.as_slice()))
            .map(|c| Source::Colour(c, mode))
    };
    if let Some(src) = src {
        return Small::Picture(picture(ctx, src));
    }
    let cols = w.columns(width.max(1.) as usize);
    if mode >= 2 {
        let values: Vec<_> = cols
            .iter()
            .map(crate::export::anlz::three_band_overview)
            .collect();
        let peak = band_peak(&values);
        return Small::Columns(values.into_iter().map(|v| stacked(v, peak, height)).collect());
    }
    let top = cols
        .iter()
        .map(|c| {
            let d = Waveform::disp(c);
            d[0].max(d[1])
        })
        .max()
        .unwrap_or(255)
        .max(1) as f32;
    let norm = (255. / top).min(4.);
    let column = |c: &[u8; 8]| {
        let v = Waveform::disp(c).map(|v| (v as f32 * norm).min(255.) as u8);
        let (h, c) = crate::ui_player::wave_bars(mode, v)[0];
        [(h * height, c), BLANK, BLANK]
    };
    Small::Columns(cols.iter().map(column).collect())
}

// WidgetLoudView prepares its overview as a 1200 by 25 image. Rasterise
// once on the original grid, including partial coverage of edge pixels.
// Scaling the bars themselves to the destination width drops narrow hits.
pub(super) fn band_image(src: &[[u8; 3]]) -> eframe::egui::ColorImage {
    let w = src.len();
    let mut image = eframe::egui::ColorImage::new([w, 25], Color32::TRANSPARENT);
    let peak = band_peak(src);
    for (x, &triple) in src.iter().enumerate() {
        for (h, col) in stacked(triple, peak, 24.) {
            let full = h as usize;
            for i in 0..full {
                image.pixels[(23 - i) * w + x] = col;
            }
            if full < 24 {
                let edge = &mut image.pixels[(23 - full) * w + x];
                *edge = edge_pixel(*edge, col, h - full as f32);
            }
        }
    }
    image
}

// CoreGraphics quantises a vertical line's coverage to 256 steps. Expand
// each channel to 16 bits (v * 257) and keep the high part of each product
// before combining. Rounding after interpolation brightens the edges where
// several bands finish inside a single pixel.
fn edge_pixel(below: Color32, line: Color32, fraction: f32) -> Color32 {
    let alpha = ((fraction * 256.).round() as u32).saturating_sub(1);
    let weighted = |value: u8, weight: u32| (u32::from(value) * 257 * weight) >> 8;
    let at =
        |i: usize| ((weighted(line[i], alpha) + weighted(below[i], 255 - alpha) + 2) >> 8) as u8;
    Color32::from_rgba_premultiplied(at(0), at(1), at(2), at(3))
}

#[derive(Hash)]
enum Source<'a> {
    Bands(&'a [[u8; 3]]),
    Colour(&'a [[u8; 6]], u8),
}

fn picture(ctx: &Context, src: Source<'_>) -> TextureId {
    use eframe::egui::{TextureHandle, TextureOptions};
    use std::hash::{DefaultHasher, Hash, Hasher};
    thread_local! {
        static CACHE: std::cell::RefCell<Vec<(u64,TextureHandle)>>=Default::default();
    }
    let mut hash = DefaultHasher::new();
    src.hash(&mut hash);
    let key = hash.finish();
    CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some((_, texture)) = cache.iter().find(|e| e.0 == key) {
            return texture.id();
        }
        let image = match src {
            Source::Bands(src) => band_image(src),
            Source::Colour(src, mode) => colour_image(src, mode),
        };
        let texture = ctx.load_texture("overview", image, TextureOptions::LINEAR);
        if cache.len() >= 8 {
            drop(cache.remove(0));
        }
        let id = texture.id();
        cache.push((key, texture));
        id
    })
}

// WidgetLoudView::createWholeImage uses the white (high-frequency) part
// as a translucent underlay, and a separate gradient for the body.
fn colour([l, r, low, red, green, blue]: [u8; 6], mode: u8) -> Color32 {
    if mode == 0 {
        let peak = (l as i8).max(r as i8) as i32;
        let index = if peak <= 0 || low > 127 {
            7
        } else {
            (8 * (peak - low as i32) / peak).clamp(0, 7) as usize
        };
        return hex([
            0x106098, 0x1080B8, 0x0890F8, 0x10B8E8, 0x78C0E0, 0x90C0F8, 0x90C0F8, 0xD0E8F8,
        ][index]);
    }
    let levels = [red, green, blue].map(|v| v as i8);
    let peak = levels.into_iter().max().unwrap();
    if peak <= 0 {
        return Color32::WHITE;
    }
    let scale = 1. / peak as f32;
    let [r, g, b] = levels.map(|v| (v as f32 * 255. * scale) as u8);
    Color32::from_rgb(r, g, b)
}

fn colour_level(col: &[u8; 6]) -> i8 {
    (col[3] as i8).max(col[4] as i8).max(col[5] as i8)
}

pub(super) fn colour_image(src: &[[u8; 6]], mode: u8) -> ColorImage {
    let width = src.len();
    let mut img = ColorImage::new([width, 25], Color32::TRANSPARENT);
    let peak = src.iter().map(colour_level).max().unwrap_or(1).max(1) as f32;
    for (x, v) in src.iter().enumerate() {
        let height = colour_level(v) as f32 / peak * 25.;
        let white = v[5] as i8 as f32 / peak * 25.;
        let c = colour(*v, mode);
        for i in 0..height.ceil().min(24.) as usize {
            let offset = i as f32;
            let light = (white - offset).clamp(0., 1.) * 0.5;
            let alpha =
                (height - offset).clamp(0., 1.) * (1. - 0.5 * (offset + 1.5) / (height + 1.));
            let back = light * (1. - alpha);
            let pixel = |v: u8| (v as f32 * alpha + 255. * back).round() as u8;
            img.pixels[(23 - i) * width + x] = Color32::from_rgba_premultiplied(
                pixel(c.r()),
                pixel(c.g()),
                pixel(c.b()),
                pixel(255),
            );
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_edges_blend_over_transparency_and_other_bands() {
        let clear = Color32::TRANSPARENT;
        let white = Color32::WHITE;
        let mid = Color32::from_rgb(255, 166, 0);
        assert_eq!(edge_pixel(clear, white, 0.), clear);
        assert_eq!(edge_pixel(clear, white, 1.), white);
        assert_eq!(edge_pixel(clear, white, 0.5).to_array(), [127; 4]);
        assert_eq!(
            edge_pixel(mid, WAVE_LOW, 0.125).to_array(),
            [224, 156, 27, 255]
        );
        let edge = edge_pixel(clear, white, 0.9375);
        assert_eq!(
            edge_pixel(edge, mid, 0.9375).to_array(),
            [253, 170, 15, 253]
        );
    }
    #[test]
    fn colours_are_normalised_independently_of_whole_track_height() {
        let quiet = [100, 60, 75, 20, 10, 0];
        let loud = [100, 60, 100, 100, 50, 0];
        assert_eq!(colour(quiet, 1), colour(loud, 1));
        assert_eq!(colour(quiet, 0), hex(0x0890F8));
        assert_eq!(colour(loud, 0), hex(0x106098));
        let image = colour_image(&[quiet, loud, [0; 6]], 1);
        let heights: Vec<_> = (0..3)
            .map(|x| {
                image
                    .pixels
                    .iter()
                    .skip(x)
                    .step_by(3)
                    .filter(|p| p.a() != 0)
                    .count()
            })
            .collect();
        assert_eq!(heights, [5, 24, 0]);
    }
}
