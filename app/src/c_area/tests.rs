use super::*;
use crate::c_button::tests::{missing, shapes_in};
use crate::theme::hex;
use egui::{self, vec2, Event, Modifiers, MouseWheelUnit, PointerButton, RawInput, ViewportId, ViewportInfo};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

#[derive(Clone, Copy, Debug)]
struct Case {
    across: bool,
    count: usize,
    rows: bool,
    shrinks: [bool; 2],
    bar: u8,
    /// 0: as everywhere, 1: that of the lists, 2: that of the dialogs
    style: u8,
    most: Option<f32>,
    /// Another one in it, that scrolls the other way.
    nested: bool,
    enabled: bool,
}

fn style(ui: &mut Ui, n: u8) {
    match n {
        1 => crate::ui_browser_ext::bar_style(ui),
        2 => {
            let s = &mut ui.spacing_mut().scroll;
            (s.floating, s.bar_width, s.bar_inner_margin, s.bar_outer_margin, s.foreground_color) = (false, 6.0, 1.0, 5.0, false);
        }
        _ => {}
    }
}

/// What is in it: boxes, that light up and can be clicked. `to` is one that should show.
fn content(ui: &mut Ui, c: &Case, range: Range<usize>, to: Option<usize>, clicked: &mut Vec<usize>, mine: bool) {
    let mut add = |ui: &mut Ui| {
        for i in range.clone() {
            let size = if c.across { vec2(60.0, 40.0) } else { vec2(if i % 7 == 3 { 150.0 } else { 90.0 }, 18.0) };
            let (r, resp) = ui.allocate_exact_size(size, Sense::click());
            ui.painter().rect_filled(r, 0.0, hex(if resp.hovered() { 0x3377AA } else { 0x202020 + (i % 5) as u32 * 0x101010 }));
            if resp.clicked() {
                clicked.push(i);
            }
            if to == Some(i) {
                if mine {
                    reveal(ui, r);
                } else {
                    ui.egui(|ui| ui.scroll_to_rect(r, None));
                }
            }
        }
    };
    if c.across {
        ui.horizontal(add);
    } else {
        add(ui);
    }
}

type Seen = (Vec<usize>, Vec<[f32; 3]>);

fn old(ui: &mut Ui, c: &Case, at: Option<f32>, to: Option<usize>, seen: &mut Seen) {
    use egui::scroll_area::ScrollBarVisibility::*;
    let mut a = if c.across { egui::ScrollArea::horizontal() } else { egui::ScrollArea::vertical() };
    a = a.id_salt("x").auto_shrink(c.shrinks).scroll_bar_visibility([VisibleWhenNeeded, AlwaysVisible, AlwaysHidden][c.bar as usize]);
    if let Some(m) = c.most {
        a = a.max_height(m);
    }
    if let Some(at) = at {
        a = if c.across { a.horizontal_scroll_offset(at) } else { a.vertical_scroll_offset(at) };
    }
    let out = if c.nested {
        let inner = Case { across: !c.across, nested: false, rows: false, most: None, ..*c };
        ui.egui(|ui| a.show(ui, |ui| Ui::within(ui, |ui| old(ui, &inner, None, to, seen)))).into_parts()
    } else if c.rows {
        ui.egui(|ui| a.show_rows(ui, 18.0, c.count, |ui, range| Ui::within_rows(ui, range.start, |ui| content(ui, c, range, to, &mut seen.0, false)))).into_parts()
    } else {
        ui.egui(|ui| a.show(ui, |ui| Ui::within(ui, |ui| content(ui, c, 0..c.count, to, &mut seen.0, false)))).into_parts()
    };
    let d = usize::from(!c.across);
    seen.1.push([out.0[d], out.1.x, out.1.y]);
}

trait Parts {
    fn into_parts(self) -> (Vec2, Vec2);
}

impl<R> Parts for egui::scroll_area::ScrollAreaOutput<R> {
    fn into_parts(self) -> (Vec2, Vec2) {
        (self.state.offset, self.content_size)
    }
}

fn new(ui: &mut Ui, c: &Case, at: Option<f32>, to: Option<usize>, seen: &mut Seen) {
    let mut a = if c.across { ScrollArea::horizontal() } else { ScrollArea::vertical() };
    a = a.id_salt("x").auto_shrink(c.shrinks);
    a = match c.bar {
        0 => a,
        1 => a.always_bar(),
        _ => a.no_bar(),
    };
    if let Some(m) = c.most {
        a = a.max_height(m);
    }
    if let Some(at) = at {
        a = a.scroll_to(at);
    }
    let out = if c.nested {
        let inner = Case { across: !c.across, nested: false, rows: false, most: None, ..*c };
        a.show(ui, |ui| new(ui, &inner, None, to, seen))
    } else if c.rows {
        a.show_rows(ui, 18.0, c.count, |ui, range| content(ui, c, range, to, &mut seen.0, true))
    } else {
        a.show(ui, |ui| content(ui, c, 0..c.count, to, &mut seen.0, true))
    };
    seen.1.push([out.at, out.content_size.x, out.content_size.y]);
}

/// The same content, wheel, drags and clicks for the one of egui and for ours.
#[test]
fn as_before() {
    let (mut pictures, mut scrolled, mut clicks, mut beside) = (0, 0, 0, 0);
    let mut wrong: Vec<String> = vec![];
    'cases: for seed in 0..240 {
        let rng = &mut StdRng::seed_from_u64(seed);
        let across = rng.gen_bool(0.3);
        let c = Case {
            across,
            // (With more the handle is longer than it should be, and then it no longer jumps when it is pressed at its end.)
            // Of nothing egui shows a short handle, half over the edge, if there is always a bar.
            count: [0, 2, 9, 40, 90][rng.gen_range(0..5)],
            rows: !across && rng.gen_bool(0.5),
            shrinks: [rng.gen_bool(0.5), rng.gen_bool(0.5)],
            bar: rng.gen_range(0..3),
            style: rng.gen_range(0..3),
            most: (!across && rng.gen_bool(0.3)).then_some(90.0),
            nested: rng.gen_bool(0.2),
            enabled: rng.gen_bool(0.9),
        };
        let c = Case { count: if c.bar == 1 { c.count.max(2) } else { c.count }, ..c };
        let scale = [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)];
        let r = Rect::from_min_size(egui::pos2(12.0, 9.0), vec2(170.0, 150.0));
        let both = [Context::default(), Context::default()];
        both.iter().for_each(crate::theme::apply);
        let mut trail: Vec<String> = vec![];
        let mut before: Vec<[f32; 3]> = vec![];
        let mut time = 0.0;
        let mut mouse = r.center();
        for step in 0..14 {
            let any = |rng: &mut StdRng| if rng.gen_bool(0.5) { egui::pos2(rng.gen_range(5.0..195.0), rng.gen_range(5.0..170.0)) } else if across { egui::pos2(rng.gen_range(12.0..182.0), rng.gen_range(35.0..160.0)) } else { egui::pos2(rng.gen_range(100.0..182.0), rng.gen_range(9.0..159.0)) };
            let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let mut events: Vec<Vec<Event>> = vec![];
            let (mut at, mut to) = (None, None);
            // (With egui one without a bar keeps its speed at its end, so there that differs.)
            match if c.bar == 2 { [0, 4, 5][rng.gen_range(0..3)] } else { rng.gen_range(0..6) } {
                0 | 1 => {
                    mouse = any(rng);
                    events.push(vec![Event::PointerMoved(mouse)]);
                    let turn = rng.gen_range(-90.0..60.0);
                    for _ in 0..rng.gen_range(1..4) {
                        let delta = if rng.gen_bool(0.3) { vec2(turn, 0.0) } else { vec2(0.0, turn) };
                        events.push(vec![Event::MouseWheel { unit: MouseWheelUnit::Point, delta, modifiers: Modifiers::NONE }]);
                    }
                }
                2 | 3 => {
                    // Pulled along, and let go while it moves or after a rest.
                    mouse = any(rng);
                    events.extend([vec![Event::PointerMoved(mouse)], vec![button(mouse, true)]]);
                    let by = vec2(rng.gen_range(-14.0..14.0), rng.gen_range(-14.0..14.0));
                    for _ in 0..rng.gen_range(0..6) {
                        mouse += by;
                        events.push(vec![Event::PointerMoved(mouse)]);
                    }
                    if rng.gen_bool(0.5) {
                        events.extend([vec![], vec![], vec![]]);
                    }
                    events.push(vec![button(mouse, false)]);
                }
                4 => at = Some(rng.gen_range(-20.0..900.0)),
                _ => to = (c.count > 0).then(|| rng.gen_range(0..c.count)),
            }
            events.extend((0..rng.gen_range(1..9)).map(|_| vec![]));
            for (n, events) in events.into_iter().enumerate() {
                time += 1.0 / 60.0;
                let [a, b] = [0, 1].map(|i| {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 175.0))),
                        viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                        time: Some(time),
                        events: events.clone(),
                        ..Default::default()
                    };
                    let mut seen = Seen::default();
                    let mut after = Rect::NOTHING;
                    let out = both[i].run(input, |ctx| {
                        seen = Seen::default();
                        crate::ui::bare_panel(ctx, |ui| {
                            let mut ui = ui.new_child(UiBuilder::new().max_rect(r));
                            style(&mut ui, c.style);
                            if !c.enabled {
                                ui.disable();
                            }
                            let (at, to) = (at.filter(|_| n == 0), to.filter(|_| n == 0));
                            if i == 0 {
                                old(&mut ui, &c, at, to, &mut seen);
                            } else {
                                new(&mut ui, &c, at, to, &mut seen);
                            }
                            after = ui.allocate_exact_size(vec2(5.0, 5.0), Sense::hover()).0;
                        });
                    });
                    (seen, after, shapes_in(&both[i], out.shapes, scale, true).0)
                });
                let what = format!("seed {seed}, step {step}.{n}, scale {scale}, mouse {mouse:?}, {c:?}");
                trail.push(format!("{step}.{n} at {at:?} to {to:?} {:?} old {:?} new {:?}", events.last(), a.0 .1, b.0 .1));
                let far = |x: f32, y: f32| (x - y).abs() > 0.05;
                // (Of what is hardly there, one of them may be left out.)
                let shows = |v: &egui::epaint::Vertex| v.color.to_array().iter().any(|c| *c > 3);
                let left = [missing(&a.2, &b.2), missing(&b.2, &a.2)].map(|l| l.into_iter().filter(shows).collect::<Vec<_>>());
                let same = a.0 .0 == b.0 .0 && !a.0 .1.iter().zip(&b.0 .1).any(|(x, y)| (0..3).any(|k| far(x[k], y[k]))) && (a.1.min - b.1.min).length() < 0.02 && left.iter().all(Vec::is_empty);
                let press = matches!(events.last(), Some(Event::PointerButton { pressed: true, .. }));
                if !same && press && trail.len() > 1 && b.0 .1.iter().zip(&before).all(|(x, y)| !far(x[0], y[0])) {
                    // A press just beside the handle no longer moves it.
                    beside += 1;
                    continue 'cases;
                }
                before = b.0 .1.clone();
                if !same {
                    let place = |v: &Vec<egui::epaint::Vertex>| v.iter().fold(Rect::NOTHING, |r, v| r.union(Rect::from_min_max(v.pos, v.pos)));
                    wrong.push(format!("{}\n{what}: {:?} {:?}, after {:?} {:?}, left {} {:?} {} {:?}", trail[trail.len().saturating_sub(6)..].join("\n"), a.0, b.0, a.1.min, b.1.min, left[0].len(), place(&left[0]), left[1].len(), place(&left[1])));
                    continue 'cases;
                }
                pictures += 1;
                scrolled += usize::from(b.0 .1.iter().any(|x| x[0] > 0.0));
                clicks += b.0 .0.len();
            }
        }
    }
    println!("{pictures} pictures, {scrolled} scrolled, {clicks} clicks, {beside} beside");
    assert!(wrong.is_empty(), "{} of 240 wrong:\n{}", wrong.len(), wrong[..wrong.len().min(8)].join("\n"));
    assert!(scrolled > 2000 && clicks > 20 && beside < 10);
}
