//! How things look where nothing else is said: fonts, colours and distances. Each `Ui` has one, and those in it begin with
//! the same. The values at the start, and the names, are those of egui 0.31; src/theme.rs puts the app's in their place.

use crate::keep::Keep as _;
use crate::gui::{vec2, Color32, CornerRadius, FontFamily, FontId, Id, Margin, Stroke, TextWrapMode, Vec2};
use crate::context::Context;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub fonts: Fonts,
    /// What a text does that is wider than its room; None: what the layout says.
    pub wrap_mode: Option<TextWrapMode>,
    pub spacing: Spacing,
    pub visuals: Visuals,
    /// Seconds that something takes to come or to go.
    pub animation_time: f32,
    /// Seconds until a tip shows, and for how long after one the next comes at once.
    pub tooltip_delay: f32,
    pub tooltip_grace_time: f32,
    pub show_tooltips_only_when_still: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fonts {
    pub small: FontId,
    pub body: FontId,
    pub button: FontId,
    pub heading: FontId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spacing {
    pub item_spacing: Vec2,
    pub menu_margin: Margin,
    pub menu_spacing: f32,
    pub menu_width: f32,
    pub button_padding: Vec2,
    /// The least for something that can be clicked.
    pub interact_size: Vec2,
    pub slider_width: f32,
    pub slider_rail_height: f32,
    pub combo_width: f32,
    pub combo_height: f32,
    pub text_edit_width: f32,
    /// Of a box to tick, of what is in it, and to the text beside it.
    pub icon_width: f32,
    pub icon_width_inner: f32,
    pub icon_spacing: f32,
    pub tooltip_width: f32,
    /// Of a window or menu whose size is not known yet.
    pub default_area_size: Vec2,
    pub scroll: ScrollStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollStyle {
    /// Over what it scrolls, so that it takes no room.
    pub floating: bool,
    pub bar_width: f32,
    pub handle_min_length: f32,
    pub bar_inner_margin: f32,
    pub bar_outer_margin: f32,
    pub floating_width: f32,
    pub floating_allocated_width: f32,
    pub foreground_color: bool,

    //
    // How much it shows: while the mouse is elsewhere, in the area, and on the bar
    //
    pub dormant_background_opacity: f32,
    pub active_background_opacity: f32,
    pub interact_background_opacity: f32,
    pub dormant_handle_opacity: f32,
    pub active_handle_opacity: f32,
    pub interact_handle_opacity: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Visuals {
    pub dark_mode: bool,
    pub override_text_color: Option<Color32>,
    pub widgets: Widgets,
    pub selection: Selection,
    /// Of every other row.
    pub faint_bg_color: Color32,
    /// Of fields to type in.
    pub extreme_bg_color: Color32,
    pub window_fill: Color32,
    pub window_stroke: Stroke,
    pub menu_corner_radius: CornerRadius,
    pub panel_fill: Color32,
    pub text_cursor: TextCursor,
    pub clip_rect_margin: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Widgets {
    pub noninteractive: WidgetVisuals,
    pub inactive: WidgetVisuals,
    pub hovered: WidgetVisuals,
    pub active: WidgetVisuals,
    pub open: WidgetVisuals,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidgetVisuals {
    pub bg_fill: Color32,
    /// Of buttons.
    pub weak_bg_fill: Color32,
    pub bg_stroke: Stroke,
    pub corner_radius: CornerRadius,
    /// The line of a mark; its colour is also that of the text.
    pub fg_stroke: Stroke,
    /// How much larger it is drawn.
    pub expansion: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    pub bg_fill: Color32,
    pub stroke: Stroke,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextCursor {
    pub stroke: Stroke,
    pub blink: bool,
    pub on_duration: f32,
    pub off_duration: f32,
}

impl WidgetVisuals {
    pub fn text_color(&self) -> Color32 {
        self.fg_stroke.color
    }
}

impl Visuals {
    pub fn text_color(&self) -> Color32 {
        self.override_text_color.unwrap_or(self.widgets.noninteractive.text_color())
    }

    pub fn strong_text_color(&self) -> Color32 {
        self.widgets.active.text_color()
    }

    pub fn weak_text_color(&self) -> Color32 {
        crate::gui::tint_color_towards(self.text_color(), self.fade_out_to_color())
    }

    /// What cannot be used is mixed with this.
    pub fn fade_out_to_color(&self) -> Color32 {
        self.widgets.noninteractive.weak_bg_fill
    }

    pub fn dark() -> Visuals {
        let grey = Color32::from_gray;
        // (fill, edge: width and grey, line: width and grey, radius, larger)
        let look = |fill: u8, edge: (f32, u8), line: (f32, u8), radius: u8, expansion: f32| WidgetVisuals {
            bg_fill: grey(fill),
            weak_bg_fill: grey(fill),
            bg_stroke: if edge.0 > 0.0 { Stroke::new(edge.0, grey(edge.1)) } else { Stroke::default() },
            corner_radius: CornerRadius::same(radius),
            fg_stroke: Stroke::new(line.0, grey(line.1)),
            expansion,
        };
        Visuals {
            dark_mode: true,
            override_text_color: None,
            widgets: Widgets {
                noninteractive: look(27, (1.0, 60), (1.0, 140), 2, 0.0),
                inactive: look(60, (0.0, 0), (1.0, 180), 2, 0.0),
                hovered: look(70, (1.0, 150), (1.5, 240), 3, 1.0),
                active: look(55, (1.0, 255), (2.0, 255), 2, 1.0),
                open: WidgetVisuals { weak_bg_fill: grey(45), ..look(27, (1.0, 60), (1.0, 210), 2, 0.0) },
            },
            selection: Selection { bg_fill: Color32::from_rgb(0, 92, 128), stroke: Stroke::new(1.0_f32, Color32::from_rgb(192, 222, 255)) },
            faint_bg_color: Color32::from_additive_luminance(5),
            extreme_bg_color: grey(10),
            window_fill: grey(27),
            window_stroke: Stroke::new(1.0_f32, grey(60)),
            menu_corner_radius: CornerRadius::same(6),
            panel_fill: grey(27),
            text_cursor: TextCursor { stroke: Stroke::new(2.0_f32, Color32::from_rgb(192, 222, 255)), blink: true, on_duration: 0.5, off_duration: 0.5 },
            clip_rect_margin: 3.0,
        }
    }

    pub fn light() -> Visuals {
        let mut v = Visuals::dark();
        let grey = Color32::from_gray;
        // (fill, edge, line)
        let set = |w: &mut WidgetVisuals, fill: u8, edge: u8, line: u8| {
            (w.bg_fill, w.weak_bg_fill, w.fg_stroke.color) = (grey(fill), grey(fill), grey(line));
            if w.bg_stroke.width > 0.0 {
                w.bg_stroke.color = grey(edge);
            }
        };
        set(&mut v.widgets.noninteractive, 248, 190, 80);
        set(&mut v.widgets.inactive, 230, 0, 60);
        set(&mut v.widgets.hovered, 220, 105, 0);
        set(&mut v.widgets.active, 165, 0, 0);
        set(&mut v.widgets.open, 220, 160, 0);
        v.dark_mode = false;
        v.selection = Selection { bg_fill: Color32::from_rgb(144, 209, 255), stroke: Stroke::new(1.0_f32, Color32::from_rgb(0, 83, 125)) };
        v.extreme_bg_color = grey(255);
        (v.window_fill, v.panel_fill) = (grey(248), grey(248));
        v.window_stroke.color = grey(190);
        v.text_cursor.stroke.color = Color32::from_rgb(0, 83, 125);
        v
    }
}

impl ScrollStyle {
    /// Beside what it scrolls.
    pub fn solid() -> ScrollStyle {
        ScrollStyle {
            floating: false,
            bar_width: 6.0,
            handle_min_length: 12.0,
            bar_inner_margin: 4.0,
            bar_outer_margin: 0.0,
            floating_width: 2.0,
            floating_allocated_width: 0.0,
            foreground_color: false,
            dormant_background_opacity: 0.0,
            active_background_opacity: 0.4,
            interact_background_opacity: 0.7,
            dormant_handle_opacity: 0.0,
            active_handle_opacity: 0.6,
            interact_handle_opacity: 1.0,
        }
    }
}

impl Default for Spacing {
    fn default() -> Spacing {
        Spacing {
            item_spacing: vec2(8.0, 3.0),
            menu_margin: Margin::same(6),
            menu_spacing: 2.0,
            menu_width: 400.0,
            button_padding: vec2(4.0, 1.0),
            interact_size: vec2(40.0, 18.0),
            slider_width: 100.0,
            slider_rail_height: 8.0,
            combo_width: 100.0,
            combo_height: 200.0,
            text_edit_width: 280.0,
            icon_width: 14.0,
            icon_width_inner: 8.0,
            icon_spacing: 4.0,
            tooltip_width: 500.0,
            default_area_size: vec2(600.0, 400.0),
            scroll: ScrollStyle { floating: true, bar_width: 10.0, foreground_color: true, ..ScrollStyle::solid() },
        }
    }
}

impl Default for Style {
    fn default() -> Style {
        let font = |size| FontId::new(size, FontFamily::Proportional);
        Style {
            fonts: Fonts { small: font(9.0), body: font(12.5), button: font(12.5), heading: font(18.0) },
            wrap_mode: None,
            spacing: Spacing::default(),
            visuals: Visuals::dark(),
            animation_time: 1.0 / 12.0,
            tooltip_delay: 0.5,
            tooltip_grace_time: 0.2,
            show_tooltips_only_when_still: true,
        }
    }
}

pub trait Styled {
    /// That of all windows.
    fn own_style(&self) -> Arc<Style>;
    fn change_style(&self, change: impl FnOnce(&mut Style));
}

impl Styled for Context {
    fn own_style(&self) -> Arc<Style> {
        self.kept(|k| k.get_or(Id::new("style"), Arc::<Style>::default).clone())
    }

    fn change_style(&self, change: impl FnOnce(&mut Style)) {
        let mut style = self.own_style();
        change(Arc::make_mut(&mut style));
        #[cfg(test)]
        self.all_styles_mut(|s| style.to_egui(s));
        self.kept(|k| k.set(Id::new("style"), style));
    }
}

/// The same as of egui, for the drawings of before.
#[cfg(test)]
impl Style {
    pub fn to_egui(&self, s: &mut egui::Style) {
        use egui::TextStyle::*;
        let (f, p, v) = (&self.fonts, &self.spacing, &self.visuals);
        for (name, font) in [(Small, &f.small), (Body, &f.body), (Button, &f.button), (Heading, &f.heading)] {
            s.text_styles.insert(name, font.clone().into());
        }
        s.wrap_mode = self.wrap_mode.map(Into::into);
        s.animation_time = self.animation_time;
        s.interaction.tooltip_delay = self.tooltip_delay;
        s.interaction.tooltip_grace_time = self.tooltip_grace_time;
        s.interaction.show_tooltips_only_when_still = self.show_tooltips_only_when_still;
        macro_rules! same {
            ($to:expr, $from:expr, $($field:ident)*) => { $($to.$field = $from.$field.clone().into();)* };
        }
        same!(s.spacing, p, item_spacing menu_margin menu_spacing menu_width button_padding interact_size slider_width slider_rail_height
            combo_width combo_height text_edit_width icon_width icon_width_inner icon_spacing tooltip_width default_area_size);
        same!(s.spacing.scroll, p.scroll, floating bar_width handle_min_length bar_inner_margin bar_outer_margin floating_width floating_allocated_width
            foreground_color dormant_background_opacity active_background_opacity interact_background_opacity dormant_handle_opacity
            active_handle_opacity interact_handle_opacity);
        if s.visuals.dark_mode != v.dark_mode {
            s.visuals = if v.dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() };
        }
        s.visuals.override_text_color = v.override_text_color.map(Into::into);
        same!(s.visuals, v, faint_bg_color extreme_bg_color window_fill window_stroke menu_corner_radius panel_fill clip_rect_margin);
        same!(s.visuals.selection, v.selection, bg_fill stroke);
        same!(s.visuals.text_cursor, v.text_cursor, stroke blink on_duration off_duration);
        let (to, from) = (&mut s.visuals.widgets, &v.widgets);
        for (to, from) in [(&mut to.noninteractive, &from.noninteractive), (&mut to.inactive, &from.inactive), (&mut to.hovered, &from.hovered), (&mut to.active, &from.active), (&mut to.open, &from.open)] {
            same!(to, from, bg_fill weak_bg_fill bg_stroke corner_radius fg_stroke expansion);
        }
    }

    pub fn of_egui(s: &egui::Style) -> Style {
        use egui::TextStyle::*;
        let mut own = Style::default();
        let [small, body, button, heading] = [Small, Body, Button, Heading].map(|n| s.text_styles[&n].clone());
        own.fonts = Fonts { small: small.into(), body: body.into(), button: button.into(), heading: heading.into() };
        own.wrap_mode = s.wrap_mode.map(Into::into);
        own.animation_time = s.animation_time;
        own.tooltip_delay = s.interaction.tooltip_delay;
        own.tooltip_grace_time = s.interaction.tooltip_grace_time;
        own.show_tooltips_only_when_still = s.interaction.show_tooltips_only_when_still;
        macro_rules! same {
            ($to:expr, $from:expr, $($field:ident)*) => { $($to.$field = $from.$field.clone().into();)* };
        }
        let (p, v) = (&mut own.spacing, &mut own.visuals);
        same!(p, s.spacing, item_spacing menu_margin menu_spacing menu_width button_padding interact_size slider_width slider_rail_height
            combo_width combo_height text_edit_width icon_width icon_width_inner icon_spacing tooltip_width default_area_size);
        same!(p.scroll, s.spacing.scroll, floating bar_width handle_min_length bar_inner_margin bar_outer_margin floating_width floating_allocated_width
            foreground_color dormant_background_opacity active_background_opacity interact_background_opacity dormant_handle_opacity
            active_handle_opacity interact_handle_opacity);
        v.override_text_color = s.visuals.override_text_color.map(Into::into);
        same!(v, s.visuals, dark_mode faint_bg_color extreme_bg_color window_fill window_stroke menu_corner_radius panel_fill clip_rect_margin);
        same!(v.selection, s.visuals.selection, bg_fill stroke);
        same!(v.text_cursor, s.visuals.text_cursor, stroke blink on_duration off_duration);
        let (to, from) = (&mut v.widgets, &s.visuals.widgets);
        for (to, from) in [(&mut to.noninteractive, &from.noninteractive), (&mut to.inactive, &from.inactive), (&mut to.hovered, &from.hovered), (&mut to.active, &from.active), (&mut to.open, &from.open)] {
            same!(to, from, bg_fill weak_bg_fill bg_stroke corner_radius fg_stroke expansion);
        }
        own
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It begins as that of egui, dark and light, and comes back the same from there.
    #[test]
    fn same_as_egui() {
        let mut egui = egui::Style::default();
        assert_eq!(Style::of_egui(&egui), Style::default());
        egui.visuals = egui::Visuals::light();
        let light = Style { visuals: Visuals::light(), ..Style::default() };
        assert_eq!(Style::of_egui(&egui), light);
        let mut other = egui::Style::default();
        light.to_egui(&mut other);
        assert_eq!(other.visuals, egui.visuals);
        egui.spacing.scroll = egui::style::ScrollStyle::solid();
        assert_eq!(Style::of_egui(&egui).spacing.scroll, ScrollStyle::solid());
    }
}
