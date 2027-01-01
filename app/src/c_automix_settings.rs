//! The settings of Automix, drawn by the C library (c/ui/automix_settings.h), with the list to choose from over them.

use crate::input::Seen as _;
use crate::app::App;
use crate::c_controls::{area, Area};
use crate::c_dialog::Dialog;
use crate::c_panel::{rect, show, Pictures, RawPanel};
use crate::theme::BG2;
use crate::ui_kit as kit;
use crate::gui::{vec2, Color32, Rect, Sense, UiBuilder, Vec2};

const SIZE: Vec2 = vec2(504.0, 266.0);
const CROSSFADE: u32 = 3;
const OK: u32 = 4;
/// rekordbox's order.
const TIMING_ITEMS: [(u8, &str); 3] = [(2, "Start auto crossfade when loading a track to a standby deck."), (3, "Start auto crossfade when starting a track on a standby deck."), (1, "Disable auto crossfade manual start")];

extern "C" {
    fn automix_setting_place(r: Area, which: u32) -> Area;
    fn automix_settings_show(p: *mut RawPanel, r: Area, on: *const bool) -> u32;
}

pub fn window(app: &mut App, ctx: &crate::context::Context) {
    let mut places = [None; 5];
    let clicked = Dialog::new("automix_settings").no_title().centered(0.0).flat(BG2.c()).show(ctx, |ui| {
        kit::apply_style(ui);
        let (r, _) = ui.allocate_exact_size(SIZE, Sense::hover());
        // SAFETY: C only looks at them until it returns.
        let place = |n: u32| -> Rect { rect(unsafe { automix_setting_place(area(r), n) }) };
        places = std::array::from_fn(|n| Some(place(n as u32)));
        let set = &app.prefs.mixx.automix;
        let on = [set.repeat, set.random, set.double_click_load];
        let mut ui = ui.new_child(UiBuilder::new().max_rect(r).id_salt("settings"));
        let clicked = show(&ui, &Pictures::default(), |p, r| unsafe { automix_settings_show(p, r, on.as_ptr()) }).0;
        let now = match set.crossfade_timing {
            t @ (1 | 3) => t,
            _ => 2,
        };
        let label = TIMING_ITEMS.iter().find(|x| x.0 == now).map_or("", |x| x.1);
        // (Escape closes the list first.)
        let listed = crate::c_list::any_open(ui.ctx());
        let mut field = ui.new_child(UiBuilder::new().max_rect(place(CROSSFADE)).layout(crate::gui::Layout::left_to_right(crate::gui::Align::Center)));
        kit::combo("AutomixManualFade", 460.0, label, 12.5).height(120.0).show_ui(&mut field, |ui| {
            for (id, text) in TIMING_ITEMS {
                if crate::c_list::item(ui, now == id, text.into(), Some(kit::inter(12.5)), Color32::TRANSPARENT).clicked() {
                    app.prefs.mixx.automix.crossfade_timing = id;
                    app.save_prefs();
                }
            }
        });
        let escape = !listed && ui.seen(|i| i.key_pressed(crate::gui::Key::Escape));
        if escape { OK } else { clicked }
    });
    app.mixx.automix.ui.dialog = places;
    let set = &mut app.prefs.mixx.automix;
    match clicked {
        Some(0) => set.repeat = !set.repeat,
        Some(1) => set.random = !set.random,
        Some(2) => set.double_click_load = !set.double_click_load,
        Some(OK) => return app.mixx.automix.settings_open = false,
        _ => return,
    }
    app.save_prefs();
}
