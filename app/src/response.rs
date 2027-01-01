//! What a control tells in one picture: where it is, and what the mouse and the keyboard do with it. src/c_react.rs fills
//! it in.
//!
//! In the tests it has the one of egui with it, so that the drawings of before can use that.

use crate::input::Seen as _;
use crate::style::{Style, WidgetVisuals};
use crate::context::Context;
use crate::gui::{Id, LayerId, PointerButton, Pos2, Rect, Sense, Vec2};

/// What goes on with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub enabled: bool,
    /// The mouse is over it, whatever else goes on.
    pub inside: bool,
    /// It is what the mouse is for.
    pub hovered: bool,
    /// A button was pressed on it, and still is.
    pub held: bool,
    /// A click of the left button, and of the right one.
    pub left: bool,
    pub right: bool,
    /// The left click was the second or the third in a row.
    pub twice: bool,
    pub thrice: bool,
    /// The keyboard pressed it.
    pub key: bool,
    pub drag_started: bool,
    pub dragged: bool,
    pub drag_stopped: bool,
    /// Its value is another one now.
    pub changed: bool,
}

#[derive(Clone, Debug)]
pub struct Response {
    pub ctx: Context,
    pub layer_id: LayerId,
    pub id: Id,
    pub rect: Rect,
    /// Where the mouse finds it: the part that shows.
    pub interact_rect: Rect,
    pub sense: Sense,
    pub now: Now,
    /// Something was done with it here.
    pub at: Option<Pos2>,
    #[cfg(test)]
    pub egui: egui::Response,
}

impl Response {
    pub fn enabled(&self) -> bool {
        self.now.enabled
    }

    pub fn contains_pointer(&self) -> bool {
        self.now.inside
    }

    pub fn hovered(&self) -> bool {
        self.now.hovered
    }

    pub fn is_pointer_button_down_on(&self) -> bool {
        self.now.held
    }

    /// With the left button, or a key.
    pub fn clicked(&self) -> bool {
        self.now.key || self.now.left
    }

    pub fn secondary_clicked(&self) -> bool {
        self.now.right
    }

    pub fn double_clicked(&self) -> bool {
        self.now.twice
    }

    pub fn triple_clicked(&self) -> bool {
        self.now.thrice
    }

    pub fn drag_started(&self) -> bool {
        self.now.drag_started
    }

    pub fn drag_started_by(&self, button: PointerButton) -> bool {
        self.now.drag_started && self.ctx.seen(|i| i.pointer.button_down(button))
    }

    pub fn dragged(&self) -> bool {
        self.now.dragged
    }

    pub fn drag_stopped(&self) -> bool {
        self.now.drag_stopped
    }

    /// How far the mouse went since the picture before, if it drags this.
    pub fn drag_delta(&self) -> Vec2 {
        if self.now.dragged { self.ctx.seen(|i| i.pointer.delta()) } else { Vec2::ZERO }
    }

    pub fn interact_pointer_pos(&self) -> Option<Pos2> {
        self.at
    }

    pub fn hover_pos(&self) -> Option<Pos2> {
        if self.now.hovered { self.ctx.seen(|i| i.pointer.latest_pos()) } else { None }
    }

    pub fn changed(&self) -> bool {
        self.now.changed
    }

    pub fn mark_changed(&mut self) {
        self.now.changed = true;
        #[cfg(test)]
        self.egui.mark_changed();
    }

    /// For a control whose keys do something else: they do not press it.
    pub fn no_key_press(&mut self) {
        self.now.key = false;
        #[cfg(test)]
        self.egui.flags.remove(egui::response::Flags::FAKE_PRIMARY_CLICKED);
    }

    /// Both as one, with the name of the first.
    pub fn union(&self, other: Response) -> Response {
        let (a, b) = (self.now, other.now);
        Response {
            ctx: other.ctx,
            layer_id: self.layer_id,
            id: self.id,
            rect: self.rect.union(other.rect),
            interact_rect: self.interact_rect.union(other.interact_rect),
            sense: self.sense | other.sense,
            now: Now {
                enabled: a.enabled || b.enabled,
                inside: a.inside || b.inside,
                hovered: a.hovered || b.hovered,
                held: a.held || b.held,
                left: a.left || b.left,
                right: a.right || b.right,
                twice: a.twice || b.twice,
                thrice: a.thrice || b.thrice,
                key: a.key || b.key,
                drag_started: a.drag_started || b.drag_started,
                dragged: a.dragged || b.dragged,
                drag_stopped: a.drag_stopped || b.drag_stopped,
                changed: a.changed || b.changed,
            },
            at: self.at.or(other.at),
            #[cfg(test)]
            egui: self.egui.union(other.egui),
        }
    }

    /// The colours of `style` for what goes on with it.
    pub fn look<'a>(&self, style: &'a Style) -> &'a WidgetVisuals {
        let w = &style.visuals.widgets;
        if !self.sense.interactive() {
            &w.noninteractive
        } else if self.now.held || self.clicked() || crate::focus::has(&self.ctx, self.id) {
            &w.active
        } else if self.now.hovered {
            &w.hovered
        } else {
            &w.inactive
        }
    }
}

/// What the drawings of before ask that the program does not.
#[cfg(test)]
impl std::ops::Deref for Response {
    type Target = egui::Response;

    fn deref(&self) -> &egui::Response {
        &self.egui
    }
}

#[cfg(test)]
impl Now {
    pub fn of(r: &egui::Response) -> Now {
        Now {
            enabled: r.enabled(),
            inside: r.contains_pointer(),
            hovered: r.hovered(),
            held: r.is_pointer_button_down_on(),
            left: r.clicked_by(crate::gui::PointerButton::Primary.into()),
            right: r.clicked_by(crate::gui::PointerButton::Secondary.into()),
            twice: r.double_clicked(),
            thrice: r.triple_clicked(),
            key: r.flags.contains(egui::response::Flags::FAKE_PRIMARY_CLICKED),
            drag_started: r.drag_started(),
            dragged: r.dragged(),
            drag_stopped: r.drag_stopped(),
            changed: r.changed(),
        }
    }
}

#[cfg(test)]
impl From<egui::Response> for Response {
    fn from(r: egui::Response) -> Response {
        Response { ctx: Context::of(&r.ctx), layer_id: r.layer_id.into(), id: r.id.into(), rect: r.rect.into(), interact_rect: r.interact_rect.into(), sense: r.sense.into(), now: Now::of(&r), at: r.interact_pointer_pos.map(Into::into), egui: r }
    }
}
