//! Recordbox: local DJ library, track analysis, set preparation and Pioneer-compatible USB export.

mod analysis;
mod app;
mod app_hooks;
mod choose;
mod context;
mod contrast;
mod audio;
mod automix;
mod backup;
mod brand;
mod cfx;
mod cfx_space;
mod browser_ext;
mod db;
mod c_area;
mod c_automix;
mod c_bar;
mod c_beats;
mod c_button;
mod c_controls;
mod c_draw;
mod c_cues;
mod c_deck_row;
mod c_deck_side;
mod c_deck_title;
mod c_decks;
mod c_field;
mod c_footer;
mod c_header;
mod c_key;
mod c_info;
mod c_label;
mod c_loops;
mod c_loudness;
mod c_layers;
mod c_list;
mod c_marks;
mod c_grid;
mod c_main_view;
mod c_menu;
mod c_menubar;
mod c_mix_link;
mod c_mixer;
mod c_mixer_row;
mod c_pad_editor;
mod c_panel;
mod c_label_pads;
mod c_perf_deck;
mod c_perf_grid;
mod c_perf_pads;
mod c_perf_title;
mod c_overview;
mod c_platter;
mod c_play_pads;
mod c_react;
mod c_recorder;
mod c_fx;
mod c_groove;
mod c_sampler;
mod c_simple;
mod c_slider;
mod c_text;
mod c_strip;
mod c_strip_grid;
mod c_strip_stems;
mod c_tiles;
mod c_title;
mod c_transport;
mod c_browse;
mod c_columns;
mod c_list_title;
mod c_scroll;
mod c_similar;
mod c_table;
mod c_track_row;
mod c_tree;
mod c_wave_marks;
mod c_wave_strip;
mod c_automix_settings;
mod c_dialog;
mod c_managers;
mod c_midi;
mod c_prefs;
mod c_track_info;
mod c_filter;
mod c_edit;
mod c_edit_file;
#[cfg(test)]
mod old_edit_file;
mod c_wave_view;
mod c_rule;
mod c_found;
#[cfg(test)]
mod old_found;
mod c_order;
mod c_related;
mod c_sound_file;
mod c_sound_out;
#[cfg(test)]
mod old_sound_file;
#[cfg(test)]
mod old_related;
#[cfg(test)]
mod old_order;
mod c_xml;
#[cfg(test)]
mod old_playlist_files;
#[cfg(test)]
mod old_smart;
#[cfg(test)]
mod old_xml;
mod c_tip;
mod c_waveform;
mod cue_tools;
mod deck;
mod demo;
#[cfg(test)]
mod old_sounds;
mod desktop;
mod drives;
mod dupes;
mod device_ext;
mod edit_audio;
mod edit_model;
mod edit_project;
mod edit_render;
mod edit_selftest;
mod export;
mod fx;
mod fx_core;
mod fx_lfo;
mod fx_verb;
mod fx_spin;
mod fx_spiral;
mod fx_helix;
mod fx_noise;
#[cfg(test)]
mod fx7b_tests;
#[cfg(test)]
mod fx9_tests;
mod fx_roll;
mod fx_sweep;
mod fx_rev;
mod fx_echo;
mod fx_echo_plus;
mod feel_selftest;
mod focus;
mod input;
mod output;
mod painter;
mod response;
mod style;
mod wake;
mod fonts;
mod mfx;
mod mfx_att;
#[cfg(test)]
mod icons;
#[cfg(test)]
mod icons_player;
#[cfg(test)]
mod icons_src;
mod importer;
mod itunes;
#[cfg(test)]
mod old_itunes;
mod jobs;
mod keep;
mod keycmd_data;
mod keycmd;
mod keytest_selftest;
mod key;
mod key_nn;
mod key_nn_app;
#[cfg(test)]
mod key_nn_old;
#[cfg(test)]
mod old_controls;
#[cfg(test)]
mod old_text;
#[cfg(test)]
mod key_nn_old_front;
mod library_ext;
mod menus;
mod midi;
mod midi_csv;
mod midi_map;
#[cfg(test)]
mod midi_cover;
mod midi_acts;
mod midi_log;
mod midi_rig;
mod midi_universal;
mod mix_selftest;
mod mixer;
mod gui;
mod groove;
mod ui;
mod ui_groove;
mod pad_audio;
mod pads;
mod pads_ext;
mod pads_selftest;
mod mpl;
mod perf_selftest;
mod sampler;
mod sampler_ext;
mod sampler_lib;
mod sequencer;
mod ui_sampler;
mod model;
mod motion;
#[cfg(test)]
mod old_motion;
mod manual;
mod pictures;
mod phrase;
mod phrase_mask;
mod phrase_rb;
mod phrase_rb_b;
mod phrase_rb_c;
mod phrase_rb_d;
mod phrase_rb_d1;
mod phrase_rb_d2;
mod phrase_rb_d3;
mod phrase_rb_d4;
mod phrase_rb_d5;
mod phrase_rb_d6;
mod phrase_rb_d7;
mod phrase_rb_d8;
mod phrase_rb_d9;
mod phrase_rb_d10;
mod phrase_rb_d11;
mod phrase_rb_d12;
mod phrase_rb_d13;
mod phrase_rb_d14;
mod phrase_rb_d15;
#[cfg(test)]
mod phrase_rb_var;
mod phrase_rb_dsp;
mod playlist_files;
mod preview;
mod player_ext;
mod prefs_bridge;
mod prefs_ext;
mod prefs_font;
mod prefs_rb;
mod prefs_selftest;
mod prefs_shell;
mod rbimport;
mod recorder;
mod stems;
mod stem_export;
mod stem_export_selftest;
mod smart;
mod split;
mod playlist_art;
mod theme;
mod traffic;
mod ui_automix;
mod ui_browser;
mod ui_browser_ext;
mod ui_dialogs;
mod ui_edit;
mod ui_edit_view;
mod ui_feel;
mod ui_kit;
mod ui_wave;
mod ui_library_ext;
mod ui_midi;
mod ui_mpl;
mod ui_sampler_lib;
mod ui_player;
mod ui_prefs;
mod ui_rec;
mod ui_stem_export;
mod ui_prefs_adv;
mod ui_prefs_item;
mod ui_prefs_keys;
mod ui_prefs_perf;
mod ui_prefs_view;
mod ui_fx;
mod ui_pads;
mod ui_padfx;
mod ui_perf;
mod ui_perf_layouts;
mod ui_player2;
mod xmlexport;
mod vocal_rb;
mod wave_drag;
mod windows;
mod vocal_rb_mp3;
mod vocal_rb_net;

use crate::style::Styled as _;
use crate::wake::Again as _;
use crate::output::Output as _;
use crate::input::Seen as _;
use app::App;

/// What decides on the panels of the main window.
fn main_view(app: &App) -> c_main_view::State {
    use ui_perf_layouts::Layout;
    let perf = app.performance();
    c_main_view::State {
        screen: match perf {
            true => c_main_view::Screen::Performance,
            _ if ui_edit::is_edit(app) => c_main_view::Screen::Edit,
            _ => c_main_view::Screen::Export,
        },
        browse: perf && matches!(ui_perf_layouts::layout(app), Layout::Browse2 | Layout::Browse4),
        recorder: app.prefs.rec.panel,
        recorder_export: app.prefs.rec.panel_export,
        browser_only: app.prefs.browser_only,
        browser: app.prefs.edit.show_browser,
        player: app.player_height(),
    }
}

/// Size of the main window, and the smallest one, in points.
const WINDOW: [f32; 2] = [1512.0, 921.0 + menus::BAR_H];
const WINDOW_MIN: [f32; 2] = [1100.0, 700.0 + menus::BAR_H];

struct Gui {
    app: App,
}

fn scripted_pointer() -> bool {
    std::env::var_os("PREPDECK_SHOT_CLICK").is_some() || std::env::var_os("PREPDECK_SHOT_WAVEDRAG").is_some()
}

impl Gui {
    /// PREPDECK_SHOT_DRAG (with --screenshot): drag hot cue A 100 px to the right with real
    /// pointer events, to check marker dragging end to end; the result goes to stderr.
    fn raw_input(&mut self, ctx: &crate::context::Context, raw: &mut crate::gui::RawInput) {
        // A background screenshot window can receive a real mouse move
        // between the script's press and release. Only replay the script
        // in this window. Input to the normal app is unaffected.
        if self.app.screenshot.is_some() && scripted_pointer() {
            raw.events.retain(|e| !matches!(e, crate::gui::Event::PointerMoved(_) | crate::gui::Event::PointerButton { .. } | crate::gui::Event::PointerGone | crate::gui::Event::MouseWheel { .. }));
        }
        // Edit menu commands become the input events the text fields and the track list act on.
        for c in std::mem::take(&mut self.app.edit_cmds) {
            match c {
                0 => raw.events.push(crate::gui::Event::Cut),
                1 => raw.events.push(crate::gui::Event::Copy),
                2 => {
                    if let Some(t) = windows::paste() {
                        raw.events.push(crate::gui::Event::Paste(t));
                    }
                }
                _ => {
                    let m = crate::gui::Modifiers { ctrl: true, command: true, ..Default::default() };
                    raw.events.push(crate::gui::Event::Key { key: crate::gui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: m });
                    raw.events.push(crate::gui::Event::Key { key: crate::gui::Key::A, physical_key: None, pressed: false, repeat: false, modifiers: m });
                }
            }
        }
        ui_groove::frame_hook(&mut self.app, raw);
        app_hooks::raw_input(&mut self.app, raw);
        ui_feel::raw_input(&mut self.app, raw);
        let Some((_, frame)) = self.app.screenshot.clone() else { return };
        self.app.shot_player_events(frame, raw);
        self.app.shot_perf_events(frame, raw);
        self.app.shot_midi_events(frame, raw);
        self.app.shot_rec_events(frame, raw);
        self.app.shot_edit_events(frame, raw);
        self.app.shot_pads_events(frame, raw);
        crate::ui_perf_layouts::shot_layout_events(&mut self.app, frame, raw);
        self.app.shot_mix_events(frame, raw);
        self.app.shot_prefs_events(frame, raw);
        self.app.shot_key_events(frame, raw);
        crate::dupes::shot_events(&mut self.app, frame, raw);
        crate::stem_export_selftest::shot_events(&mut self.app, frame, raw);
        // `PREPDECK_SHOT_TEMPO2=<percent>`: deck 2's tempo, to see the waveforms' tempo scale.
        if frame == 60 {
            if let Some(pct) = std::env::var("PREPDECK_SHOT_TEMPO2").ok().and_then(|v| v.parse::<f64>().ok()) {
                self.app.with_deck(1, |a| {
                    a.deck.x.tempo_adj = pct;
                    a.push_deck_controls();
                    eprintln!("tempo2: deck 2 speed {:.4}, BPM {:.2} -> {:.2}, waveform scale {:.4}", a.deck_speed(), a.current_bpm(), a.effective_bpm(), crate::wave_drag::tempo_scale(a));
                });
                self.app.with_deck(0, |a| eprintln!("tempo2: deck 1 speed {:.4}, BPM {:.2}, waveform scale {:.4}", a.deck_speed(), a.current_bpm(), crate::wave_drag::tempo_scale(a)));
            }
        }
        // PREPDECK_SHOT_WAVEDRAG: move 3 pt a frame for 30 frames, hold
        // for 10, then let go. Probe normal playback, reverse motion, a
        // late redraw during the hold, or a paused deck with and without Q.
        if let Ok(probe) = std::env::var("PREPDECK_SHOT_WAVEDRAG") {
            static AT: std::sync::OnceLock<(crate::gui::Pos2, std::time::Instant)> = std::sync::OnceLock::new();
            let paused = matches!(probe.as_str(), "paused" | "quantized");
            let dx = if probe == "reverse" { 3.0 } else { -3.0 };
            let ev = |x: f32, y: f32, down: Option<bool>| match down {
                Some(d) => crate::gui::Event::PointerButton { pos: crate::gui::pos2(x, y), button: crate::gui::PointerButton::Primary, pressed: d, modifiers: Default::default() },
                None => crate::gui::Event::PointerMoved(crate::gui::pos2(x, y)),
            };
            match frame {
                62 => {
                    self.app.set_playing(!paused);
                    if paused || probe == "reverse" {
                        self.app.seek(2.0);
                    }
                    if paused {
                        self.app.prefs.quantize = probe == "quantized";
                        self.app.prefs.quantize_div = 1;
                    }
                }
                69 => {
                    if let Some((r, _, pps)) = self.app.deck.detail_map {
                        let at = crate::gui::pos2(r.center().x + 80.0, r.center().y);
                        let _ = AT.set((at, std::time::Instant::now()));
                        eprintln!("wavedrag: scale {pps:.4} pt/s");
                        raw.events.push(ev(at.x, at.y, None));
                    }
                }
                70 => if let Some((at, _)) = AT.get() { raw.events.push(ev(at.x, at.y, Some(true))) },
                71..=100 => if let Some((at, _)) = AT.get() { raw.events.push(ev(at.x + dx * (frame - 70) as f32, at.y, None)) },
                106 if probe == "stall" => std::thread::sleep(std::time::Duration::from_millis(45)),
                111 => if let Some((at, _)) = AT.get() {
                    if probe == "quantized" {
                        let t = self.app.pos();
                        if let Some(beat) = self.app.deck.beats.iter().min_by(|a, b| (a.time - t).abs().total_cmp(&(b.time - t).abs())) {
                            eprintln!("wavedrag: nearest beat {:.6}", beat.time);
                        }
                    }
                    raw.events.push(ev(at.x + dx * 30.0, at.y, Some(false)));
                },
                _ => {}
            }
            if (70..=116).contains(&frame) {
                let held = crate::ui_feel::held_pos(&self.app);
                let s = self.app.player.state.lock();
                let (jog, playing, dt) = (s.dk.jog, s.playing, s.dk.wave_dt * 1000.);
                let audio = s.audio.as_ref().map_or(0., |a| s.pos / f64::from(a.sr));
                let ms = AT.get().map_or(0., |(_, start)| start.elapsed().as_secs_f64() * 1000.);
                drop(s);
                eprintln!("wavedrag: frame {frame}: pointer has it at {:?}, drawn {:.4}, audio {audio:.4}, {jog:?}, playing {playing}, time {ms:.3} ms, interval {dt:.3} ms", held.map(|t| (t * 1e4).round() / 1e4), crate::ui_feel::shown_pos(&self.app));
            }
        }
        // `PREPDECK_SHOT_DELKEY=1`: the Backspace key on a selected track of a playlist.
        if std::env::var("PREPDECK_SHOT_DELKEY").is_ok() {
            match frame {
                80 if std::env::var("PREPDECK_SHOT_DELKEY").map(|v| v == "collection").unwrap_or(false) => {
                    self.app.set_view(app::View::Collection);
                }
                80 => {
                    let pl = self.app.nodes.iter().filter(|n| n.kind == model::NodeKind::Playlist).map(|n| n.id).find(|id| self.app.node_counts.get(id).copied().unwrap_or(0) > 1);
                    if let Some(pl) = pl {
                        self.app.side = app::SideMode::Playlists;
                        self.app.set_view(app::View::Playlist(pl));
                    }
                }
                81..=83 if std::env::var("PREPDECK_SHOT_DELKEY").map(|v| v.contains(',')).unwrap_or(false) => {
                    // "x,y": a real click on a row instead of a selection set from here.
                    let v = std::env::var("PREPDECK_SHOT_DELKEY").unwrap_or_default();
                    let mut it = v.split(',').filter_map(|x| x.trim().parse::<f32>().ok());
                    let at = crate::gui::pos2(it.next().unwrap_or(0.0), it.next().unwrap_or(0.0));
                    match frame {
                        81 => raw.events.push(crate::gui::Event::PointerMoved(at)),
                        82 => raw.events.push(crate::gui::Event::PointerButton { pos: at, button: crate::gui::PointerButton::Primary, pressed: true, modifiers: Default::default() }),
                        _ => raw.events.push(crate::gui::Event::PointerButton { pos: at, button: crate::gui::PointerButton::Primary, pressed: false, modifiers: Default::default() }),
                    }
                }
                84 => {
                    if self.app.selected.is_empty() {
                    if let Some(t) = self.app.list.first().copied() {
                        self.app.selected = [t].into_iter().collect();
                        self.app.anchor_id = Some(t);
                    }
                    }
                    eprintln!("delkey: focused widget {:?}", crate::focus::now(ctx));
                    eprintln!("delkey: before: view {:?}, {} tracks, {} selected, typing {}", self.app.view, self.app.list.len(), self.app.selected.len(), crate::focus::now(ctx).is_some());
                }
                86 => raw.events.push(crate::gui::Event::Key { key: crate::gui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }),
                87 => raw.events.push(crate::gui::Event::Key { key: crate::gui::Key::Backspace, physical_key: None, pressed: false, repeat: false, modifiers: Default::default() }),
                92 => eprintln!("delkey: after: {} tracks, {} selected, asking about {:?} track(s)", self.app.list.len(), self.app.selected.len(), self.app.dialogs.confirm_remove.as_ref().map(|v| v.len())),
                _ => {}
            }
        }
        if std::env::var("PREPDECK_SHOT_DRAG").is_err() {
            return;
        }
        let Some((r, pos, pps)) = self.app.deck.detail_map else { return };
        let Some(a) = self.app.deck.cues.iter().find(|c| c.kind == model::CueKind::Hot && c.slot == 0).cloned() else { return };
        let ax = r.center().x + ((a.start - pos) * pps) as f32 + 2.0;
        let y = r.min.y - 7.0;
        static START: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
        let press = |down: bool, x: f32| crate::gui::Event::PointerButton { pos: crate::gui::pos2(x, y), button: crate::gui::PointerButton::Primary, pressed: down, modifiers: Default::default() };
        let mv = |x: f32| crate::gui::Event::PointerMoved(crate::gui::pos2(x, y));
        match frame {
            80 => {
                let x0 = *START.get_or_init(|| ax);
                eprintln!("drag: hot cue A at {:.3} s, grabbing at x {x0:.1}", a.start);
                raw.events.push(mv(x0));
            }
            81 => raw.events.push(press(true, *START.get().unwrap_or(&ax))),
            82..=91 => {
                let x0 = *START.get().unwrap_or(&ax);
                raw.events.push(mv(x0 + 10.0 * (frame - 81) as f32));
            }
            92 => raw.events.push(press(false, START.get().copied().unwrap_or(ax) + 100.0)),
            100 => {
                let saved = self.app.db.cues(a.track_id).unwrap_or_default().into_iter().find(|c| c.kind == model::CueKind::Hot && c.slot == 0);
                eprintln!("drag: after: deck {:.3} s, saved {:?}, undo steps {}, 100 px = {:.3} s", a.start, saved.map(|c| c.start), self.app.undo_len(), 100.0 / pps);
            }
            101 => {
                self.app.undo_edit();
                let saved = self.app.db.cues(a.track_id).unwrap_or_default().into_iter().find(|c| c.kind == model::CueKind::Hot && c.slot == 0);
                eprintln!("drag: after Undo: deck {:.3} s, saved {:?}", self.app.deck.cues.iter().find(|c| c.id == a.id).map(|c| c.start).unwrap_or(-1.0), saved.map(|c| c.start));
            }
            // Second drag, cancelled with Esc while the button is still down.
            102 => raw.events.push(mv(ax)),
            103 => raw.events.push(press(true, ax)),
            104..=108 => raw.events.push(mv(ax + 15.0 * (frame - 103) as f32)),
            109 => eprintln!("drag: during second drag: deck {:.3} s", a.start),
            110 => raw.events.push(crate::gui::Event::Key { key: crate::gui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }),
            111 => raw.events.push(mv(ax + 120.0)),
            112 => raw.events.push(press(false, ax + 120.0)),
            114 => {
                let saved = self.app.db.cues(a.track_id).unwrap_or_default().into_iter().find(|c| c.kind == model::CueKind::Hot && c.slot == 0);
                eprintln!("drag: after Esc: deck {:.3} s, saved {:?}, undo steps {}", a.start, saved.map(|c| c.start), self.app.undo_len());
            }
            _ => {}
        }
    }

    /// One picture. `cpu` is how long the one before it took.
    fn update(&mut self, ctx: &crate::context::Context, cpu: Option<f32>) {
        motion::frame_cpu(cpu);
        prefs_bridge::frame_limit(&mut self.app, ctx);
        let bench_t0 = std::time::Instant::now();
        let app = &mut self.app;
        ui_feel::begin_frame(app, ctx);
        // PREPDECK_BENCH: name any step that holds a frame up for more than 4 ms.
        macro_rules! step {
            ($e:expr) => {{
                let t = std::time::Instant::now();
                $e;
                if bench_on() && t.elapsed().as_millis() >= 4 {
                    eprintln!("bench: slow step {} {:.1} ms", stringify!($e), t.elapsed().as_secs_f32() * 1000.0);
                }
            }};
        }
        step!(app.poll_import());
        step!(app.poll_analysis());
        step!(app.poll_load());
        step!(midi::poll(app));
        step!(prefs_bridge::frame(app));
        step!(app.poll_decks());
        step!(automix::poll(app, ctx));
        step!(app.poll_export());
        step!(app.poll_rekordbox_sync());
        step!(app.poll_stems());
        step!(app.poll_stem_waves());
        step!(app.poll_phrases());
        step!(app.poll_vocal());
        step!(key_nn_app::poll(app));
        step!(app.poll_audio_device());
        step!(app.poll_relocate());
        step!(app.poll_rec());
        step!(backup::poll(app));
        shortcuts(app, ctx);
        // Dark / Light appearance (Preferences > View > Color, View menu); EDIT is always Dark.
        theme::sync(ctx, app.prefs.rb.color_theme == 2 && !ui_edit::is_edit(app));
        // Preferences > View > Tooltips off: no hover text anywhere, including the ones drawn
        // with every tip (a delay that never runs out).
        let tip_delay = if app.prefs.tooltips { 0.5 } else { 1.0e9 };
        if ctx.own_style().tooltip_delay != tip_delay {
            ctx.change_style(|s| s.tooltip_delay = tip_delay);
        }
        // Full screen (View menu, keyboard): the window follows; the menu tick follows the window.
        let fs = ctx.seen(|i| i.fullscreen);
        if std::mem::take(&mut app.dialogs.ext.toggle_fullscreen) {
            ctx.window(crate::output::Command::Fullscreen(!fs));
        }
        app.dialogs.ext.fullscreen = fs;

        let window = ctx.screen();
        let at = c_main_view::places(window, &main_view(app));
        c_main_view::panel(ctx, "menubar", at.menubar, at.menubar, |ui| {
            c_draw::ground(ui, theme::HEADER.c());
            step!(menus::bar(app, ui));
        });
        c_main_view::panel(ctx, "header", at.header, at.header, |ui| {
            c_draw::ground(ui, theme::HEADER.c());
            step!(c_header::header(app, ui));
        });
        // (These two can have switched to another screen.)
        let at = c_main_view::places(window, &main_view(app));
        c_main_view::panel(ctx, "footer", at.footer, at.footer, |ui| {
            c_draw::ground(ui, theme::BG.c());
            c_footer::footer(app, ui);
        });
        if let Some(r) = at.recorder {
            c_main_view::panel(ctx, "recstrip", r, r, |ui| {
                c_draw::ground(ui, theme::BG2.c());
                c_recorder::strip(app, ui, r)
            });
        }
        if ui_edit::is_edit(app) {
            step!(ui_edit_view::top_panel(app, ctx, at.player));
        } else if let Some(r) = at.player {
            let perf = app.performance();
            c_main_view::panel(ctx, &format!("player{}", if perf { 9 } else { app.prefs.player_layout.min(3) }), r, r, |ui| {
                c_draw::ground(ui, theme::BG.c());
                match app.prefs.player_layout {
                    _ if perf => step!(ui_perf::performance(app, ui)),
                    1 | 3 => step!(ui_player2::two_players(app, ui)),
                    2 => step!(ui_player2::simple_player(app, ui)),
                    _ => step!(ui_player::player_panel(app, ui)),
                }
            });
        }
        // Split Screen: the browser is in a window of its own (split.rs).
        let split = split::frame(app, ctx);
        c_main_view::panel(ctx, "browser", at.browser, window, |ui| {
            c_draw::ground(ui, theme::BG.c());
            if !ui_edit_view::hides_browser(app) && !split {
                step!(ui_browser::browser(app, ui));
            }
        });
        step!(ui_dialogs::dialogs(app, ctx));
        step!(ui_stem_export::frame(app, ctx));
        // Preferences rows of other files' features take effect (prefs_bridge.rs).
        if app.dialogs.prefs_open || app.ctx.cumulative_pass_nr() < 3 {
            app.prefs_bridge();
        }
        step!(dupes::windows(app, ctx));
        step!(cue_tools::windows(app, ctx));
        step!(ui_midi::window(app, ctx));
        step!(ui_rec::windows(app, ctx));
        ui_feel::end_frame(app, ctx);
        // raw_input_hook runs once for all layout passes in a frame.
        // Advancing on an extra pass can skip a scripted press or release.
        if app.screenshot.is_some() && ctx.will_discard() && scripted_pointer() {
            return;
        }

        if app.analysis_total > 0 || app.importing.is_some() || app.export_job.is_some() {
            ctx.again_after(std::time::Duration::from_millis(250));
        }

        // PREPDECK_BENCH=<frames> (with --screenshot): play the loaded track muted for that many
        // frames before the picture and print how long building each frame took.
        let bench: u32 = std::env::var("PREPDECK_BENCH").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        if bench > 0 {
            if let Some((_, frames)) = app.screenshot.clone() {
                static TIMES: std::sync::Mutex<Vec<f32>> = std::sync::Mutex::new(Vec::new());
                // PREPDECK_BENCH_MUTE=<frame>: mute the vocals at that frame (the stem waveform).
                if std::env::var("PREPDECK_BENCH_MUTE").ok().and_then(|v| v.parse::<u32>().ok()) == Some(frames) {
                    eprintln!("bench: stems ready at the mute {}", app.player.state.lock().stems.is_some());
                    app.player.state.lock().stem_on[3] = false;
                }
                if frames == 60 {
                    if !app.px.muted {
                        app.toggle_mute();
                    }
                    if !app.playing() {
                        app.play_pause();
                    }
                }
                let mut t = TIMES.lock().unwrap();
                if frames > 90 {
                    t.push(bench_t0.elapsed().as_secs_f32() * 1000.0);
                }
                if frames == 119 + bench && !t.is_empty() {
                    let mut v = t.clone();
                    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    let avg = v.iter().sum::<f32>() / v.len() as f32;
                    eprintln!("bench: {} frames, update avg {:.2} ms, median {:.2}, p95 {:.2}, max {:.2}", v.len(), avg, v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]);
                    use std::sync::atomic::Ordering::Relaxed;
                    eprintln!("bench: stems ready {}, separating {:?}, stem error {:?}", app.player.state.lock().stems.is_some(), app.stem.separating, app.stem.error);
                    eprintln!("bench: mixer meters deck 1 {:.1} dB, master {:.1} dB, limiter on {}", app.px.mix[0].shown_db[0], app.px.master_db[0], audio::LIMITER_ON.load(Relaxed));
                    eprintln!("bench: audio callback found a deck held {} times, gave a buffer up {} times", audio::AUDIO_CONTENDED.load(Relaxed), audio::AUDIO_DROPPED.load(Relaxed));
                    eprintln!("bench: buffers given up by lock: sampler {}, a deck {}, effects rack {}", audio::AUDIO_DROPPED_AT[0].load(Relaxed), audio::AUDIO_DROPPED_AT[1].load(Relaxed), audio::AUDIO_DROPPED_AT[2].load(Relaxed));
                }
            }
        }
        // --screenshot: draw ~120 frames, then save the window picture and quit.
        if let Some((path, frames)) = app.screenshot.clone() {
            let shot = ctx.seen(|i| {
                i.events.iter().find_map(|e| if let crate::gui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })
            });
            if let Some(img) = shot {
                let [w, h] = img.size;
                let mut buf = image::RgbaImage::new(w as u32, h as u32);
                for (i, px) in img.pixels.iter().enumerate() {
                    let [r, g, b, a] = px.to_srgba_unmultiplied();
                    buf.put_pixel((i % w) as u32, (i / w) as u32, image::Rgba([r, g, b, a]));
                }
                if let Some(parent) = std::path::Path::new(&path).parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = buf.save(&path);
                std::process::exit(0);
            }
            // Taken once the launch-time rekordbox sync has finished, so the picture shows the
            // synced library (up to ~20 s).
            static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if frames >= 120 + bench && (app.rb_job.is_none() || frames >= 1200 + bench) && !ASKED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                // PREPDECK_CONTRAST=<file>: the text runs of this frame, for the legibility check.
                if let Ok(p) = std::env::var("PREPDECK_CONTRAST") {
                    contrast::dump(ctx, &p);
                }
                ctx.window(crate::output::Command::Screenshot(crate::gui::UserData::default()));
            }
            if frames > 1500 + bench {
                std::process::exit(1);
            }
            app.screenshot = Some((path, frames + 1));
            if !feel_selftest::idle_probe() {
                ctx.again();
            }
        }
    }

    fn on_exit(&mut self) {
        prefs_bridge::on_exit(&mut self.app);
        self.app.save_prefs();
        self.app.db.flush(true);
    }
}

fn bench_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PREPDECK_BENCH").is_ok())
}

fn recordbox_actions() -> Vec<&'static str> {
    app::ACTIONS.iter().map(|a| a.0).collect()
}

fn shortcuts(app: &mut App, ctx: &crate::context::Context) {
    ui_automix::keys(app, ctx);
    keycmd::frame(app, ctx);
    menus::keys(app, ctx);
    if ui_edit::frame(app, ctx) { return; }
    // Previews never outlive what holds them: losing the window's focus ends them (key-up
    // events are not delivered then), and a hot-cue preview ends once neither a hot-cue key nor
    // a mouse button is held.
    if !ctx.seen(|i| i.focused) {
        if app.deck.cue_preview {
            app.cue_up();
        }
        if app.deck.hot_preview.is_some() {
            app.hot_cue_up();
        }
        // A Search key held when the window lost focus is never seen released.
        if app.searching() != 0 && !ctx.seen(|i| i.pointer.any_down()) && !app.midi.search_held[app.px.active.min(3) as usize] {
            app.search(0);
        }
    }
    if app.deck.hot_preview.is_some() {
        let hot_held = (1..=8).any(|n| app.prefs.key_for(&format!("hot{n}")).map(|k| ctx.seen(|i| i.key_down(k))).unwrap_or(false));
        if !hot_held && !ctx.seen(|i| i.pointer.any_down()) && !keycmd::holding(app.px.active) {
            app.hot_cue_up();
        }
    }
    // Library edit Undo/Redo (text fields keep their own undo while they are being edited).
    if !app.ext.typing(ctx) {
        let (z, shift) = ctx.seen(|i| i.pressed_with(crate::gui::Key::Z)).map_or((false, false), |m| (m.command, m.shift));
        if z {
            if shift {
                app.redo_edit();
            } else {
                app.undo_edit();
            }
        }
    }
    // Key releases end cue/hot-cue previews even while a text field has focus, so a preview
    // can never be left playing.
    if app.ext.typing(ctx) {
        let rel = |p: &app::Prefs, a: &str| p.key_for(a).map(|k| ctx.seen(|i| i.key_released(k))).unwrap_or(false);
        let cue_rel = rel(&app.prefs, "cue");
        let hot_rel = (1..=8).any(|n| rel(&app.prefs, &format!("hot{n}")));
        if app.deck.cue_preview && cue_rel {
            app.cue_up();
        }
        if app.deck.hot_preview.is_some() && hot_rel {
            app.hot_cue_up();
        }
        return;
    }
    use crate::gui::Key;
    let shortcuts: std::collections::HashMap<&str, app::Shortcut> = recordbox_actions().iter().filter(|a| keycmd::old_loop_runs(&app.prefs, a)).filter_map(|a| app.prefs.shortcut_for(a).map(|k| (*a, k))).collect();
    let key = |a: &str| shortcuts.get(a).map(|s| s.key);
    // A press of the action's key with exactly its modifiers (beat jumps also take Shift).
    // The sampler deck's keys work in PERFORMANCE mode only, and there they come before
    // another action on the same key (they are rekordbox's Performance preset).
    let perf = app.performance();
    let smp_keys: Vec<app::Shortcut> = if perf { shortcuts.iter().filter(|(a, _)| sampler_ext::is_sampler_action(a)).map(|(_, s)| *s).collect() } else { vec![] };
    let hit = |a: &str, repeats: bool| {
        let Some(sc) = shortcuts.get(a) else { return false };
        if sampler_ext::is_sampler_action(a) { if !perf { return false; } } else if smp_keys.contains(sc) { return false; }
        let free_shift = a == "jump_back" || a == "jump_fwd";
        ctx.seen(|i| i.events.iter().any(|e| matches!(e, crate::gui::Event::Key { key, pressed: true, repeat, modifiers, .. } if *key == sc.key && (repeats || !*repeat) && sc.mods_match(modifiers, free_shift))))
    };
    let pressed = |a: &str| hit(a, true);
    let released = |a: &str| key(a).map(|k| ctx.seen(|i| i.key_released(k))).unwrap_or(false);
    let first = |a: &str| hit(a, false);
    // (With the jumps; it can be up again by the end of the picture.)
    let shift = ctx.seen(|i| i.modifiers.shift || ["jump_back", "jump_fwd"].iter().filter_map(|a| key(a)).any(|k| i.pressed_with(k).is_some_and(|m| m.shift)));
    let cmd_a = ctx.seen(|i| i.pressed_with(Key::A)).is_some_and(|m| m.command);
    let (up, down, enter, left, right) = (pressed("list_up"), pressed("list_down"), pressed("load"), pressed("jump_back"), pressed("jump_fwd"));
    // Delete also answers to Backspace when it is on its default key.
    let del = pressed("remove") || (shortcuts.get("remove").map(|s| s.name()) == Some("Delete".into()) && ctx.seen(|i| i.pressed_with(Key::Backspace)).is_some_and(|m| m.is_none()));
    if first("play") {
        app.play_pause();
    }
    if first("cue") {
        app.cue_down();
    }
    if released("cue") {
        app.cue_up();
    }
    if first("memory") {
        app.memory_set();
    }
    for k in 0..8 {
        let id = format!("hot{}", k + 1);
        if first(&id) {
            app.hot_cue_down(k as i32);
        }
        if released(&id) {
            app.hot_cue_up();
        }
    }
    // One-shot actions (prefs_ext.rs).
    let mut acts = vec![];
    for (id, _, _, _) in app::ACTIONS {
        if prefs_ext::HELD_ACTIONS.contains(&id) {
            continue;
        }
        if let Some(act) = prefs_ext::Act::parse(id) {
            if hit(id, act.repeats()) {
                acts.push(act);
            }
        }
    }
    for act in acts {
        prefs_ext::run_action(app, act);
    }
    // A sampler pad's key let go: gate samples stop.
    if perf {
        for n in 0..16usize {
            if released(&format!("smp_play{}", n + 1)) {
                app.sampler_pad_up(n);
            }
        }
    }
    // Search Backward / Forward run while their key is held.
    for (id, dir) in [("search_back", -1), ("search_fwd", 1)] {
        if first(id) {
            app.search(dir);
        } else if released(id) && app.searching() == dir {
            app.search(0);
        }
    }
    // Change Focus: with the keyboard focus on the Tree View the arrows move there.
    let tree = app.dialogs.ext.focus_tree;
    if tree && (left || right) {
        prefs_ext::tree_expand(app, right);
    }
    if tree && (up || down) {
        prefs_ext::tree_step(app, if up { -1 } else { 1 });
    }
    let (left, right, up, down) = (left && !tree, right && !tree, up && !tree, down && !tree);
    // In loop adjust the arrows move the loop edge (Shift: 1 ms) instead of jumping.
    if (left || right) && app.deck.x.loop_adjust != 0 && app.loop_active().is_some() {
        app.loop_adjust_step(if left { -1 } else { 1 }, shift);
    } else if left {
        app.beat_jump(-if shift { 1.0 } else { app.prefs.beat_jump });
    } else if right {
        app.beat_jump(if shift { 1.0 } else { app.prefs.beat_jump });
    }
    if up || down {
        if app.list_dirty {
            app.rebuild_list();
        }
        if !app.list.is_empty() {
            let cur = app.anchor.unwrap_or(0);
            let next = if up { cur.saturating_sub(1) } else { (cur + 1).min(app.list.len() - 1) };
            let next = if app.anchor.is_none() { 0 } else { next };
            app.set_anchor(next);
            app.selected.clear();
            app.selected.insert(app.list[next]);
            app.scroll_to_selected = true;
        }
    }
    if enter {
        if let Some(id) = app.anchor_id.filter(|id| app.list.contains(id)) {
            app.load_track(id);
        }
    }
    if cmd_a {
        app.selected = app.list.iter().copied().collect();
    }
    // (In the window with duplicates it is for those.)
    if del && !app.dupes.open && !app.selected.is_empty() && app.dialogs.confirm_remove.is_none() {
        if let Some(pl) = app.is_manual_playlist() {
            let s = app.selected.clone();
            app.remove_from_playlist(pl, &s);
            // (The rows are gone: nothing of them stays selected.)
            if !app.prefs.rb.library_protection {
                app.selected.clear();
            }
        } else if matches!(app.view, app::View::Collection | app::View::Category { .. } | app::View::Playlist(_) | app::View::Related | app::View::Matching | app::View::Suggest(_)) {
            // Anywhere else that lists collection tracks the key is the track menu's "Remove
            // from Collection", which asks first (the Tag List and the histories have their
            // own removal in ui_browser.rs).
            let sel: Vec<i64> = app.list.iter().copied().filter(|t| app.selected.contains(t)).collect();
            if !sel.is_empty() {
                app.dialogs.confirm_remove = Some(sel);
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if midi::cli(&args) {
        return;
    }
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1).cloned());
    let shot_mode = screenshot.is_some();
    if let Err(e) = windows::run(shot_mode, |ctx| Gui { app: App::new(ctx, screenshot) }) {
        eprintln!("recordbox: no window: {e}");
        std::process::exit(1);
    }
}
