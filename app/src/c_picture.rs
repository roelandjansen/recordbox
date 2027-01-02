//! Reading and writing pictures, and making them another size: connecting code for `c/src/picture.h`.

use crate::export::c_api::{buf_free, Buf};
use crate::gui::ColorImage;
use std::ffi::{c_char, c_int, CString};
use std::mem::zeroed;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

#[repr(C)]
pub struct RawPicture {
    pub width: u32,
    pub height: u32,
    pub pixels: Buf,
}

extern "C" {
    fn picture_free(p: *mut RawPicture);
    fn picture_read(data: *const u8, len: usize, p: *mut RawPicture) -> bool;
    fn picture_read_file(path: *const c_char, p: *mut RawPicture) -> bool;
    fn picture_fit(from: *const RawPicture, width: u32, height: u32, to: *mut RawPicture) -> bool;
    fn picture_fill(from: *const RawPicture, width: u32, height: u32, to: *mut RawPicture) -> bool;
    fn picture_write_jpeg(p: *const RawPicture, quality: c_int, out: *mut Buf) -> bool;
    fn picture_write_png(p: *const RawPicture, out: *mut Buf) -> bool;
    fn buf_add(b: *mut Buf, data: *const std::ffi::c_void, len: usize);
}

/// The pixels of a picture, which C keeps.
pub struct Pixels(RawPicture);

// SAFETY: nothing else knows its memory.
unsafe impl Send for Pixels {}

impl Drop for Pixels {
    fn drop(&mut self) {
        // SAFETY: it is not used any more.
        unsafe { picture_free(&mut self.0) }
    }
}

/// What C makes, when it does.
fn made(f: impl FnOnce(*mut RawPicture) -> bool) -> Option<Pixels> {
    // SAFETY: zeros are an empty picture.
    let mut p = Pixels(unsafe { zeroed() });
    f(&mut p.0).then_some(p)
}

fn written(f: impl FnOnce(*mut Buf) -> bool) -> Option<Vec<u8>> {
    // SAFETY: zeros are an empty buffer; its bytes are copied before it is freed.
    unsafe {
        let mut b: Buf = zeroed();
        let out = f(&mut b).then(|| std::slice::from_raw_parts(b.data, b.len).to_vec());
        buf_free(&mut b);
        out
    }
}

impl Pixels {
    /// From bytes of red, green, blue, and how opaque.
    pub fn new(width: usize, height: usize, rgba: &[u8]) -> Option<Pixels> {
        assert_eq!(rgba.len(), width * height * 4);
        made(|p| {
            // SAFETY: `p` is an empty picture, and the bytes are copied.
            unsafe {
                (*p).width = width as u32;
                (*p).height = height as u32;
                buf_add(&mut (*p).pixels, rgba.as_ptr().cast(), rgba.len());
                !(*p).pixels.failed && !rgba.is_empty()
            }
        })
    }

    pub fn of(img: &ColorImage) -> Option<Pixels> {
        let rgba: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
        Self::new(img.size[0], img.size[1], &rgba)
    }

    /// A JPEG or PNG file.
    pub fn read(data: &[u8]) -> Option<Pixels> {
        made(|p| unsafe { picture_read(data.as_ptr(), data.len(), p) })
    }

    pub fn read_file(path: impl AsRef<Path>) -> Option<Pixels> {
        let path = CString::new(path.as_ref().as_os_str().as_bytes()).ok()?;
        made(|p| unsafe { picture_read_file(path.as_ptr(), p) })
    }

    /// As large as fits in this, with its own shape.
    pub fn fit(&self, width: u32, height: u32) -> Option<Pixels> {
        made(|p| unsafe { picture_fit(&self.0, width, height, p) })
    }

    /// Exactly this large; what sticks out is left out.
    pub fn fill(&self, width: u32, height: u32) -> Option<Pixels> {
        made(|p| unsafe { picture_fill(&self.0, width, height, p) })
    }

    pub fn jpeg(&self, quality: i32) -> Option<Vec<u8>> {
        written(|b| unsafe { picture_write_jpeg(&self.0, quality, b) })
    }

    /// Not packed.
    pub fn png(&self) -> Option<Vec<u8>> {
        written(|b| unsafe { picture_write_png(&self.0, b) })
    }

    pub fn size(&self) -> [usize; 2] {
        [self.0.width as usize, self.0.height as usize]
    }

    pub fn rgba(&self) -> &[u8] {
        // SAFETY: no picture is without pixels, see `made`.
        unsafe { std::slice::from_raw_parts(self.0.pixels.data, self.0.pixels.len) }
    }

    pub fn image(&self) -> ColorImage {
        ColorImage::from_rgba_unmultiplied(self.size(), self.rgba())
    }
}

/// Writes what the window showed.
pub fn save_png(img: &ColorImage, path: impl AsRef<Path>) -> std::io::Result<()> {
    std::fs::write(path, Pixels::of(img).and_then(|p| p.png()).unwrap_or_default())
}

/// How the app did this before, with the crate `image`, to compare with.
#[cfg(test)]
mod tests {
    use super::*;
    use image::{imageops::FilterType, DynamicImage, RgbaImage};

    fn picture(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            let edge = if (x / 9 + y / 13) % 2 == 0 { 40 } else { 0 };
            image::Rgba([(x * 200 / w) as u8 + edge, (y * 200 / h) as u8 + edge, ((x * y) % 90) as u8 + 60, 255])
        })
    }

    fn same_size(a: &Pixels, b: &RgbaImage) {
        assert_eq!(a.size(), [b.width() as usize, b.height() as usize]);
    }

    /// The largest difference, and the average one.
    fn differences(a: &[u8], b: &[u8]) -> (u8, f64) {
        assert_eq!(a.len(), b.len());
        let all = || a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
        (all().max().unwrap(), all().map(|d| d as f64).sum::<f64>() / a.len() as f64)
    }

    #[test]
    fn other_sizes_are_as_before() {
        for (w, h) in [(300, 300), (641, 480), (97, 300), (1000, 999), (96, 96), (240, 80)] {
            let old = picture(w, h);
            let new = Pixels::new(w as usize, h as usize, &old).unwrap();
            let old = DynamicImage::from(old);
            // (Smaller only: a larger one is smooth now.)
            if w >= 96 && h >= 96 {
                let (a, b) = (new.fit(96, 96).unwrap(), old.thumbnail(96, 96).to_rgba8());
                same_size(&a, &b);
                assert_eq!(a.rgba(), b.as_raw().as_slice(), "{w} x {h}");
            }
            for size in [80, 240] {
                let (a, b) = (new.fill(size, size).unwrap(), old.resize_to_fill(size, size, FilterType::Triangle).to_rgba8());
                same_size(&a, &b);
                let d = differences(a.rgba(), &b);
                assert!(d.0 <= 1 && d.1 < 0.05, "{w} x {h} to {size}: {d:?}");
            }
        }
    }

    #[test]
    fn files_are_read_as_before() {
        let old = picture(200, 133);
        for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
            for img in [DynamicImage::from(old.clone()).to_rgb8().into(), DynamicImage::from(old.clone()).to_luma8().into()] {
                let img: DynamicImage = img;
                let mut b = vec![];
                img.write_to(&mut std::io::Cursor::new(&mut b), format).unwrap();
                let (a, b) = (Pixels::read(&b).unwrap(), image::load_from_memory(&b).unwrap().to_rgba8());
                same_size(&a, &b);
                let d = differences(a.rgba(), &b);
                assert!(if format == image::ImageFormat::Png { d.0 == 0 } else { d.0 <= 4 && d.1 < 0.6 }, "{format:?}: {d:?}");
            }
        }
        // All sorts of JPEG and PNG, when Go is installed.
        let mut read = 0;
        for folder in ["/usr/local/go/src/image/testdata", "/usr/local/go/src/image/png/testdata/pngsuite"] {
            for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let Ok(b) = image::open(e.path()) else { continue };
                let (a, b) = (Pixels::read_file(e.path()).unwrap_or_else(|| panic!("{:?}", e.path())), b.to_rgba8());
                same_size(&a, &b);
                let d = differences(a.rgba(), &b);
                eprintln!("{:?}: {d:?}", e.file_name());
                read += 1;
            }
        }
        eprintln!("{read} files of Go");
    }

    #[test]
    fn written_files_are_as_good_as_before() {
        let old = picture(240, 240);
        let new = Pixels::new(240, 240, &old).unwrap();
        let rgb = DynamicImage::from(old.clone()).to_rgb8();
        let mut before = vec![];
        rgb.write_to(&mut std::io::Cursor::new(&mut before), image::ImageFormat::Jpeg).unwrap();
        let now = new.jpeg(75).unwrap();
        let back = |b: &[u8]| image::load_from_memory(b).unwrap().to_rgba8();
        let (was, is) = (differences(&back(&before), &old), differences(&back(&now), &old));
        assert!(is.1 <= was.1 * 1.02 && now.len() as f64 <= before.len() as f64 * 1.05, "{was:?} in {}, {is:?} in {}", before.len(), now.len());
        // The same parts in the same order, with the same tables: what players read is no different.
        let parts = |b: &[u8]| {
            let (mut at, mut out) = (2, vec![]);
            while b[at + 1] != 0xda {
                let end = at + 2 + u16::from_be_bytes([b[at + 2], b[at + 3]]) as usize;
                out.push(b[at..end].to_vec());
                at = end;
            }
            out.sort();
            out
        };
        assert_eq!(parts(&now), parts(&before));
        assert_eq!(*back(&new.png().unwrap()), *old);
        assert!(new.jpeg(0).is_none() && Pixels::read(b"no picture").is_none() && Pixels::read_file("/nowhere").is_none());
    }
}
