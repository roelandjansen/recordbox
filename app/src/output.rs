//! What the program asks of its windows besides the picture: the form of the mouse's cursor, text for the clipboard, where
//! somebody types, and what is to be done with the window itself. src/windows.rs takes it after each picture.

use crate::wake::Again as _;
use crate::keep::Keep as _;
use crate::context::Context;
use crate::gui::{CursorIcon, Id, Rect, Vec2, ViewportId};
use std::collections::HashMap;


/// What a window can be asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Close,
    /// Not after all, although somebody wants to close it.
    CancelClose,
    Size(Vec2),
    MinSize(Vec2),
    Fullscreen(bool),
    Minimized(bool),
    /// In front of the others, with the keyboard.
    Focus,
    /// A picture of it, that comes with the input of a next one; with what it is for.
    Screenshot(crate::gui::UserData),
}

/// What a window is asked in one picture.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Asked {
    pub cursor: CursorIcon,
    /// The text field that is typed in, for the window of an input method.
    pub typing: Option<Rect>,
    /// For the clipboard.
    pub copied: Option<String>,
    pub commands: Vec<Command>,
}

type All = HashMap<ViewportId, Asked>;

fn with<R>(ctx: &Context, window: ViewportId, f: impl FnOnce(&mut Asked) -> R) -> R {
    ctx.kept(|k| f(k.get_or(Id::new("output"), All::default).entry(window).or_default()))
}

/// Forgets the cursor and the typing of the picture before.
pub fn install(ctx: &Context) {
    ctx.at_begin(|ctx| {
        with(ctx, ctx.viewport_id(), |a| {
            a.cursor = CursorIcon::Default;
            a.typing = None;
        })
    });
}

/// What was asked of a window since this was done before; from then on nothing is.
pub fn take(ctx: &Context, window: ViewportId) -> Asked {
    with(ctx, window, std::mem::take)
}

pub trait Output {
    /// The form of the cursor for as long as this is called in each picture.
    fn cursor(&self, icon: CursorIcon);
    fn copy(&self, text: String);
    /// Somebody types there.
    fn types_at(&self, r: Rect);
    /// Any thread may ask.
    fn window(&self, command: Command);
}

impl Output for Context {
    fn cursor(&self, icon: CursorIcon) {
        with(self, self.viewport_id(), |a| a.cursor = icon);
        // (The tests compare with controls of egui.)
        #[cfg(test)]
        self.set_cursor_icon(icon.into());
    }

    fn copy(&self, text: String) {
        #[cfg(test)]
        self.copy_text(text.clone());
        with(self, self.viewport_id(), |a| a.copied = Some(text));
    }

    fn types_at(&self, r: Rect) {
        with(self, self.viewport_id(), |a| a.typing = Some(r));
        #[cfg(test)]
        self.output_mut(|o| o.ime = Some(egui::output::IMEOutput { rect: r.into(), cursor_rect: r.into() }));
    }

    fn window(&self, command: Command) {
        let id = self.viewport_id();
        with(self, id, |a| a.commands.push(command));
        self.again();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::{pos2};
    use crate::gui::RawInput;

    #[test]
    fn asks_once() {
        let ctx = Context::default();
        install(&ctx);
        let asked = |f: &dyn Fn(&Context)| {
            let _ = ctx.run(RawInput::default(), |ctx| f(ctx));
            take(&ctx, ViewportId::ROOT)
        };
        let r = Rect::from_min_max(pos2(1.0, 2.0), pos2(3.0, 4.0));
        let all = asked(&|ctx| {
            ctx.cursor(CursorIcon::Text);
            ctx.cursor(CursorIcon::ResizeHorizontal);
            ctx.types_at(r);
            ctx.copy("one".into());
            ctx.copy("two".into());
            ctx.window(Command::Fullscreen(true));
            ctx.window(Command::Close);
        });
        assert_eq!(all, Asked { cursor: CursorIcon::ResizeHorizontal, typing: Some(r), copied: Some("two".into()), commands: vec![Command::Fullscreen(true), Command::Close] });
        assert_eq!(asked(&|_| ()), Asked::default());

        // Two pictures before the window looks: the cursor is that of the last, and no command is lost.
        let _ = ctx.run(RawInput::default(), |ctx| {
            ctx.cursor(CursorIcon::Text);
            ctx.window(Command::Close);
        });
        assert_eq!(asked(&|_| ()), Asked { commands: vec![Command::Close], ..Default::default() });

        // From another thread, and between pictures, which then asks for one.
        let asks = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n = asks.clone();
        ctx.set_request_repaint_callback(move |_| {
            n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        // (Not when one is on its way already.)
        (0..3).for_each(|_| assert_eq!(asked(&|_| ()), Asked::default()));
        assert_eq!(asks.swap(0, std::sync::atomic::Ordering::Relaxed), 0);
        let other = ctx.clone();
        std::thread::spawn(move || other.window(Command::Focus)).join().unwrap();
        assert!(asks.load(std::sync::atomic::Ordering::Relaxed) > 0);
        assert_eq!(take(&ctx, ViewportId::ROOT).commands, [Command::Focus]);
    }
}
