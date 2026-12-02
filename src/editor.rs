use crate::lfo::shape_value;
use crate::presets::{current, KEPT, PRESETS};
use crate::user_presets::{Factory, PresetMenu};
use crate::{OpenVibrato, ShapeParam, Shared, VibratoParams, FLOOR_DB};
use egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape as Path, Stroke, Vec2};
use nice_plug::{context::gui::GuiContext, editor::dpi::LogicalSize, prelude::*};
use nice_plug_egui::{
    create_egui_editor, resizable_window::ResizableWindow, EguiEditor, EguiEditorState,
    EguiNiceSettings, NiceEguiApp, RepaintNotifier,
};
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

const BACKGROUND: Color32 = Color32::from_rgb(18, 22, 28);
const PANEL: Color32 = Color32::from_rgb(27, 34, 43);
const GRAPH: Color32 = Color32::from_rgb(13, 17, 23);
const GRID: Color32 = Color32::from_rgb(44, 53, 66);
const FAINT: Color32 = Color32::from_rgb(28, 35, 45);
const LABEL: Color32 = Color32::from_rgb(130, 142, 158);
const TEXT: Color32 = Color32::from_gray(220);
const ACCENT: Color32 = Color32::from_rgb(240, 150, 110);
const RIGHT: Color32 = Color32::from_rgb(120, 190, 235);
const NEGATIVE: Color32 = Color32::from_rgb(110, 170, 230);
const NOTE: Color32 = Color32::from_rgb(240, 160, 70);
const LEVEL: Color32 = Color32::from_rgb(90, 200, 130);
const HOT: Color32 = Color32::from_rgb(235, 80, 70);
const DIM: Color32 = Color32::from_gray(80);

const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(1020.0, 560.0);
const MIN_SIZE: LogicalSize<f32> = LogicalSize::new(980.0, 520.0);

const METER_MIN: f32 = -60.0;
const METER_MAX: f32 = 6.0;
const FALL_DB_PER_SECOND: f32 = 30.0;
/// How many frames of pitch motion the trace keeps.
const HISTORY: usize = 300;

pub type Editor = EguiEditor<VibratoEditor>;

pub fn default_state() -> Arc<EguiEditorState> {
    EguiEditorState::from_size(WINDOW_SIZE, 1.0)
}

pub fn create(editor_state: Arc<EguiEditorState>, params: Arc<VibratoParams>, shared: Arc<Shared>) -> Option<Editor> {
    create_egui_editor(
        editor_state,
        RepaintNotifier::new(),
        EguiNiceSettings::new().with_resize_hint(ResizeHint::resizable().with_min_logical_size(MIN_SIZE)),
        VibratoEditor {
            presets: PresetMenu::new(OpenVibrato::NAME, OpenVibrato::CLAP_ID, &KEPT, params.user_preset.clone()),
            params,
            shared,
            gui: None,
            meters: Meters::default(),
            history: VecDeque::with_capacity(HISTORY),
        },
    )
}

/// The meters as drawn: they jump up to a new peak and fall back slowly.
struct Meters {
    input: [f32; 2],
    output: [f32; 2],
    last: Option<Instant>,
}

impl Default for Meters {
    fn default() -> Self {
        Self { input: [FLOOR_DB; 2], output: [FLOOR_DB; 2], last: None }
    }
}

impl Meters {
    fn update(&mut self, shared: &Shared) {
        let now = Instant::now();
        let fall = self.last.map_or(0.0, |t| (now - t).as_secs_f32()) * FALL_DB_PER_SECOND;
        self.last = Some(now);
        for c in 0..2 {
            self.input[c] = (self.input[c] - fall).max(shared.input_peak[c].swap(FLOOR_DB, Ordering::Relaxed));
            self.output[c] = (self.output[c] - fall).max(shared.output_peak[c].swap(FLOOR_DB, Ordering::Relaxed));
        }
    }
}

/// Where the pitch was at one editor frame.
#[derive(Clone, Copy)]
struct Snapshot {
    cents: [f32; 2],
}

impl Snapshot {
    fn read(shared: &Shared) -> Self {
        Self { cents: std::array::from_fn(|c| shared.cents[c].load(Ordering::Relaxed)) }
    }
}

pub struct VibratoEditor {
    params: Arc<VibratoParams>,
    shared: Arc<Shared>,
    /// Only set while the window is open.
    gui: Option<GuiContext>,
    meters: Meters,
    /// The newest snapshot is at the back.
    history: VecDeque<Snapshot>,
    /// The preset menu, with the user presets (ADR 0014).
    presets: PresetMenu,
}

impl NiceEguiApp for VibratoEditor {
    fn build(
        &mut self,
        ctx: egui::Context,
        gui: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.6);
        ctx.set_global_style(style);
        self.gui = Some(gui);
        self.presets.refresh();
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui = None;
        self.history.clear();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        let Some(gui) = self.gui.as_ref() else {
            return;
        };
        let setter = &gui.param_setter();
        let (params, shared) = (&*self.params, &*self.shared);
        self.meters.update(shared);
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(Snapshot::read(shared));
        let (meters, history) = (&self.meters, &self.history);
        ui.ctx().request_repaint();

        ResizableWindow::new("resize")
            .min_size(Vec2::new(MIN_SIZE.width, MIN_SIZE.height))
            .show(ui, |ui| {
                egui::Frame::default().inner_margin(10.0).show(ui, |ui| {
                    top_bar(ui, gui, setter, params, shared, &mut self.presets);
                    ui.add_space(6.0);

                    let full = ui.available_rect_before_wrap();
                    ui.allocate_rect(full, Sense::hover());
                    let gap = 10.0;
                    let bottom = Rect::from_min_max(Pos2::new(full.left(), full.bottom() - 150.0), full.max);
                    let top = Rect::from_min_max(full.min, Pos2::new(full.right(), bottom.top() - gap));
                    let meters_rect = Rect::from_min_max(Pos2::new(top.right() - 120.0, top.top()), top.max);
                    let lfo_rect = Rect::from_min_max(
                        Pos2::new(meters_rect.left() - gap - 230.0, top.top()),
                        Pos2::new(meters_rect.left() - gap, top.bottom()),
                    );
                    let motion_rect = Rect::from_min_max(top.min, Pos2::new(lfo_rect.left() - gap, top.bottom()));

                    motion_view(ui, motion_rect, params, shared, history);
                    lfo_view(ui, lfo_rect, params, shared);
                    level_meters(ui, meters_rect, meters, shared);
                    if params.advanced_view.load(Ordering::Relaxed) {
                        controls(ui, setter, bottom, params, shared);
                    } else {
                        simple_controls(ui, setter, bottom, params);
                    }
                });
            });
    }
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

fn top_bar(
    ui: &mut egui::Ui,
    gui: &GuiContext,
    setter: &ParamSetter,
    params: &VibratoParams,
    shared: &Shared,
    presets: &mut PresetMenu,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("OPEN VIBRATO").size(17.0).strong().color(Color32::from_gray(225)));
        ui.add_space(14.0);
        let advanced = params.advanced_view.load(Ordering::Relaxed);
        for (text, value, hover) in [
            ("SIMPLE", false, "The main controls only. The hidden ones keep working as set"),
            ("ADVANCED", true, "Every control: tempo sync, spread and output"),
        ] {
            if ui.add_sized([76.0, 22.0], egui::Button::selectable(advanced == value, text)).on_hover_text(hover).clicked() {
                params.advanced_view.store(value, Ordering::Relaxed);
            }
        }
        ui.add_space(14.0);
        let shape = params.shape.value();
        for (s, text, hover) in [
            (ShapeParam::Sine, "SINE", "A smooth wobble: the pitch glides up and down"),
            (ShapeParam::Triangle, "TRIANGLE", "The pitch flips between sharp and flat, a quicker, choppier shake"),
        ] {
            if ui
                .add_sized([76.0, 22.0], egui::Button::selectable(shape == s, text).wrap_mode(egui::TextWrapMode::Extend))
                .on_hover_text(hover)
                .clicked()
                && shape != s
            {
                set(setter, &params.shape, s);
            }
        }
        ui.add_space(14.0);
        ui.label(RichText::new("PRESET").color(LABEL));
        let factory: Vec<Factory> = PRESETS.iter().map(|p| Factory { name: p.name, description: p.description }).collect();
        let selected = current(params).and_then(|c| PRESETS.iter().position(|p| p.name == c.name));
        if let Some(preset) = presets.ui(ui, params, gui, &factory, selected).and_then(|i| PRESETS.get(i)) {
            preset.apply(params, gui);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let tempo = shared.tempo.load(Ordering::Relaxed);
            let playing = shared.playing.load(Ordering::Relaxed);
            let text = if tempo > 0.0 { format!("{tempo:.1} BPM") } else { "no host tempo (120 BPM)".to_owned() };
            ui.label(RichText::new(text).color(if playing { ACCENT } else { LABEL }));
        });
    });
}

/// The pitch over the last few seconds, in cents either side of the original: left solid,
/// right faint.
fn motion_view(ui: &mut egui::Ui, rect: Rect, params: &VibratoParams, shared: &Shared, history: &VecDeque<Snapshot>) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, GRAPH);
    let plot = Rect::from_min_max(rect.min + Vec2::new(44.0, 32.0), rect.max - Vec2::new(14.0, 24.0));
    // The range is a round number of cents a little over the depth, the same both ways.
    let depth = params.depth.value();
    let step = if depth > 60.0 { 50.0 } else if depth > 25.0 { 20.0 } else if depth > 10.0 { 10.0 } else { 5.0 };
    let limit = ((depth * 1.1 + step * 0.5) / step).ceil().max(1.0) * step;
    let y_of = |cents: f32| plot.center().y - (cents / limit).clamp(-1.0, 1.0) * plot.height() * 0.5;
    let mut cents = -limit;
    while cents <= limit + 0.01 {
        let y = y_of(cents);
        let color = if cents.abs() < 0.01 { GRID } else { FAINT };
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0, color));
        painter.text(Pos2::new(plot.left() - 6.0, y), Align2::RIGHT_CENTER, format!("{cents:+.0}"), FontId::proportional(10.0), DIM);
        cents += step;
    }
    painter.text(Pos2::new(plot.left() - 6.0, plot.bottom() + 6.0), Align2::RIGHT_TOP, "cents", FontId::proportional(10.0), DIM);
    painter.text(Pos2::new(plot.right(), plot.bottom() + 6.0), Align2::RIGHT_TOP, "now", FontId::proportional(10.0), DIM);

    // The depth knob's range, shaded.
    painter.rect_filled(Rect::from_x_y_ranges(plot.x_range(), y_of(depth)..=y_of(-depth)), 0.0, ACCENT.gamma_multiply(0.06));

    let stereo = shared.channels.load(Ordering::Relaxed) > 1;
    let n = history.len();
    if n >= 2 {
        let x_of = |i: usize| plot.right() - (n - 1 - i) as f32 / (HISTORY - 1) as f32 * plot.width();
        for c in (0..if stereo { 2 } else { 1 }).rev() {
            let points: Vec<Pos2> = history.iter().enumerate().map(|(i, snap)| Pos2::new(x_of(i), y_of(snap.cents[c]))).collect();
            let (color, width) = if c == 0 { (ACCENT, 2.0) } else { (RIGHT.gamma_multiply(0.6), 1.4) };
            painter.add(Path::line(points, Stroke::new(width, color)));
        }
        if let Some(last) = history.back() {
            painter.circle_filled(Pos2::new(plot.right(), y_of(last.cents[0])), 4.5, ACCENT);
        }
    }

    painter.text(rect.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, "PITCH", FontId::proportional(12.0), LABEL);
    painter.text(
        rect.left_top() + Vec2::new(60.0, 8.0),
        Align2::LEFT_TOP,
        if stereo { "change over time  (left solid, right faint)" } else { "change over time" },
        FontId::proportional(12.0),
        DIM,
    );
    painter.text(
        rect.right_top() + Vec2::new(-12.0, 8.0),
        Align2::RIGHT_TOP,
        format!("{}  {}", params.shape, params.depth),
        FontId::proportional(12.0),
        TEXT,
    );
}

/// One cycle of the LFO with a dot where each channel is in it.
fn lfo_view(ui: &mut egui::Ui, rect: Rect, params: &VibratoParams, shared: &Shared) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, GRAPH);
    let plot = Rect::from_min_max(rect.min + Vec2::new(12.0, 34.0), rect.max - Vec2::new(12.0, 40.0));
    let shape = params.shape.value().shape().shape();
    let y_of = |v: f32| plot.center().y - v * plot.height() * 0.5;
    painter.line_segment([Pos2::new(plot.left(), plot.center().y), Pos2::new(plot.right(), plot.center().y)], Stroke::new(1.0, GRID));
    for v in [-1.0, 1.0] {
        painter.line_segment([Pos2::new(plot.left(), y_of(v)), Pos2::new(plot.right(), y_of(v))], Stroke::new(1.0, FAINT));
    }
    let points: Vec<Pos2> = (0..=300)
        .map(|i| {
            let p = i as f32 / 300.0;
            Pos2::new(plot.left() + p * plot.width(), y_of(shape_value(shape, p as f64)))
        })
        .collect();
    painter.add(Path::line(points, Stroke::new(2.0, LABEL.gamma_multiply(0.6))));

    let stereo = shared.channels.load(Ordering::Relaxed) > 1;
    let spread = params.spread.value() / 360.0;
    let phase = shared.phase.load(Ordering::Relaxed);
    if stereo && spread > 0.0 {
        let p = (phase + spread).rem_euclid(1.0);
        let pos = Pos2::new(plot.left() + p * plot.width(), y_of(shape_value(shape, p as f64)));
        painter.circle_stroke(pos, 4.5, Stroke::new(1.5, RIGHT));
    }
    let pos = Pos2::new(plot.left() + phase * plot.width(), y_of(shape_value(shape, phase as f64)));
    painter.circle_filled(pos, 5.0, ACCENT);

    painter.text(rect.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, "LFO", FontId::proportional(12.0), LABEL);
    let rate = if params.sync.value() { params.division.to_string() } else { params.rate.to_string() };
    painter.text(rect.right_top() + Vec2::new(-12.0, 8.0), Align2::RIGHT_TOP, rate, FontId::proportional(12.0), TEXT);
    let legend = if stereo { "dot: left   ring: right" } else { "the delay's sweep" };
    painter.text(Pos2::new(rect.center().x, rect.bottom() - 12.0), Align2::CENTER_BOTTOM, legend, FontId::proportional(11.0), DIM);
}

fn level_meters(ui: &mut egui::Ui, rect: Rect, meters: &Meters, shared: &Shared) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, PANEL);
    let channels = shared.channels.load(Ordering::Relaxed).clamp(1, 2);
    let bars = Rect::from_min_max(rect.min + Vec2::new(8.0, 30.0), Pos2::new(rect.right() - 8.0, rect.bottom() - 30.0));
    let column = bars.width() / 2.0;
    let y_of = |db: f32| bars.bottom() - ((db - METER_MIN) / (METER_MAX - METER_MIN)).clamp(0.0, 1.0) * bars.height();
    for (index, (title, values)) in [("IN", &meters.input), ("OUT", &meters.output)].into_iter().enumerate() {
        let area = Rect::from_min_size(Pos2::new(bars.left() + column * index as f32, bars.top()), Vec2::new(column, bars.height()));
        let width = (column - 14.0) / channels as f32;
        for (c, &db) in values[..channels].iter().enumerate() {
            let left = area.left() + 5.0 + c as f32 * (width + 3.0);
            let bar = Rect::from_min_max(Pos2::new(left, area.top()), Pos2::new(left + width, area.bottom()));
            painter.rect_filled(bar, 2.0, GRAPH);
            let color = if db > 0.0 { HOT } else if db > -6.0 { Color32::from_rgb(230, 200, 80) } else { LEVEL };
            painter.rect_filled(Rect::from_min_max(Pos2::new(bar.left(), y_of(db)), bar.max), 2.0, color);
        }
        let y0 = y_of(0.0);
        painter.line_segment([Pos2::new(area.left() + 3.0, y0), Pos2::new(area.right() - 3.0, y0)], Stroke::new(1.0, LABEL));
        painter.text(Pos2::new(area.center().x, rect.top() + 10.0), Align2::CENTER_TOP, title, FontId::proportional(12.0), LABEL);
        let peak = values[..channels].iter().copied().fold(FLOOR_DB, f32::max);
        let text = if peak <= METER_MIN { "-∞".to_owned() } else { format!("{peak:.1}") };
        painter.text(Pos2::new(area.center().x, bars.bottom() + 6.0), Align2::CENTER_TOP, text, FontId::proportional(12.0), TEXT);
    }
}

const RATE_HOVER: &str = "The LFO's speed in cycles per second";
const DIVISION_HOVER: &str = "The LFO's cycle as a note length at the host's tempo. A bar is four beats";
const DEPTH_HOVER: &str = "How far the pitch goes up, in cents (100 is a semitone). It holds at any rate, down to the longest sweep the delay allows";

/// The two sections of knobs along the bottom.
fn controls(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &VibratoParams, shared: &Shared) {
    let gap = 10.0;
    let cell = (rect.width() - 2.0 * gap) / 12.0;
    let mod_rect = Rect::from_min_max(rect.min, Pos2::new(rect.left() + 7.0 * cell, rect.bottom()));
    let out_rect = Rect::from_min_max(Pos2::new(mod_rect.right() + gap, rect.top()), Pos2::new(mod_rect.right() + gap + 2.0 * cell, rect.bottom()));
    let knob_area = |r: Rect, i: usize| Rect::from_min_size(Pos2::new(r.left() + cell * i as f32, r.top() + 30.0), Vec2::new(cell, 84.0));

    for (r, title) in [(mod_rect, "MODULATION"), (out_rect, "OUTPUT")] {
        ui.painter().rect_filled(r, 6.0, PANEL);
        ui.painter().text(r.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, title, FontId::proportional(12.0), LABEL);
    }
    let stereo = shared.channels.load(Ordering::Relaxed) > 1;

    let sync = params.sync.value();
    if sync {
        knob(ui, setter, &params.division, "RATE", DIVISION_HOVER, true, 0.0, knob_area(mod_rect, 0));
    } else {
        knob(ui, setter, &params.rate, "RATE", RATE_HOVER, true, 0.0, knob_area(mod_rect, 0));
    }
    knob(ui, setter, &params.depth, "DEPTH", DEPTH_HOVER, true, 0.0, knob_area(mod_rect, 1));
    knob(ui, setter, &params.spread, "SPREAD", "How far ahead the right channel's LFO runs of the left's. 180° moves them in opposite directions", stereo, 0.0, knob_area(mod_rect, 2));
    {
        let area = Rect::from_min_max(Pos2::new(mod_rect.left() + cell * 3.0 + 8.0, mod_rect.top() + 34.0), Pos2::new(mod_rect.left() + cell * 4.0 + 8.0, mod_rect.top() + 100.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        child.spacing_mut().item_spacing = Vec2::new(4.0, 8.0);
        let w = area.width();
        if child.add_sized([w, 24.0], egui::Button::selectable(!sync, "Hz")).on_hover_text("A free rate in Hz").clicked() && sync {
            set(setter, &params.sync, false);
        }
        if child
            .add_sized([w, 24.0], egui::Button::selectable(sync, "SYNC"))
            .on_hover_text("Lock the rate to the host's tempo, and the LFO to the song position while it plays")
            .clicked()
            && !sync
        {
            set(setter, &params.sync, true);
        }
    }
    let zero = params.output.preview_normalized(0.0);
    knob(ui, setter, &params.output, "OUTPUT", "The level of the vibrato's output", true, zero, knob_area(out_rect, 0));
}

/// The simple view's knobs, and a note on what the advanced view adds, in orange when a
/// control it hides is shaping the sound.
fn simple_controls(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &VibratoParams) {
    let gap = 10.0;
    // The same knob spacing as the advanced view, so knobs don't jump when switching.
    let cell = (rect.width() - 2.0 * gap) / 12.0;
    let mod_rect = Rect::from_min_max(rect.min, Pos2::new(rect.left() + 2.0 * cell, rect.bottom()));
    let note_rect = Rect::from_min_max(Pos2::new(mod_rect.right() + gap, rect.top()), rect.max);
    let knob_area = |r: Rect, i: usize| Rect::from_min_size(Pos2::new(r.left() + cell * i as f32, r.top() + 30.0), Vec2::new(cell, 84.0));

    for (r, title) in [(mod_rect, "MODULATION"), (note_rect, "ADVANCED")] {
        ui.painter().rect_filled(r, 6.0, PANEL);
        ui.painter().text(r.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, title, FontId::proportional(12.0), LABEL);
    }

    if params.sync.value() {
        knob(ui, setter, &params.division, "RATE", DIVISION_HOVER, true, 0.0, knob_area(mod_rect, 0));
    } else {
        knob(ui, setter, &params.rate, "RATE", RATE_HOVER, true, 0.0, knob_area(mod_rect, 0));
    }
    knob(ui, setter, &params.depth, "DEPTH", DEPTH_HOVER, true, 0.0, knob_area(mod_rect, 1));

    let area = Rect::from_min_max(note_rect.min + Vec2::new(12.0, 34.0), note_rect.max - Vec2::new(12.0, 12.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    let ui = &mut child;
    ui.spacing_mut().item_spacing = Vec2::new(4.0, 8.0);
    ui.label(RichText::new("Tempo sync, stereo spread and the output level are in the advanced view.").color(DIM));
    let hidden = params.hidden_changes();
    if !hidden.is_empty() {
        let text = format!("Also set in Advanced: {}", hidden.join(", "));
        let label = egui::Label::new(RichText::new(text).color(NOTE)).truncate().sense(Sense::click());
        if ui.add(label).on_hover_text("These controls are hidden here but still shape the sound. Click to show them").clicked() {
            params.advanced_view.store(true, Ordering::Relaxed);
        }
    }
}


/// A knob with its name and value under it. Drag up and down to turn it (hold Shift for fine
/// steps), double-click to reset it. The arc fills from `origin`, a normalized value.
#[allow(clippy::too_many_arguments)]
fn knob<P: Param>(ui: &mut egui::Ui, setter: &ParamSetter, param: &P, label: &str, hover: &str, enabled: bool, origin: f32, area: Rect) {
    let size = 44.0;
    let knob_rect = Rect::from_center_size(Pos2::new(area.center().x, area.top() + size / 2.0), Vec2::splat(size));
    let id = ui.scope_id().with(label);
    let response = ui.interact(knob_rect, id, Sense::click_and_drag()).on_hover_text(hover);

    if response.double_clicked() {
        set(setter, param, param.default_plain_value());
    } else if response.drag_started() {
        setter.begin_set_parameter(param);
        let start = param.unmodulated_normalized_value();
        ui.data_mut(|d| d.insert_temp(id, start));
    } else if response.dragged() {
        // Accumulate the drag separately, since the parameter rounds to its step size.
        let fine = ui.input(|i| i.modifiers.shift);
        let delta = -response.drag_delta().y / if fine { 1000.0 } else { 200.0 };
        let normalized = ui.data_mut(|d| {
            let value = d.get_temp_mut_or(id, param.unmodulated_normalized_value());
            *value = (*value + delta).clamp(0.0, 1.0);
            *value
        });
        setter.set_parameter_normalized(param, normalized);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(param);
    }

    let painter = ui.painter();
    let centre = knob_rect.center();
    let radius = size / 2.0 - 3.0;
    let (start, sweep) = (0.75 * PI, 1.5 * PI);
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        (0..=32)
            .map(|i| centre + Vec2::angled(start + sweep * (from + (to - from) * i as f32 / 32.0)) * radius)
            .collect()
    };
    let value = param.unmodulated_normalized_value();
    let accent = if !enabled {
        DIM
    } else if value < origin {
        NEGATIVE
    } else {
        ACCENT
    };
    painter.add(Path::line(arc(0.0, 1.0), Stroke::new(4.0, GRID)));
    painter.add(Path::line(arc(origin.min(value), origin.max(value)), Stroke::new(4.0, accent)));
    let hovered = response.hovered() || response.dragged();
    painter.circle_filled(centre, radius - 6.0, Color32::from_gray(if hovered { 70 } else { 55 }));
    let angle = start + sweep * value;
    painter.line_segment(
        [centre + Vec2::angled(angle) * (radius - 14.0), centre + Vec2::angled(angle) * (radius - 7.0)],
        Stroke::new(3.0, if enabled { Color32::WHITE } else { DIM }),
    );
    painter.text(
        Pos2::new(area.center().x, knob_rect.bottom() + 5.0),
        Align2::CENTER_TOP,
        label,
        FontId::proportional(12.0),
        if enabled { Color32::from_gray(225) } else { DIM },
    );
    painter.text(
        Pos2::new(area.center().x, knob_rect.bottom() + 21.0),
        Align2::CENTER_TOP,
        param.to_string(),
        FontId::proportional(12.0),
        if enabled { LABEL } else { DIM },
    );
}
