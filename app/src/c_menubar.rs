//! The titles of the menus, from the C library (c/ui/menubar.h).

use crate::c_controls::Area;
use crate::c_panel::{show, Pictures, RawPanel};
use crate::ui::Ui;

#[repr(C)]
struct Title {
    s: *const u8,
    length: usize,
}

extern "C" {
    fn menubar_show(p: *mut RawPanel, r: Area, titles: *const Title, n: u32);
}

/// Draws them, and shows the menu that is open; `menu` puts the items in that of title `n`.
pub fn bar(ui: &Ui, names: &[&str], mut menu: impl FnMut(&mut Ui, usize)) {
    let titles: Vec<Title> = names.iter().map(|n| Title { s: n.as_ptr(), length: n.len() }).collect();
    for n in 0..names.len() {
        // SAFETY: the names live until it returns, and there is an n-th one.
        let controls = show(ui, &Pictures::default(), |p, r| unsafe { menubar_show(p, r, titles.as_ptr(), n as u32) }).1;
        if let Some(title) = controls.get(n as u32 + 1) {
            crate::c_menu::under(ui, title, |ui| menu(ui, n));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_menu::{tests as old, Items};
    use egui::{self, pos2, vec2, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const NAMES: [&str; 6] = ["File", "Edit", "View", "Track", "Playlist", "Help"];

    fn items(ui: &mut Ui, n: usize, chosen: &mut Vec<String>) {
        for i in 0..n + 2 {
            let name = format!("{} {i}", NAMES[n]);
            if ui.item(&name).clicked() {
                chosen.push(name);
                ui.close_menus();
            }
        }
    }

    /// The same mouse, and Tab, Enter and Escape, on the old bar and this one: triangles, letters, what is chosen.
    #[test]
    fn same_as_before() {
        let (mut chosen, mut open, mut letters) = (0, 0, 0);
        for seed in 0..60 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let (scale, names) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], &NAMES[..rng.gen_range(3..7)]);
            let both = [Context::default(), Context::default()];
            for c in &both {
                crate::theme::apply(c);
                c.tessellation_options_mut(|o| o.prerasterized_discs = false);
            }
            let (mut at, mut is_open, mut time) = (Pos2::ZERO, false, 0.0);
            for step in 0..150 {
                let mut events = vec![];
                let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                match step % 3 {
                    0 => {
                        // Often to an item of the open menu, or else mostly to a title.
                        at = match rng.gen_range(0..4) {
                            0 | 1 if is_open => pos2(at.x + rng.gen_range(0.0..12.0), rng.gen_range(28.0..100.0)),
                            0 => pos2(rng.gen_range(0.0..330.0), rng.gen_range(22.0..160.0)),
                            _ => pos2(rng.gen_range(0.0..330.0), rng.gen_range(0.0..22.0)),
                        };
                        events.push(Event::PointerMoved(at));
                    }
                    1 if rng.gen() => events.push(button(true)),
                    2 => events.push(button(false)),
                    _ => {
                        let key = [Key::Tab, Key::Enter, Key::Escape][rng.gen_range(0..3)];
                        events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
                    }
                }
                time += [0.02, 0.2][rng.gen_range(0..2)];
                let [a, b] = [0, 1].map(|i| {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(700.0, 300.0))),
                        viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                        time: Some(time),
                        events: events.clone(),
                        ..Default::default()
                    };
                    let (mut chosen, mut open) = (vec![], None);
                    let out = both[i].run(input, |ctx| {
                        egui::TopBottomPanel::top("menubar").exact_height(22.0).show_separator_line(false).frame(egui::Frame::NONE).show(ctx, |ui| Ui::within(ui, |ui| {
                            let mut menu = |ui: &mut Ui, n| {
                                open = Some(n);
                                items(ui, n, &mut chosen);
                            };
                            if i == 1 {
                                return bar(ui, names, menu);
                            }
                            old::bar(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                ui.spacing_mut().button_padding.x = 7.0;
                                ui.add_space(9.0);
                                for (n, name) in names.iter().enumerate() {
                                    old::title(ui, *name, |ui| menu(ui, n));
                                }
                            });
                        }));
                    });
                    let (flat, letters) = shapes(&both[i], out.shapes, scale);
                    (chosen, open, flat, letters)
                });
                let what = format!("seed {seed}, step {step}, scale {scale}, {at:?}, {events:?}");
                assert_eq!((&a.0, a.1), (&b.0, b.1), "{what}");
                assert_eq!(a.3, b.3, "{what}");
                let left = missing(&a.2, &b.2);
                assert!(a.2.len() == b.2.len() && left.is_empty(), "{} {} {left:?} {what}", a.2.len(), b.2.len());
                is_open = a.1.is_some();
                chosen += a.0.len();
                open += is_open as usize;
                letters += a.3.len() / 4;
            }
        }
        println!("{chosen} items chosen, a menu open in {open} pictures, {letters} letters");
        assert!(chosen > 30 && open > 1000);
    }
}
