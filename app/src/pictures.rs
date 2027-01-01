//! The pictures that meshes can show: covers, waveforms, the logo and the letters. Their pixels go to the windows
//! (c/ui/draw.c), which keep them until the last `Picture` of one is dropped.

use crate::keep::Keep as _;
use crate::gui::{ColorImage, Id, TextureId, Vec2};
use crate::context::Context;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// What the windows do not know yet.
#[derive(Default)]
pub struct News {
    pub changes: Vec<Change>,
    pub gone: Vec<u64>,
}

pub struct Change {
    pub id: u64,
    pub image: ColorImage,
    /// Where it goes in a picture that is there; without it this is a new one.
    pub at: Option<[usize; 2]>,
    pub smooth: bool,
}

type Shared = Arc<Mutex<News>>;

fn shared(ctx: &Context) -> Shared {
    ctx.kept(|d| d.get_or::<Shared>(Id::new("pictures"), Default::default).clone())
}

/// All that is new since the last time.
pub fn news(ctx: &Context) -> News {
    std::mem::take(&mut shared(ctx).lock())
}

struct Inner {
    id: u64,
    size: [usize; 2],
    news: Shared,
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.news.lock().gone.push(self.id);
    }
}

#[derive(Clone)]
pub struct Picture(Arc<Inner>);

impl Picture {
    /// `smooth`: mixes pixels where it is drawn larger or smaller.
    pub fn new(ctx: &Context, image: ColorImage, smooth: bool) -> Picture {
        // (0 stands for no picture.)
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let (id, news) = (NEXT.fetch_add(1, Ordering::Relaxed), shared(ctx));
        let size = image.size;
        news.lock().changes.push(Change { id, image, at: None, smooth });
        Picture(Arc::new(Inner { id, size, news }))
    }

    /// Changes the part with its left top at `at`.
    pub fn change(&self, at: [usize; 2], image: ColorImage) {
        self.0.news.lock().changes.push(Change { id: self.0.id, image, at: Some(at), smooth: true });
    }

    /// What a mesh shows it by.
    pub fn id(&self) -> TextureId {
        TextureId::User(self.0.id)
    }

    /// In pixels.
    pub fn size(&self) -> Vec2 {
        Vec2::from(self.0.size.map(|s| s as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn tells_what_is_new() {
        let ctx = Context::default();
        let image = |w, h| ColorImage::new([w, h], Color32::WHITE);
        let a = Picture::new(&ctx, image(3, 2), true);
        let b = Picture::new(&ctx, image(1, 1), false);
        a.change([1, 0], image(2, 1));
        assert!(a.id() != b.id() && a.id() != TextureId::default() && a.size() == egui::vec2(3.0, 2.0));
        let n = news(&ctx);
        let seen: Vec<_> = n.changes.iter().map(|c| (TextureId::User(c.id), c.image.size, c.at, c.smooth)).collect();
        assert_eq!(seen, [(a.id(), [3, 2], None, true), (b.id(), [1, 1], None, false), (a.id(), [2, 1], Some([1, 0]), true)]);
        assert!(n.gone.is_empty());
        // Gone with the last of its handles, once.
        let more = a.clone();
        drop(a);
        assert!(news(&ctx).gone.is_empty());
        let id = more.id();
        drop(more);
        let n = news(&ctx);
        assert!(n.changes.is_empty() && n.gone.iter().map(|g| TextureId::User(*g)).eq([id]));
        assert!(news(&ctx).gone.is_empty());
        // Another context knows nothing of it.
        assert!(news(&Context::default()).changes.is_empty());
    }
}
