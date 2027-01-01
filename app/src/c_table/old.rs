//! The lists as they were drawn before, for the comparison with the C library.

use super::{Column, Look, Row, Sign};
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_feel::{outside, sel_col};
use crate::gui::old::Shape;
use crate::gui::{pos2, vec2, Align2, Rect, Stroke};
use crate::gui::{FontId, Sense};
use crate::ui::Ui;

/// (The names over numbers were at the left in the libraries of other programs.)
pub fn head(ui: &mut Ui, r: Rect, title: &str, columns: &[Column]) {
    let p = ui.painter().with_clip_rect(r);
    let bar = Rect::from_min_max(pos2(r.min.x, r.min.y + 5.0), pos2(r.max.x, r.min.y + 27.0));
    p.rect_filled(bar, 0.0, BG2);
    p.write(pos2(bar.min.x + 10.5, bar.center().y), Align2::LEFT_CENTER, title, FontId::proportional(11.5), WHITE.c());
    if columns.is_empty() {
        return;
    }
    let hr = Rect::from_min_size(pos2(r.min.x, bar.max.y + 4.0), vec2(r.width(), 13.5));
    p.rect_filled(hr, 0.0, BG2);
    let mut x = hr.min.x;
    for c in columns {
        if c.right {
            p.write(pos2(x + c.width - 6.0, hr.center().y), Align2::RIGHT_CENTER, &c.name, FontId::proportional(11.0), WHITE.c());
        } else {
            p.write(pos2(x + 5.0, hr.center().y), Align2::LEFT_CENTER, &c.name, FontId::proportional(11.0), WHITE.c());
        }
        x += c.width;
        p.line_segment([pos2(x - 0.5, hr.min.y + 1.0), pos2(x - 0.5, hr.max.y - 1.0)], Stroke::new(1.0_f32, BG));
    }
}

pub fn rows(ui: &mut Ui, r: Rect, first: u32, columns: &[Column], rows: &[Row], look: &Look) -> Vec<u32> {
    let font = if look.bold { rb_bold(look.size) } else { rb(look.size) };
    let mut clicked = vec![];
    for (n, row) in rows.iter().enumerate() {
        let number = first + n as u32;
        let rr = Rect::from_min_size(pos2(r.min.x, r.min.y + n as f32 * look.height), vec2(r.width(), look.height));
        let resp = crate::c_react::at(ui, rr, ui.id().with(number), Sense::click());
        if resp.clicked() {
            clicked.push(number);
        }
        let _sel_dark = dark_scope(row.selected);
        ui.painter().rect_filled(rr, 0.0, sel_col(resp.id, row.selected, outside(if number % 2 == 1 { BG1 } else { BG2 }), ROW_SEL.c()));
        let mut x = rr.min.x;
        for (n, (c, text)) in columns.iter().zip(&row.cells).enumerate() {
            let cr = Rect::from_min_size(pos2(x, rr.min.y), vec2(c.width, rr.height()));
            let p = ui.painter().with_clip_rect(cr.shrink2(vec2(3.0, 0.0)));
            let color = if row.missing { OFF.c() } else { TEXT.c() };
            if look.sign_column == Some(n) {
                sign(&p, cr, row.sign);
            } else if c.right {
                p.write(pos2(cr.max.x - 6.0, cr.center().y), Align2::RIGHT_CENTER, text, font.clone(), color);
            } else {
                p.write(pos2(cr.min.x + 6.0, cr.center().y), Align2::LEFT_CENTER, text, font.clone(), color);
            }
            x += c.width;
        }
    }
    clicked
}

fn sign(p: &crate::gui::old::Painter, cr: Rect, sign: Sign) {
    let c = cr.center();
    let deck = |number: &str, active: bool| {
        let br = Rect::from_center_size(c, vec2(13.0, 11.0));
        p.rect_filled(br, 1.5, if active { BLUE.c() } else { gy(0x505050) });
        crate::painter::Painter::of(p).write(br.center(), Align2::CENTER_CENTER, number, caps(8.0), WHITE.c());
    };
    match sign {
        Sign::None => {}
        Sign::Deck1 => deck("1", false),
        Sign::Deck2 => deck("2", false),
        Sign::Deck1Plays => deck("1", true),
        Sign::Deck2Plays => deck("2", true),
        Sign::Loop => {
            p.rect_stroke(Rect::from_center_size(c, vec2(11.0, 7.0)), 3.5, Stroke::new(1.2_f32, TREE_ICON), egui::StrokeKind::Inside);
        }
        Sign::Once => {
            p.line_segment([c + vec2(-5.0, 0.0), c + vec2(2.0, 0.0)], Stroke::new(1.2_f32, TREE_ICON));
            p.add(Shape::convex_polygon(vec![c + vec2(1.0, -3.5), c + vec2(5.5, 0.0), c + vec2(1.0, 3.5)], TREE_ICON, Stroke::NONE));
        }
        Sign::Tick => {
            p.add(Shape::line(vec![c + vec2(-4.0, 0.0), c + vec2(-1.0, 3.0), c + vec2(4.5, -3.5)], Stroke::new(1.6_f32, WHITE)));
        }
    }
}
