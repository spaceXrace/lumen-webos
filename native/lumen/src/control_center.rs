use crate::anim::{Anim, EASE_GROW, EASE_IN, EASE_OUT};
use crate::draw::{decoded, Draw, Glass, Style};
use crate::gfx::{Tex, DESIGN_H, DESIGN_W};
use crate::home::{pill_left, Key};
use crate::inputs::{self, Input};
use crate::look::Look;
use crate::root::PICTURE_MODES;
use crate::settings::Settings;
use crate::text::Shadow;
use crate::tvcontrols::{self, Controls, DEFAULT_SOUND_OUTPUTS};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Controls,
    Inputs(Vec<String>),
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct SoundConfig {
    pub outputs: Option<Vec<String>>,
    pub bt_names: Vec<(String, String)>,
    pub modes: Vec<String>,
}

impl SoundConfig {
    pub fn from_settings(settings: &Settings) -> SoundConfig {
        SoundConfig {
            outputs: settings.sound_outputs.clone(),
            bt_names: settings.sound_bt_names.clone(),
            modes: settings.sound_modes.clone(),
        }
    }

    fn bt_name(&self, id: &str) -> Option<&str> {
        self.bt_names.iter().find(|(k, _)| k == id).map(|(_, v)| v.as_str())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Outcome {
    Stay,
    Close,
    CloseDown,
    Open(String),
    Action(&'static str),
    Setting(&'static str, Value),
    Toast(String, bool),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cell {
    Sound,
    Picture,
    Clock,
    Sleep,
    Art,
    ScreenOff,
    Settings,
    Backlight,
    Eye,
    Restart,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum OptionKind {
    Output,
    SoundMode,
    Other,
}

#[derive(Clone, PartialEq, Debug)]
struct MenuItem {
    value: String,
    label: String,
    sub: Option<String>,
    glyph: &'static str,
    kind: OptionKind,
    active: bool,
    section: Option<&'static str>,
}

type Grid = &'static [&'static [(Cell, usize)]];

const SMALL_ROW: &[(Cell, usize)] = &[(Cell::Art, 1), (Cell::Settings, 1), (Cell::ScreenOff, 1), (Cell::Restart, 1)];
const GRID: Grid = &[
    &[(Cell::Sound, 2), (Cell::Picture, 2)],
    &[(Cell::Clock, 2), (Cell::Sleep, 2)],
    SMALL_ROW,
    &[(Cell::Backlight, 3), (Cell::Eye, 1)],
];
const QUICK_GRID: Grid = &[
    &[(Cell::Sound, 2), (Cell::Picture, 2)],
    &[(Cell::Backlight, 3), (Cell::Eye, 1)],
    SMALL_ROW,
];
const COLUMNS: usize = 4;
const SLEEP_CHOICES: [&str; 7] = ["off", "10", "30", "60", "90", "120", "180"];

const UNIT: f32 = 90.0;
const GAP: f32 = 18.0;
const RIGHT_EDGE: f32 = 125.0;
const PANEL_TOP: f32 = 150.0;
const QUICK_RIGHT_EDGE: f32 = 64.0;
const QUICK_TOP: f32 = 64.0;
const CONTROLS_W: f32 = 4.0 * UNIT + 3.0 * GAP;
const INPUTS_W: f32 = 3.0 * UNIT + 2.0 * GAP;
const CAPTION_H: f32 = 30.0;
const OPT_H: f32 = 72.0;
const OPT_GAP: f32 = 12.0;
const SECTION_H: f32 = 30.0;
const SECTION_GAP: f32 = 24.0;
const PILL_PAD: f32 = 18.0;
const FOCUS_LIFT: f32 = 1.1;
const PRESS_LIFT: f32 = 1.03;
const BUTTON: f32 = 58.0;
const BUTTON_TOP: f32 = 64.0;
const CONTROLS_BUTTON: usize = 0;
const INPUTS_BUTTON: usize = 2;
const CONTROLS_GROW_MS: f32 = 460.0;
const INPUTS_GROW_MS: f32 = 260.0;
const GROW_FROM: f32 = 0.6;
const DOUBLE_DOWN_MS: u32 = 1000;
const BACKLIGHT_STEP: i32 = 5;
const BACKLIGHT_DELAY_MS: u64 = 300;
const OPEN_MS: f32 = 330.0;
const CLOSE_MS: f32 = 300.0;
const LONG_LIST: usize = 4;
const LONG_STRETCH: f32 = 0.85;
const GRID_SHRINK: f32 = 0.15;
const SHAPE_BY: f32 = 0.35;
const GROW: [f32; 11] = [0.0, 0.12, 0.35, 0.6, 0.8, 0.9, 0.94, 0.97, 0.985, 0.995, 1.0];
const FILL_STOPS: [(f32, f32); 3] = [(0.0, 0.36), (0.45, 0.16), (1.0, 0.26)];
const FILL_UNFOCUSED: f32 = 0.6;
const FILL_RIM_LIGHT: f32 = 0.6;
const FILL_RIM_DARK_SIDE: f32 = 0.3;
const FILL_GLOW: (f32, f32) = (16.0, 0.1);
const FILL_SHADOW: (f32, f32, f32) = (4.0, 14.0, 0.18);

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const GLYPH_INK: [f32; 3] = [1.0, 1.0, 1.0];
const GLYPH_ALPHA: f32 = 0.9;
const ACCENT_ON: [f32; 3] = [64.0 / 255.0, 196.0 / 255.0, 1.0];
const GLASS_INK_SHADOW: [Shadow; 1] = [Shadow { drop: 1, blur: 8, strength: 0.35 }];
const CAPTION_SHADOW: [Shadow; 1] = [Shadow { drop: 2, blur: 10, strength: 0.6 }];
const NAME: Style = Style { px: 22, weight: "600", spacing_em: 0.0, feature: "", ink: WHITE, shadows: &GLASS_INK_SHADOW };
const SUB: Style = Style { weight: "400", ..NAME };
const NUMBER: Style = Style { weight: "500", ..NAME };
const CAPTION: Style = Style { shadows: &CAPTION_SHADOW, ..NAME };
const SECTION: Style = Style { px: 17, weight: "600", spacing_em: 0.06, feature: "", ink: WHITE, shadows: &CAPTION_SHADOW };

const SPEAKER: &str = "M4 9.5h3.5L12 6v12l-4.5-3.5H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11";
const BLUETOOTH: &str = "M7 7.5l10 9-5 4V3.5l5 4-10 9";
const HEADPHONES: &str = "M4.5 14v-2a7.5 7.5 0 0 1 15 0v2M4.5 14h2.5v5.5H5.5a1 1 0 0 1-1-1V14zM19.5 14H17v5.5h1.5a1 1 0 0 0 1-1V14z";
const RECEIVER: &str = "M3.5 7.5h17v9h-17zM7 12h6M15.5 12a1.2 1.2 0 1 0 2.4 0 1.2 1.2 0 1 0-2.4 0M6 16.5v1.5M18 16.5v1.5";
const EQUALIZER: &str = "M6 5v14M12 5v14M18 5v14M4 9.5h4M10 14.5h4M16 10.5h4";
const PICTURE: &str = "M3.5 5.5h17v11h-17zM8 20h8M12 16.5V20";
const MOON: &str = "M20 14.5A8.5 8.5 0 1 1 9.5 4a6.8 6.8 0 0 0 10.5 10.5z";
const TIMER: &str = "M12 8v4.5l3 1.8M12 4.5a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM9.5 2.5h5";
const GEAR: &str = "M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58c.18-.14.23-.41.12-.61l-1.92-3.32c-.12-.22-.37-.29-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54c-.04-.24-.24-.41-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58c-.18.14-.23.41-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z";
const IMAGE: &str = "M3.5 5h17v14h-17zM3.5 15.5l5-5 4 4 3-3 5 5M15.5 9.3a.8.8 0 1 0 0-.1";
const POWER: &str = "M12 3.5v8M7 6.5a7.5 7.5 0 1 0 10 0";
const RESTART: &str = "M19 12a7 7 0 1 1-2.2-5.1M19 4.5V8h-3.5";
const SUN: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4";
const EYE: &str = "M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z";
const STAND_IN_ICON: &str = "hdmigeneric.png";

static BACKLIGHT_WAITING: Mutex<Option<(u64, i32)>> = Mutex::new(None);
static BACKLIGHT_TURN: AtomicU64 = AtomicU64::new(0);

const BT_POLL_MS: &[u64] = &[1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500, 1500];
const OUTPUT_POLL_MS: &[u64] = &[1000, 2000, 2500];

fn toast_later(text: impl Into<String>, error: bool) {
    let text = text.into();
    crate::post(move |app| {
        app.home.toast(&text, error, crate::ticks());
        app.redraw = true;
    });
}

fn backlight_soon(level: i32) {
    let turn = BACKLIGHT_TURN.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut waiting) = BACKLIGHT_WAITING.lock() {
        *waiting = Some((turn, level));
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(BACKLIGHT_DELAY_MS));
        send_waiting_backlight(Some(turn));
    });
}

fn send_waiting_backlight(only: Option<u64>) {
    let level = BACKLIGHT_WAITING.lock().ok().and_then(|mut waiting| {
        let taken = match *waiting {
            Some((turn, level)) if only.is_none_or(|o| o == turn) => Some(level),
            _ => None,
        };
        if taken.is_some() {
            *waiting = None;
        }
        taken
    });
    if let Some(level) = level {
        tvcontrols::set_backlight(level, |done| {
            if done.is_err() {
                toast_later("Couldn't change the backlight", true);
            }
        });
    }
}

fn cell_span_at(grid: Grid, row: usize, x: usize) -> (Cell, usize, usize) {
    let mut start = 0;
    for &(cell, span) in grid[row] {
        if x < start + span {
            return (cell, start, span);
        }
        start += span;
    }
    let (last, span) = grid[row][grid[row].len() - 1];
    (last, COLUMNS - span, span)
}

fn cell_at(grid: Grid, row: usize, x: usize) -> (Cell, usize) {
    let (cell, start, _) = cell_span_at(grid, row, x);
    (cell, start)
}

fn vertical_x(grid: Grid, row: usize, x: usize, next_row: usize) -> usize {
    let (_, start, span) = cell_span_at(grid, row, x);
    if span == 1 {
        return start;
    }
    let (_, cand_start, cand_span) = cell_span_at(grid, next_row, x);
    if cand_start >= start && cand_start + cand_span <= start + span {
        return x;
    }
    let cur_center = 2 * start + span;
    let mut best_start = 0;
    let mut best_dist = usize::MAX;
    let mut col = 0;
    for &(_, s) in grid[next_row] {
        let dist = (2 * col + s).abs_diff(cur_center);
        if dist < best_dist {
            best_dist = dist;
            best_start = col;
        }
        col += s;
    }
    best_start
}

fn start_of(grid: Grid, row: usize, i: usize) -> usize {
    grid[row][..i].iter().map(|c| c.1).sum()
}

fn cell_box(grid: Grid, cell: Cell) -> (f32, f32, f32, f32) {
    for (row, cells) in grid.iter().enumerate() {
        if let Some(i) = cells.iter().position(|c| c.0 == cell) {
            let span = cells[i].1 as f32;
            return (start_of(grid, row, i) as f32 * (UNIT + GAP), row as f32 * (UNIT + GAP), span * UNIT + (span - 1.0) * GAP, UNIT);
        }
    }
    (0.0, 0.0, UNIT, UNIT)
}

fn cell_index(grid: Grid, cell: Cell) -> usize {
    grid.iter().flat_map(|cells| cells.iter()).position(|c| c.0 == cell).unwrap_or(0)
}

fn cell_label(cell: Cell) -> &'static str {
    match cell {
        Cell::Sound => "Sound",
        Cell::Picture => "Picture",
        Cell::Clock => "Clock",
        Cell::Sleep => "Sleep",
        Cell::Art => "Screensaver",
        Cell::ScreenOff => "Screen off",
        Cell::Settings => "All settings",
        Cell::Backlight => "Backlight",
        Cell::Eye => "Eye Comfort",
        Cell::Restart => "Restart",
    }
}

fn circle_glyph(cell: Cell) -> &'static str {
    match cell {
        Cell::Settings => GEAR,
        Cell::Art => IMAGE,
        Cell::ScreenOff => POWER,
        Cell::Restart => RESTART,
        _ => EYE,
    }
}

fn list_glyph(cell: Cell) -> &'static str {
    match cell {
        Cell::Sound => SPEAKER,
        Cell::Picture => PICTURE,
        Cell::Sleep => MOON,
        _ => TIMER,
    }
}

fn output_glyph(id: &str) -> &'static str {
    if tvcontrols::bt_address_of(id).is_some() || tvcontrols::is_bt_sound_output(id) {
        BLUETOOTH
    } else {
        match id {
            "external_arc" | "external_optical" | "lineout" | "tv_external_speaker" | "tv_speaker_external_arc" => RECEIVER,
            "headphone" | "tv_speaker_headphone" => HEADPHONES,
            _ => SPEAKER,
        }
    }
}

fn clock_label(format: &str) -> &'static str {
    match format {
        "12h" => "12-hour",
        "24h" => "24-hour",
        _ => "Auto",
    }
}

fn ramp(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn track(points: &[f32], t: f32) -> f32 {
    let at = t.clamp(0.0, 1.0) * (points.len() - 1) as f32;
    let i = (at.floor() as usize).min(points.len() - 2);
    points[i] + (points[i + 1] - points[i]) * (at - i as f32)
}

struct ItemPlacement {
    header: Option<(&'static str, f32)>,
    cy: f32,
}

fn layout_items(items: &[MenuItem]) -> (Vec<ItemPlacement>, f32) {
    let mut out = Vec::with_capacity(items.len());
    let mut y = 0.0f32;
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            y += if item.section.is_some() { SECTION_GAP } else { OPT_GAP };
        }
        let header = item.section.map(|title| {
            let hy = y;
            y += SECTION_H;
            (title, hy)
        });
        out.push(ItemPlacement { header, cy: y + OPT_H / 2.0 });
        y += OPT_H;
    }
    (out, y)
}

#[derive(Clone, Copy, Debug)]
struct End {
    tx: f32,
    ty: f32,
    sx: f32,
    sy: f32,
    r: f32,
}

#[derive(Clone, Copy, Debug)]
struct Geo {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fw: f32,
    fh: f32,
    tile: End,
    list: End,
}

fn geometry(grid: Grid, cell: Cell, fh: f32) -> Geo {
    let (x, y, w, h) = cell_box(grid, cell);
    let s = FOCUS_LIFT;
    Geo {
        x,
        y,
        w,
        h,
        fw: CONTROLS_W,
        fh,
        tile: End { tx: (1.0 - s) * w / 2.0, ty: (1.0 - s) * h / 2.0, sx: s, sy: s, r: h / 2.0 * s },
        list: End { tx: -x - PILL_PAD, ty: -y - PILL_PAD, sx: (CONTROLS_W + 2.0 * PILL_PAD) / w, sy: (fh + 2.0 * PILL_PAD) / h, r: OPT_H / 2.0 },
    }
}

fn opening(g: &Geo, t: f32) -> End {
    let k = track(&GROW, t);
    let (l0, t0, w0, h0) = (g.x + g.tile.tx, g.y + g.tile.ty, g.w * g.tile.sx, g.h * g.tile.sy);
    let (l1, t1, w1, h1) = (g.x + g.list.tx, g.y + g.list.ty, g.w * g.list.sx, g.h * g.list.sy);
    let h = h0 + (h1 - h0) * k;
    let shape = w0 / h0 + (w1 / h1 - w0 / h0) * ease_out(ramp(t, 0.0, SHAPE_BY));
    let w = (h * shape).min(w0.max(w1)).max(w0.min(w1));
    let px = if w1 == w0 { k } else { (w - w0) / (w1 - w0) };
    let left = l0 + (l1 - l0) * px;
    let top = t0 + (t1 - t0) * k;
    End { tx: left - g.x, ty: top - g.y, sx: w / g.w, sy: h / g.h, r: g.tile.r + (g.list.r - g.tile.r) * k }
}

#[derive(Clone, Copy)]
struct Scale {
    ox: f32,
    oy: f32,
    s: f32,
}

impl Scale {
    fn none() -> Scale {
        Scale { ox: 0.0, oy: 0.0, s: 1.0 }
    }

    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.ox + (x - self.ox) * self.s, self.oy + (y - self.oy) * self.s)
    }
}

enum Mark {
    Glyph(&'static str, i32),
    Picture(Tex),
}

struct Row<'a> {
    width: f32,
    mark: Mark,
    mark_box: f32,
    name: &'a str,
    sub: Option<String>,
    ink: [f32; 3],
}

struct Menu {
    cell: Cell,
    index: usize,
    lifts: Vec<Anim>,
}

#[derive(Clone, Copy)]
struct Morph {
    open: bool,
    start: u32,
    ms: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Cell(usize, usize, Cell),
    MenuItem(usize),
    Input(usize),
}

pub struct ControlCenter {
    kind: Kind,
    grid: Grid,
    corner: (f32, f32),
    restart_asked: bool,
    backlight_editing: bool,
    scroll_selecting: bool,
    pointer: Option<(f32, f32)>,
    clock_format: String,
    sound: SoundConfig,
    row: usize,
    x: usize,
    menu: Option<Menu>,
    morph: Option<Morph>,
    lifts: Vec<Anim>,
    grow: Anim,
    bottom_down: Option<u32>,
    inputs: Arc<Mutex<Option<Vec<Input>>>>,
    input_index: usize,
    input_lifts: Vec<Anim>,
    drawn_at_rest: bool,
    closing: bool,
}

impl Drop for ControlCenter {
    fn drop(&mut self) {
        send_waiting_backlight(None);
    }
}

impl ControlCenter {
    pub fn new(kind: Kind, clock_format: &str, sound: SoundConfig, now: u32) -> ControlCenter {
        let panel = ControlCenter::fresh(kind, clock_format, sound, now);
        match &panel.kind {
            Kind::Controls => tvcontrols::read_all(),
            Kind::Inputs(ids) => {
                let (ids, shown) = (ids.clone(), panel.inputs.clone());
                inputs::read(move |read| match read {
                    Ok(all) => {
                        if let Ok(mut shown) = shown.lock() {
                            *shown = Some(inputs::chosen(&all, &ids));
                        }
                        crate::wake();
                    }
                    Err(_) => toast_later("Could not read the inputs", true),
                });
            }
        }
        panel
    }

    fn fresh(kind: Kind, clock_format: &str, sound: SoundConfig, now: u32) -> ControlCenter {
        let cells = GRID.iter().map(|r| r.len()).sum::<usize>().max(QUICK_GRID.iter().map(|r| r.len()).sum());
        let mut lifts = vec![Anim::still(0.0); cells];
        lifts[0] = Anim::still(1.0);
        let shown = match &kind {
            Kind::Inputs(ids) => inputs::last_read().map(|all| inputs::chosen(&all, ids)),
            Kind::Controls => None,
        };
        let mut grow = Anim::still(0.0);
        let grow_ms = if kind == Kind::Controls { CONTROLS_GROW_MS } else { INPUTS_GROW_MS };
        grow.go(1.0, grow_ms, &EASE_GROW, now);
        ControlCenter {
            kind,
            grid: GRID,
            corner: (RIGHT_EDGE, PANEL_TOP),
            restart_asked: false,
            backlight_editing: false,
            scroll_selecting: false,
            pointer: None,
            clock_format: clock_format.to_string(),
            sound,
            row: 0,
            x: 0,
            menu: None,
            morph: None,
            lifts,
            grow,
            bottom_down: None,
            inputs: Arc::new(Mutex::new(shown)),
            input_index: 0,
            input_lifts: Vec::new(),
            drawn_at_rest: false,
            closing: false,
        }
    }

    pub fn quick(sound: SoundConfig, now: u32) -> ControlCenter {
        let mut panel = ControlCenter::new(Kind::Controls, "auto", sound, now);
        panel.grid = QUICK_GRID;
        panel.corner = (QUICK_RIGHT_EDGE, QUICK_TOP);
        panel
    }

    fn sound_items(&self, values: &Controls) -> Vec<MenuItem> {
        let active_output = tvcontrols::active_output_id(values);
        let output_ids: Vec<String> = match &self.sound.outputs {
            Some(chosen) if !chosen.is_empty() => chosen.clone(),
            _ => {
                let mut ids: Vec<String> = DEFAULT_SOUND_OUTPUTS.iter().map(|id| id.to_string()).collect();
                if !tvcontrols::is_bt_sound_output(&values.sound_output)
                    && !values.sound_output.is_empty()
                    && !ids.iter().any(|id| id == &values.sound_output)
                {
                    ids.push(values.sound_output.clone());
                }
                for d in &values.bt_devices {
                    let id = tvcontrols::bt_output_id(&d.address);
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                ids
            }
        };
        let has_modes = !self.sound.modes.is_empty();
        let mut items: Vec<MenuItem> = output_ids
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                let (label, sub) = if let Some(addr) = tvcontrols::bt_address_of(&id) {
                    let live = values.bt_devices.iter().find(|d| d.address == addr);
                    let name = live
                        .map(|d| d.name.clone())
                        .or_else(|| self.sound.bt_name(&id).map(String::from))
                        .unwrap_or_else(|| format!("Bluetooth ({addr})"));
                    let connecting = tvcontrols::is_pending_output(values, &id) || live.is_some_and(|d| d.state == "connecting");
                    let sub = connecting.then(|| "Connecting…".to_string());
                    (name, sub)
                } else {
                    (tvcontrols::sound_output_label(&id).to_string(), None)
                };
                MenuItem {
                    active: active_output == id,
                    glyph: output_glyph(&id),
                    value: id,
                    label,
                    sub,
                    kind: OptionKind::Output,
                    section: (has_modes && i == 0).then_some("AUDIO OUTPUT"),
                }
            })
            .collect();
        for (i, mode) in self.sound.modes.iter().enumerate() {
            items.push(MenuItem {
                value: mode.clone(),
                label: tvcontrols::sound_label(mode).to_string(),
                sub: None,
                glyph: EQUALIZER,
                kind: OptionKind::SoundMode,
                active: values.sound == *mode,
                section: (i == 0).then_some("SOUND MODE"),
            });
        }
        items
    }

    fn menu_items(&self, cell: Cell, values: &Controls) -> Vec<MenuItem> {
        match cell {
            Cell::Sound => self.sound_items(values),
            Cell::Picture => PICTURE_MODES
                .iter()
                .map(|m| MenuItem {
                    value: m.to_string(),
                    label: tvcontrols::picture_label(m).to_string(),
                    sub: None,
                    glyph: PICTURE,
                    kind: OptionKind::Other,
                    active: values.picture == *m,
                    section: None,
                })
                .collect(),
            Cell::Sleep => SLEEP_CHOICES
                .iter()
                .map(|m| MenuItem {
                    value: m.to_string(),
                    label: tvcontrols::sleep_label(m),
                    sub: None,
                    glyph: MOON,
                    kind: OptionKind::Other,
                    active: values.sleep == *m,
                    section: None,
                })
                .collect(),
            _ => ["auto", "12h", "24h"]
                .iter()
                .map(|f| MenuItem {
                    value: f.to_string(),
                    label: clock_label(f).to_string(),
                    sub: None,
                    glyph: TIMER,
                    kind: OptionKind::Other,
                    active: self.clock_format == *f,
                    section: None,
                })
                .collect(),
        }
    }

    pub fn key(&mut self, d: &Draw, key: Key, now: u32) -> Outcome {
        self.react(key, now, d.look.focus_ms)
    }

    fn react(&mut self, key: Key, now: u32, focus_ms: f32) -> Outcome {
        self.pointer = None;
        self.settle(now);
        let outcome = match self.kind {
            Kind::Controls => self.controls_key(key, now),
            Kind::Inputs(_) => self.inputs_key(key, now),
        };
        self.lift_focused(now, focus_ms);
        outcome
    }

    fn lift_focused(&mut self, now: u32, focus_ms: f32) {
        let focused = cell_index(self.grid, cell_at(self.grid, self.row, self.x).0);
        for (i, lift) in self.lifts.iter_mut().enumerate() {
            lift.go(if i == focused { 1.0 } else { 0.0 }, focus_ms, &EASE_OUT, now);
        }
        if let Some(cell) = self.menu.as_ref().map(|m| m.cell) {
            let count = self.menu_items(cell, &tvcontrols::values()).len();
            if let Some(menu) = self.menu.as_mut() {
                if count > 0 {
                    menu.index = menu.index.min(count - 1);
                }
                if menu.lifts.len() != count {
                    menu.lifts = (0..count).map(|i| Anim::still(if i == menu.index { 1.0 } else { 0.0 })).collect();
                }
                for (i, lift) in menu.lifts.iter_mut().enumerate() {
                    lift.go(if i == menu.index { 1.0 } else { 0.0 }, focus_ms, &EASE_OUT, now);
                }
            }
        }
        let count = self.inputs.lock().ok().and_then(|l| l.as_ref().map(Vec::len)).unwrap_or(0);
        if self.input_lifts.len() != count {
            self.input_lifts = (0..count).map(|i| Anim::still(if i == self.input_index { 1.0 } else { 0.0 })).collect();
        }
        for (i, lift) in self.input_lifts.iter_mut().enumerate() {
            lift.go(if i == self.input_index { 1.0 } else { 0.0 }, focus_ms, &EASE_OUT, now);
        }
    }

    fn settle(&mut self, now: u32) {
        let Some(morph) = self.morph else { return };
        if (now.wrapping_sub(morph.start) as i32) as f32 >= morph.ms {
            self.morph = None;
            if !morph.open {
                self.menu = None;
            }
        }
    }

    fn morph_t(&self, now: u32) -> Option<(bool, f32)> {
        self.morph.map(|m| (m.open, ((now.wrapping_sub(m.start) as i32) as f32 / m.ms).clamp(0.0, 1.0)))
    }

    fn double_down(&mut self, now: u32) -> Outcome {
        if self.bottom_down.is_some_and(|at| now.wrapping_sub(at) < DOUBLE_DOWN_MS) {
            self.bottom_down = None;
            return Outcome::CloseDown;
        }
        self.bottom_down = Some(now);
        Outcome::Stay
    }

    fn go_to(&mut self, row: usize, x: usize) {
        self.row = row;
        self.x = x;
        self.bottom_down = None;
        self.restart_asked = false;
        self.backlight_editing = false;
    }

    fn adjust_backlight(&mut self, by: i32) {
        let Some(current) = tvcontrols::values().backlight else { return };
        let level = (current + by).clamp(0, 100);
        tvcontrols::patch(|c| c.backlight = Some(level));
        backlight_soon(level);
    }

    fn set_backlight_at(&mut self, x: f32) {
        let left = DESIGN_W - self.corner.0 - CONTROLS_W;
        let (cx, _, cw, _) = cell_box(self.grid, Cell::Backlight);
        let inset = 22.0;
        let t = ((x - (left + cx + inset)) / (cw - 2.0 * inset)).clamp(0.0, 1.0);
        let level = ((t * 100.0 / BACKLIGHT_STEP as f32).round() as i32 * BACKLIGHT_STEP).clamp(0, 100);
        tvcontrols::patch(|c| c.backlight = Some(level));
        backlight_soon(level);
    }

    pub fn scroll_selecting(&self) -> bool {
        self.scroll_selecting && self.menu.is_some()
    }

    pub fn ok_on_release(&self) -> bool {
        !self.closing
            && self.kind == Kind::Controls
            && self.menu.is_none()
            && self.morph.is_none()
            && !self.backlight_editing
            && cell_at(self.grid, self.row, self.x).0 == Cell::ScreenOff
    }

    pub fn click_on_release(&mut self, d: &Draw, x: f32, y: f32, now: u32) -> bool {
        self.click_on_release_at(x, y, now, d.look.focus_ms)
    }

    fn click_on_release_at(&mut self, x: f32, y: f32, now: u32, focus_ms: f32) -> bool {
        if self.closing || self.kind != Kind::Controls {
            return false;
        }
        self.settle(now);
        if self.scroll_selecting || self.menu.is_some() || self.morph.is_some() {
            return false;
        }
        if let Some(Hit::Cell(row, col, Cell::ScreenOff)) = self.hit_at(x, y) {
            self.pointer = Some((x, y));
            if cell_at(self.grid, self.row, self.x).0 != Cell::ScreenOff {
                self.go_to(row, col);
            }
            self.lift_focused(now, focus_ms);
            return true;
        }
        false
    }

    fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        if self.closing || self.morph.is_some() {
            return None;
        }
        match self.kind {
            Kind::Inputs(_) => {
                let shown = self.inputs.lock().ok().and_then(|l| l.clone()).unwrap_or_default();
                let (left, top) = (DESIGN_W - self.corner.0 - INPUTS_W, self.corner.1);
                if x < left || x > left + INPUTS_W {
                    return None;
                }
                (0..shown.len()).find_map(|i| {
                    let cy = top + i as f32 * (OPT_H + OPT_GAP) + OPT_H / 2.0;
                    ((y - cy).abs() <= (OPT_H + OPT_GAP) / 2.0).then_some(Hit::Input(i))
                })
            }
            Kind::Controls => {
                let (left, top) = (DESIGN_W - self.corner.0 - CONTROLS_W, self.corner.1);
                if let Some(menu) = &self.menu {
                    if x < left || x > left + CONTROLS_W {
                        return None;
                    }
                    let max_list_h = (DESIGN_H - top - 44.0).max(OPT_H);
                    let values = tvcontrols::values();
                    let items = self.menu_items(menu.cell, &values);
                    let (placements, total_h) = layout_items(&items);
                    let scrolling = total_h > max_list_h;
                    if scrolling && (y < top || y > top + max_list_h) {
                        return None;
                    }
                    let scroll_y = if scrolling {
                        let focus_cy = placements.get(menu.index).map_or(0.0, |p| p.cy);
                        (focus_cy - max_list_h / 2.0).clamp(0.0, total_h - max_list_h)
                    } else {
                        0.0
                    };
                    return placements.iter().enumerate().find_map(|(i, p)| {
                        let cy = top + p.cy - scroll_y;
                        ((y - cy).abs() <= (OPT_H + OPT_GAP) / 2.0).then_some(Hit::MenuItem(i))
                    });
                }
                let grid_h = self.grid.len() as f32 * UNIT + self.grid.len().saturating_sub(1) as f32 * GAP;
                if x < left || x > left + CONTROLS_W || y < top || y > top + grid_h {
                    return None;
                }
                for (row, cells) in self.grid.iter().enumerate() {
                    for (i, &(cell, _)) in cells.iter().enumerate() {
                        let (cx, cy, cw, ch) = cell_box(self.grid, cell);
                        if x >= left + cx - GAP / 2.0
                            && x <= left + cx + cw + GAP / 2.0
                            && y >= top + cy - GAP / 2.0
                            && y <= top + cy + ch + GAP / 2.0
                        {
                            return Some(Hit::Cell(row, start_of(self.grid, row, i), cell));
                        }
                    }
                }
                None
            }
        }
    }

    pub fn point(&mut self, d: &Draw, x: f32, y: f32, now: u32) -> bool {
        self.point_at(x, y, now, d.look.focus_ms)
    }

    fn point_at(&mut self, x: f32, y: f32, now: u32, focus_ms: f32) -> bool {
        self.pointer = Some((x, y));
        self.settle(now);
        let changed = match self.hit_at(x, y) {
            Some(Hit::Cell(row, col, cell)) => {
                if cell_at(self.grid, self.row, self.x).0 != cell {
                    self.go_to(row, col);
                    true
                } else {
                    false
                }
            }
            Some(Hit::MenuItem(idx)) => {
                self.scroll_selecting = false;
                if let Some(menu) = self.menu.as_mut() {
                    if menu.index != idx {
                        menu.index = idx;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            Some(Hit::Input(idx)) => {
                if self.input_index != idx {
                    self.input_index = idx;
                    self.bottom_down = None;
                    true
                } else {
                    false
                }
            }
            None => false,
        };
        if changed {
            self.lift_focused(now, focus_ms);
        }
        changed
    }

    pub fn click(&mut self, d: &Draw, x: f32, y: f32, now: u32) -> Outcome {
        self.click_at(x, y, now, d.look.focus_ms)
    }

    fn click_at(&mut self, x: f32, y: f32, now: u32, focus_ms: f32) -> Outcome {
        self.settle(now);
        if self.scroll_selecting && self.menu.is_some() {
            self.morph = None;
            self.scroll_selecting = false;
            let out = self.close_menu(true, now);
            self.lift_focused(now, focus_ms);
            return out;
        }
        self.pointer = Some((x, y));
        let outcome = match self.hit_at(x, y) {
            Some(Hit::Cell(row, col, Cell::Backlight)) => {
                if cell_at(self.grid, self.row, self.x).0 != Cell::Backlight {
                    self.go_to(row, col);
                }
                self.backlight_editing = false;
                self.set_backlight_at(x);
                Outcome::Stay
            }
            Some(Hit::Cell(row, col, cell)) => {
                if cell_at(self.grid, self.row, self.x).0 != cell {
                    self.go_to(row, col);
                }
                self.press(cell, now)
            }
            Some(Hit::MenuItem(idx)) => {
                if let Some(menu) = self.menu.as_mut() {
                    menu.index = idx;
                }
                self.scroll_selecting = false;
                self.close_menu(true, now)
            }
            Some(Hit::Input(idx)) => {
                self.input_index = idx;
                self.inputs_key(Key::Ok, now)
            }
            None if self.morph.is_some() => Outcome::Stay,
            None if self.menu.is_some() => {
                self.scroll_selecting = false;
                self.close_menu(false, now)
            }
            None if self.backlight_editing => {
                self.backlight_editing = false;
                send_waiting_backlight(None);
                Outcome::Stay
            }
            None => Outcome::Close,
        };
        self.lift_focused(now, focus_ms);
        outcome
    }

    /// Handles a scroll wheel tick (`delta_y > 0` up, `< 0` down).
    /// Returns `(outcome, hide_pointer)` where `hide_pointer` asks the host to hide the Magic Remote cursor.
    pub fn wheel(&mut self, d: &Draw, delta_y: i32, now: u32) -> (Outcome, bool) {
        self.wheel_at(delta_y, now, d.look.focus_ms)
    }

    fn wheel_at(&mut self, delta_y: i32, now: u32, focus_ms: f32) -> (Outcome, bool) {
        if delta_y == 0 || self.closing {
            return (Outcome::Stay, false);
        }
        self.settle(now);
        match self.kind {
            Kind::Inputs(_) => {
                let shown = self.inputs.lock().ok().and_then(|l| l.clone()).unwrap_or_default();
                if delta_y > 0 {
                    self.input_index = self.input_index.saturating_sub(1);
                } else if self.input_index + 1 < shown.len() {
                    self.input_index += 1;
                }
                self.bottom_down = None;
                self.lift_focused(now, focus_ms);
                (Outcome::Stay, false)
            }
            Kind::Controls => {
                if let Some(cell) = self.menu.as_ref().map(|m| m.cell) {
                    if self.morph.is_some_and(|m| !m.open) {
                        return (Outcome::Stay, false);
                    }
                    let count = self.menu_items(cell, &tvcontrols::values()).len();
                    if let Some(menu) = self.menu.as_mut() {
                        if delta_y > 0 {
                            menu.index = menu.index.saturating_sub(1);
                        } else if count > 0 {
                            menu.index = (menu.index + 1).min(count - 1);
                        }
                    }
                    self.scroll_selecting = true;
                    self.lift_focused(now, focus_ms);
                    return (Outcome::Stay, true);
                }
                if self.morph.is_some() {
                    return (Outcome::Stay, false);
                }
                let hovered = self.pointer.and_then(|(px, py)| self.hit_at(px, py));
                match hovered {
                    Some(Hit::Cell(row, col, Cell::Backlight)) => {
                        if cell_at(self.grid, self.row, self.x).0 != Cell::Backlight {
                            self.go_to(row, col);
                        }
                        self.adjust_backlight(if delta_y > 0 { BACKLIGHT_STEP } else { -BACKLIGHT_STEP });
                        self.lift_focused(now, focus_ms);
                        (Outcome::Stay, false)
                    }
                    Some(Hit::Cell(row, col, cell @ (Cell::Sound | Cell::Picture | Cell::Clock | Cell::Sleep))) => {
                        if cell_at(self.grid, self.row, self.x).0 != cell {
                            self.go_to(row, col);
                        }
                        if cell == Cell::Sound {
                            tvcontrols::read_audio();
                        }
                        self.open_menu(cell, now);
                        let count = self.menu_items(cell, &tvcontrols::values()).len();
                        if let Some(menu) = self.menu.as_mut() {
                            if delta_y > 0 {
                                menu.index = menu.index.saturating_sub(1);
                            } else if count > 0 {
                                menu.index = (menu.index + 1).min(count - 1);
                            }
                        }
                        self.scroll_selecting = true;
                        self.lift_focused(now, focus_ms);
                        (Outcome::Stay, true)
                    }
                    _ if self.backlight_editing => {
                        self.adjust_backlight(if delta_y > 0 { BACKLIGHT_STEP } else { -BACKLIGHT_STEP });
                        self.lift_focused(now, focus_ms);
                        (Outcome::Stay, false)
                    }
                    _ => (Outcome::Stay, false),
                }
            }
        }
    }

    fn controls_key(&mut self, key: Key, now: u32) -> Outcome {
        if self.morph.is_some() {
            if self.scroll_selecting && self.morph.is_some_and(|m| m.open) {
                if let Some(cell) = self.menu.as_ref().map(|m| m.cell) {
                    let count = self.menu_items(cell, &tvcontrols::values()).len();
                    return match key {
                        Key::Back => {
                            self.morph = None;
                            self.scroll_selecting = false;
                            self.close_menu(false, now)
                        }
                        Key::Ok => {
                            self.morph = None;
                            self.scroll_selecting = false;
                            self.close_menu(true, now)
                        }
                        Key::Up => {
                            if let Some(menu) = self.menu.as_mut() {
                                menu.index = menu.index.saturating_sub(1);
                            }
                            Outcome::Stay
                        }
                        Key::Down => {
                            if let Some(menu) = self.menu.as_mut() {
                                if count > 0 {
                                    menu.index = (menu.index + 1).min(count - 1);
                                }
                            }
                            Outcome::Stay
                        }
                        _ => Outcome::Stay,
                    };
                }
            }
            return Outcome::Stay;
        }
        if let Some(cell) = self.menu.as_ref().map(|m| m.cell) {
            let count = self.menu_items(cell, &tvcontrols::values()).len();
            return match key {
                Key::Back => {
                    self.scroll_selecting = false;
                    self.close_menu(false, now)
                }
                Key::Ok => {
                    self.scroll_selecting = false;
                    self.close_menu(true, now)
                }
                Key::Up => {
                    if let Some(menu) = self.menu.as_mut() {
                        menu.index = menu.index.saturating_sub(1);
                    }
                    Outcome::Stay
                }
                Key::Down => {
                    if let Some(menu) = self.menu.as_mut() {
                        if count > 0 {
                            menu.index = (menu.index + 1).min(count - 1);
                        }
                    }
                    Outcome::Stay
                }
                _ => Outcome::Stay,
            };
        }
        let (cell, _) = cell_at(self.grid, self.row, self.x);
        if self.backlight_editing && cell == Cell::Backlight {
            return match key {
                Key::Left => {
                    self.adjust_backlight(-BACKLIGHT_STEP);
                    Outcome::Stay
                }
                Key::Right => {
                    self.adjust_backlight(BACKLIGHT_STEP);
                    Outcome::Stay
                }
                Key::Ok | Key::Back => {
                    self.backlight_editing = false;
                    send_waiting_backlight(None);
                    Outcome::Stay
                }
                _ => Outcome::Stay,
            };
        }
        match key {
            Key::Back => Outcome::Close,
            Key::Ok => self.press(cell, now),
            Key::Left | Key::Right => {
                let cells = self.grid[self.row];
                let i = cells.iter().position(|c| c.0 == cell).unwrap_or(0);
                let j = if key == Key::Left { i.saturating_sub(1) } else { (i + 1).min(cells.len() - 1) };
                if j != i {
                    self.go_to(self.row, start_of(self.grid, self.row, j));
                }
                Outcome::Stay
            }
            Key::Up if self.row == 0 => Outcome::Close,
            Key::Down if self.row == self.grid.len() - 1 && self.grid == GRID => self.double_down(now),
            Key::Down if self.row == self.grid.len() - 1 => Outcome::Stay,
            Key::Up => {
                let next_x = vertical_x(self.grid, self.row, self.x, self.row - 1);
                self.go_to(self.row - 1, next_x);
                Outcome::Stay
            }
            Key::Down => {
                let next_x = vertical_x(self.grid, self.row, self.x, self.row + 1);
                self.go_to(self.row + 1, next_x);
                Outcome::Stay
            }
            Key::Digit(_) => Outcome::Stay,
        }
    }

    fn press(&mut self, cell: Cell, now: u32) -> Outcome {
        match cell {
            Cell::Eye => {
                let on = !tvcontrols::values().eye_comfort;
                tvcontrols::patch(|c| c.eye_comfort = on);
                tvcontrols::set_eye_comfort(on, move |done| {
                    if done.is_err() {
                        tvcontrols::patch(|c| c.eye_comfort = !on);
                        toast_later("Couldn't change Eye Comfort", true);
                    }
                });
                Outcome::Stay
            }
            Cell::Sound | Cell::Picture | Cell::Clock | Cell::Sleep => {
                if cell == Cell::Sound {
                    tvcontrols::read_audio();
                }
                self.open_menu(cell, now);
                Outcome::Stay
            }
            Cell::Art => Outcome::Action("art"),
            Cell::Settings => Outcome::Action("settings"),
            Cell::ScreenOff => {
                tvcontrols::screen_off(|done| {
                    if done.is_err() {
                        toast_later("Couldn't turn the screen off (it needs the Homebrew Channel)", true);
                    }
                });
                Outcome::Close
            }
            Cell::Backlight => {
                self.backlight_editing = !self.backlight_editing;
                if !self.backlight_editing {
                    send_waiting_backlight(None);
                }
                Outcome::Stay
            }
            Cell::Restart if !self.restart_asked => {
                self.restart_asked = true;
                Outcome::Stay
            }
            Cell::Restart => {
                crate::root::reboot(|done| {
                    if done.is_err() {
                        toast_later("Couldn't restart the TV (it needs the Homebrew Channel)", true);
                    }
                });
                Outcome::Close
            }
        }
    }

    fn open_menu(&mut self, cell: Cell, now: u32) {
        let values = tvcontrols::values();
        let list = self.menu_items(cell, &values);
        let index = match cell {
            Cell::Sound => list.iter().position(|o| o.kind == OptionKind::Output && o.active).unwrap_or(0),
            _ => list.iter().position(|o| o.active).unwrap_or(0),
        };
        let lifts = (0..list.len()).map(|i| Anim::still(if i == index { 1.0 } else { 0.0 })).collect();
        self.menu = Some(Menu { cell, index, lifts });
        self.morph = Some(Morph { open: true, start: now, ms: Self::morph_ms(OPEN_MS, list.len()) });
    }

    fn morph_ms(ms: f32, count: usize) -> f32 {
        ms * if count > LONG_LIST { LONG_STRETCH } else { 1.0 }
    }

    fn close_menu(&mut self, pick: bool, now: u32) -> Outcome {
        let Some((cell, index)) = self.menu.as_ref().map(|m| (m.cell, m.index)) else { return Outcome::Stay };
        let values = tvcontrols::values();
        let list = self.menu_items(cell, &values);
        let outcome = match list.get(index) {
            Some(item) if pick => self.apply(cell, item, &values),
            _ => Outcome::Stay,
        };
        self.morph = Some(Morph { open: false, start: now, ms: Self::morph_ms(CLOSE_MS, list.len()) });
        outcome
    }

    fn apply(&mut self, cell: Cell, item: &MenuItem, values: &Controls) -> Outcome {
        if item.active {
            return Outcome::Stay;
        }
        let value = item.value.clone();
        match cell {
            Cell::Sound if item.kind == OptionKind::Output => {
                let gen = tvcontrols::next_audio_gen();
                if let Some(addr) = tvcontrols::bt_address_of(&value) {
                    let addr = addr.to_string();
                    let label = item.label.clone();
                    let already_connected = values.bt_devices.iter().any(|d| d.address == addr && d.state == "connected");
                    let before_output = values.sound_output.clone();
                    let before_devices = values.bt_devices.clone();
                    if already_connected {
                        let id_for_patch = value.clone();
                        let label_for_patch = label.clone();
                        tvcontrols::patch(|c| {
                            c.sound_output = "bt_soundbar".into();
                            c.pending_output = Some(tvcontrols::PendingOutput { id: id_for_patch, label: label_for_patch, gen });
                        });
                        tvcontrols::set_sound_output("bt_soundbar", move |done| match done {
                            Ok(()) => tvcontrols::poll_audio_until_settled(gen, OUTPUT_POLL_MS),
                            Err(_) => {
                                tvcontrols::patch(|c| {
                                    if c.pending_output.as_ref().is_some_and(|p| p.gen == gen) {
                                        c.pending_output = None;
                                        c.sound_output = before_output;
                                    }
                                });
                                toast_later(format!("Couldn't switch to {label}"), true);
                            }
                        });
                        return Outcome::Stay;
                    }
                    let id_for_patch = value.clone();
                    let label_for_patch = label.clone();
                    let addr_for_patch = addr.clone();
                    tvcontrols::patch(|c| {
                        c.sound_output = "bt_soundbar".into();
                        c.pending_output = Some(tvcontrols::PendingOutput { id: id_for_patch, label: label_for_patch.clone(), gen });
                        if let Some(d) = c.bt_devices.iter_mut().find(|d| d.address == addr_for_patch) {
                            d.state = "connecting".into();
                        } else {
                            c.bt_devices.push(tvcontrols::BtDevice { address: addr_for_patch, name: label_for_patch, state: "connecting".into() });
                        }
                    });
                    tvcontrols::connect_bt_audio(&addr, move |done| match done {
                        Ok(()) => tvcontrols::poll_audio_until_settled(gen, BT_POLL_MS),
                        Err(_) => {
                            tvcontrols::patch(|c| {
                                if c.pending_output.as_ref().is_some_and(|p| p.gen == gen) {
                                    c.pending_output = None;
                                    c.sound_output = before_output;
                                    c.bt_devices = before_devices;
                                }
                            });
                            tvcontrols::read_audio();
                            toast_later(format!("Couldn't connect to {label}"), true);
                        }
                    });
                    Outcome::Toast(format!("Connecting to {}", item.label), false)
                } else {
                    let before = values.sound_output.clone();
                    let id_for_patch = value.clone();
                    let label_for_patch = item.label.clone();
                    tvcontrols::patch(|c| {
                        c.sound_output = id_for_patch.clone();
                        c.pending_output = Some(tvcontrols::PendingOutput { id: id_for_patch, label: label_for_patch, gen });
                    });
                    tvcontrols::set_sound_output(&value, move |done| match done {
                        Ok(()) => tvcontrols::poll_audio_until_settled(gen, OUTPUT_POLL_MS),
                        Err(_) => {
                            tvcontrols::patch(|c| {
                                if c.pending_output.as_ref().is_some_and(|p| p.gen == gen) {
                                    c.pending_output = None;
                                    c.sound_output = before;
                                }
                            });
                            toast_later("Couldn't switch audio output", true);
                        }
                    });
                    Outcome::Stay
                }
            }
            Cell::Sound => {
                let before = values.sound.clone();
                tvcontrols::patch(|c| c.sound = value.clone());
                tvcontrols::set_sound_mode(&value, move |done| {
                    if done.is_err() {
                        tvcontrols::patch(|c| c.sound = before);
                        toast_later("This TV didn't accept that sound mode", true);
                    }
                });
                Outcome::Stay
            }
            Cell::Picture => {
                tvcontrols::patch(|c| c.picture = value.clone());
                tvcontrols::set_picture_mode(&value, |done| match done {
                    Ok(()) => tvcontrols::read_backlight(),
                    Err(_) => toast_later("Couldn't change the picture mode", true),
                });
                Outcome::Stay
            }
            Cell::Sleep => {
                let before = values.sleep.clone();
                tvcontrols::patch(|c| c.sleep = value.clone());
                tvcontrols::set_sleep_timer(&value, move |done| {
                    if done.is_err() {
                        tvcontrols::patch(|c| c.sleep = before);
                        toast_later("Couldn't set the sleep timer", true);
                    }
                });
                Outcome::Stay
            }
            _ => {
                self.clock_format = value.clone();
                Outcome::Setting("clockFormat", json!(value))
            }
        }
    }

    fn inputs_key(&mut self, key: Key, now: u32) -> Outcome {
        let shown = self.inputs.lock().ok().and_then(|l| l.clone()).unwrap_or_default();
        match key {
            Key::Up if self.input_index == 0 => Outcome::Close,
            Key::Up => {
                self.input_index -= 1;
                self.bottom_down = None;
                Outcome::Stay
            }
            Key::Down if self.input_index + 1 < shown.len() => {
                self.input_index += 1;
                self.bottom_down = None;
                Outcome::Stay
            }
            Key::Down => self.double_down(now),
            Key::Back => Outcome::Close,
            Key::Ok => shown.get(self.input_index).map_or(Outcome::Stay, |input| Outcome::Open(input.app_id.clone())),
            _ => Outcome::Stay,
        }
    }

    fn grown(&self, button: usize, now: u32, look: &Look) -> (Scale, f32) {
        let g = self.grow.at(now);
        let (s, alpha) = if self.closing {
            let t = 1.0 - g;
            (1.0 - (1.0 - look.cc_close_to) * t, 1.0 - ramp(t, look.cc_close_fade, 1.0))
        } else {
            (GROW_FROM + (1.0 - GROW_FROM) * g, g)
        };
        (Scale { ox: pill_left(button) + BUTTON / 2.0, oy: BUTTON_TOP + BUTTON / 2.0, s }, alpha)
    }

    pub fn close(&mut self, now: u32, look: &Look) {
        if self.closing {
            return;
        }
        self.closing = true;
        let from = self.grow.at(now);
        self.grow = Anim::still(from);
        self.grow.go(0.0, look.cc_close_ms * from, &EASE_IN, now);
    }

    pub fn closing(&self) -> bool {
        self.closing
    }

    pub fn closed(&self, now: u32) -> bool {
        self.closing && !self.grow.busy(now)
    }

    fn glass(d: &Draw, cx: f32, cy: f32, w: f32, h: f32, f: f32, alpha: f32) {
        d.glass(&Glass { x: cx - w / 2.0, y: cy - h / 2.0, w, h, radius: h / 2.0, blur: f, sheen: 1.0 + 1.6 * f, rim: 1.0 + 0.6 * f, alpha });
    }

    fn mark(d: &mut Draw, path: &'static str, size: i32, cx: f32, cy: f32, k: f32, ink: [f32; 3], alpha: f32) {
        let picture = d.glyph(path, size, 1.8);
        let s = size as f32 * k;
        d.inked_picture(picture, cx - s / 2.0, cy - s / 2.0, s, s, [ink[0], ink[1], ink[2], alpha]);
    }

    fn row_inside(d: &mut Draw, row: &Row, cx: f32, cy: f32, k: f32, alpha: f32) {
        let left = -row.width / 2.0 + 20.0;
        let (mx, glyph_alpha) = (cx + (left + row.mark_box / 2.0) * k, if row.ink == GLYPH_INK { GLYPH_ALPHA } else { 1.0 });
        match row.mark {
            Mark::Glyph(path, size) => Self::mark(d, path, size, mx, cy, k, row.ink, glyph_alpha * alpha),
            Mark::Picture(picture) => {
                let s = 50.0 * k;
                d.inked_picture(picture, mx - s / 2.0, cy - s / 2.0, s, s, [1.0, 1.0, 1.0, GLYPH_ALPHA * alpha]);
            }
        }
        let tx = cx + (left + row.mark_box + 14.0) * k;
        let max_text_w = (row.width - 20.0 - row.mark_box - 14.0 - 16.0).max(40.0);
        let name_baseline = if row.sub.is_some() { -5.2 } else { 8.0 };
        if let Some(text) = d.text_fit(row.name, &NAME, max_text_w) {
            text.draw_scaled(d, tx, cy + name_baseline * k, k, alpha);
        }
        if let Some(text) = row.sub.as_deref().and_then(|sub| d.text_fit(sub, &SUB, max_text_w)) {
            text.draw_scaled(d, tx, cy + 21.2 * k, k, 0.7 * alpha);
        }
    }

    fn tile_row<'a>(&'a self, cell: Cell, values: &'a Controls) -> Row<'a> {
        let (sub, on, glyph) = match cell {
            Cell::Sound => {
                let active_id = tvcontrols::active_output_id(values);
                let bt_active = tvcontrols::is_bt_active(values);
                (tvcontrols::active_output_label(values), bt_active, output_glyph(&active_id))
            }
            Cell::Picture => (tvcontrols::picture_label(&values.picture).to_string(), false, list_glyph(cell)),
            Cell::Sleep => (tvcontrols::sleep_label(&values.sleep), values.sleep != "off", list_glyph(cell)),
            _ => (clock_label(&self.clock_format).to_string(), self.clock_format != "auto", list_glyph(cell)),
        };
        Row {
            width: 2.0 * UNIT + GAP,
            mark: Mark::Glyph(glyph, 40),
            mark_box: 40.0,
            name: cell_label(cell),
            sub: Some(sub),
            ink: if on { ACCENT_ON } else { GLYPH_INK },
        }
    }

    fn draw_cell(&self, d: &mut Draw, cell: Cell, cx: f32, cy: f32, scale: f32, f: f32, alpha: f32, values: &Controls) {
        let (_, _, w, h) = cell_box(self.grid, cell);
        let k = scale * (1.0 + (FOCUS_LIFT - 1.0) * f);
        Self::glass(d, cx, cy, w * k, h * k, f, alpha);
        match cell {
            Cell::Sound | Cell::Picture | Cell::Clock | Cell::Sleep => Self::row_inside(d, &self.tile_row(cell, values), cx, cy, k, alpha),
            Cell::Backlight => {
                let editing = self.backlight_editing;
                if let Some(level) = values.backlight {
                    let fill = backlight_fill(d, w, h, level);
                    let fill_alpha = if editing { alpha } else { (FILL_UNFOCUSED + (1.0 - FILL_UNFOCUSED) * f) * alpha };
                    d.picture(fill, cx - w * k / 2.0, cy - h * k / 2.0, w * k, h * k, fill_alpha);
                }
                let left = -w / 2.0 + 22.0;
                let ink = if editing { ACCENT_ON } else { GLYPH_INK };
                let glyph_alpha = if editing { alpha } else { GLYPH_ALPHA * alpha };
                Self::mark(d, SUN, 34, cx + (left + 17.0) * k, cy, k, ink, glyph_alpha);
                if let Some(text) = d.text(cell_label(cell), &NAME) {
                    text.draw_scaled(d, cx + (left + 34.0 + 12.0) * k, cy + 8.0 * k, k, alpha);
                }
                if let Some(level) = values.backlight {
                    let num_style = if editing { Style { ink: ACCENT_ON, ..NUMBER } } else { NUMBER };
                    if let Some(text) = d.text(&level.to_string(), &num_style) {
                        text.draw_scaled(d, cx + (w / 2.0 - 26.0) * k - text.advance * k, cy + 8.0 * k, k, alpha);
                    }
                }
            }
            _ => {
                let on = cell == Cell::Eye && values.eye_comfort;
                Self::mark(d, circle_glyph(cell), 44, cx, cy, k, if on { ACCENT_ON } else { GLYPH_INK }, if on { alpha } else { GLYPH_ALPHA * alpha });
            }
        }
    }

    fn caption(&self, values: &Controls) -> Option<String> {
        if self.menu.is_some() {
            return None;
        }
        match cell_at(self.grid, self.row, self.x).0 {
            Cell::Restart if self.restart_asked => Some("Press OK again".to_string()),
            Cell::Eye => Some(format!("Eye Comfort: {}", if values.eye_comfort { "On" } else { "Off" })),
            cell @ (Cell::Settings | Cell::Art | Cell::ScreenOff | Cell::Restart) => Some(cell_label(cell).to_string()),
            _ => None,
        }
    }

    fn draw_controls(&mut self, d: &mut Draw, now: u32) {
        let values = tvcontrols::values();
        let (grown, grow_alpha) = self.grown(CONTROLS_BUTTON, now, &d.look);
        let (left, top) = (DESIGN_W - self.corner.0 - CONTROLS_W, self.corner.1);
        let max_list_h = (DESIGN_H - top - 44.0).max(OPT_H);
        let menu = self.menu.as_ref().map(|m| (m.cell, m.index, m.lifts.iter().map(|l| l.at(now)).collect::<Vec<f32>>()));
        let list_data = menu.as_ref().map(|(cell, _, _)| {
            let items = self.menu_items(*cell, &values);
            let (placements, total_h) = layout_items(&items);
            (items, placements, total_h)
        });
        let morph = self.morph_t(now);
        let geo = menu.as_ref().zip(list_data.as_ref()).map(|((cell, _, _), (_, _, total_h))| geometry(self.grid, *cell, total_h.min(max_list_h)));
        let (grid_scale, grid_alpha) = match (morph, menu.is_some()) {
            (Some((true, t)), _) => (1.0 - GRID_SHRINK * ease_out(ramp(t, 0.0, 0.4)), 1.0 - ramp(t, 0.08, 0.4)),
            (Some((false, t)), _) => (1.0 - GRID_SHRINK + GRID_SHRINK * ease_out(ramp(t, 0.2, 1.0)), ramp(t, 0.25, 0.85)),
            (None, true) => (1.0, 0.0),
            (None, false) => (1.0, 1.0),
        };
        let shrink = match geo {
            Some(g) => Scale { ox: left + g.x + g.w / 2.0, oy: top + g.y + g.h / 2.0, s: grid_scale },
            None => Scale::none(),
        };
        let place = |x: f32, y: f32| {
            let (x, y) = shrink.at(x, y);
            grown.at(x, y)
        };
        let outer = grid_scale * grown.s;
        if grid_alpha > 0.0 {
            let hidden = match (morph, &menu) {
                (Some((true, _)), Some((cell, _, _))) => Some(*cell),
                _ => None,
            };
            for cell in self.grid.iter().flat_map(|r| r.iter().map(|c| c.0)) {
                if Some(cell) == hidden {
                    continue;
                }
                let (x, y, w, h) = cell_box(self.grid, cell);
                let (cx, cy) = place(left + x + w / 2.0, top + y + h / 2.0);
                let f = self.lifts[cell_index(self.grid, cell)].at(now);
                self.draw_cell(d, cell, cx, cy, outer, f, grow_alpha * grid_alpha, &values);
            }
            if let Some(caption) = self.caption(&values) {
                if let Some(text) = d.text(&caption, &CAPTION) {
                    let (cx, cy) = place(left + CONTROLS_W / 2.0, top + self.grid.len() as f32 * (UNIT + GAP) + CAPTION_H / 2.0);
                    text.draw_scaled(d, cx - text.advance * outer / 2.0, cy + 8.0 * outer, outer, grow_alpha * grid_alpha);
                }
            }
        }
        let (Some((cell, index, lifts)), Some((list, placements, total_h)), Some(g)) = (menu, list_data, geo) else { return };
        let (lx, ly, fit, list_alpha) = match morph {
            Some((open, t)) => {
                let at = if open { opening(&g, t) } else { opening(&g, 1.0 - ease_out(ramp(t, 0.0, 0.7))) };
                let (pw, ph) = (g.w * at.sx, g.h * at.sy);
                if open {
                    let (px, py) = grown.at(left + g.x + at.tx + pw / 2.0, top + g.y + at.ty + ph / 2.0);
                    let (w, h) = (pw * grown.s, ph * grown.s);
                    let rim = 1.0 - ramp(t, 0.0, 0.1);
                    d.glass(&Glass { x: px - w / 2.0, y: py - h / 2.0, w, h, radius: at.r * grown.s, blur: 1.0, sheen: 2.6, rim: 1.6 * rim, alpha: grow_alpha * (1.0 - ramp(t, 0.2, 0.5)) });
                    Self::row_inside(d, &self.tile_row(cell, &values), px, py, FOCUS_LIFT * grown.s, grow_alpha * (1.0 - ramp(t, 0.06, 0.27)));
                }
                let fit = ((pw - 2.0 * PILL_PAD) / g.fw).min((ph - 2.0 * PILL_PAD) / g.fh).clamp(0.0, 1.0);
                let lx = g.x + at.tx + (pw - fit * g.fw) / 2.0;
                let ly = g.y + at.ty + (ph - fit * g.fh) / 2.0;
                (lx, ly, fit, if open { ease_out(ramp(t, 0.08, 0.8)) } else { 1.0 - ramp(t, 0.1, 0.7) })
            }
            None => (0.0, 0.0, 1.0, 1.0),
        };
        if list_alpha <= 0.0 {
            return;
        }
        let scrolling = total_h > max_list_h;
        let scroll_y = if scrolling {
            let focus_cy = placements.get(index).map_or(0.0, |p| p.cy);
            (focus_cy - max_list_h / 2.0).clamp(0.0, total_h - max_list_h)
        } else {
            0.0
        };
        if scrolling && morph.is_none() {
            d.clip(Some((left - 24.0, top - 16.0, CONTROLS_W + 48.0, max_list_h + 32.0)));
        }
        for (i, (item, place_at)) in list.iter().zip(placements.iter()).enumerate() {
            if let Some((title, hy)) = place_at.header {
                let y = hy - scroll_y;
                if !scrolling || (y + SECTION_H >= -8.0 && y <= max_list_h + 8.0) {
                    let (hx, hcy) = grown.at(left + lx + fit * 22.0, top + ly + fit * (y + SECTION_H - 9.0));
                    if let Some(text) = d.text(title, &SECTION) {
                        text.draw_scaled(d, hx, hcy, fit * grown.s, 0.62 * grow_alpha * list_alpha);
                    }
                }
            }
            let item_cy = place_at.cy - scroll_y;
            if scrolling && (item_cy + OPT_H < -16.0 || item_cy - OPT_H > max_list_h + 16.0) {
                continue;
            }
            let f = lifts.get(i).copied().unwrap_or(if i == index { 1.0 } else { 0.0 });
            let (cx, cy) = grown.at(left + lx + fit * CONTROLS_W / 2.0, top + ly + fit * item_cy);
            let k = fit * grown.s * (1.0 + (PRESS_LIFT - 1.0) * f);
            Self::glass(d, cx, cy, CONTROLS_W * k, OPT_H * k, f, grow_alpha * list_alpha);
            let row = Row {
                width: CONTROLS_W,
                mark: Mark::Glyph(item.glyph, 34),
                mark_box: 34.0,
                name: &item.label,
                sub: item.sub.clone(),
                ink: if item.active { ACCENT_ON } else { GLYPH_INK },
            };
            Self::row_inside(d, &row, cx, cy, k, grow_alpha * list_alpha);
        }
        if scrolling && morph.is_none() {
            d.clip(None);
        }
    }

    fn input_icon(d: &mut Draw, name: &str) -> Tex {
        let key = format!("input:{name}");
        if let Some(picture) = d.pictures.find(&key) {
            return picture;
        }
        let loaded = decoded(&format!("{}/icons/inputs/{name}", d.app_dir)).or_else(|| decoded(&format!("{}/icons/inputs/{STAND_IN_ICON}", d.app_dir)));
        let Some(image) = loaded else { return Tex::default() };
        let picture = d.gfx.upload_rgba(&image.rgba, image.w, image.h);
        d.keep(&key, picture);
        picture
    }

    fn draw_inputs(&mut self, d: &mut Draw, now: u32) {
        let Some(shown) = self.inputs.lock().ok().and_then(|l| l.clone()) else { return };
        let (grown, grow_alpha) = self.grown(INPUTS_BUTTON, now, &d.look);
        let (left, top) = (DESIGN_W - self.corner.0 - INPUTS_W, self.corner.1);
        if shown.is_empty() {
            if let Some(text) = d.text("No inputs selected: add some in Settings > Sources", &CAPTION) {
                let (cx, cy) = grown.at(left + INPUTS_W / 2.0, top + CAPTION_H / 2.0);
                text.draw_scaled(d, cx - text.advance * grown.s / 2.0, cy + 8.0 * grown.s, grown.s, grow_alpha);
            }
            return;
        }
        for (i, input) in shown.iter().enumerate() {
            let f = self.input_lifts.get(i).map_or(if i == self.input_index { 1.0 } else { 0.0 }, |l| l.at(now));
            let (cx, cy) = grown.at(left + INPUTS_W / 2.0, top + i as f32 * (OPT_H + OPT_GAP) + OPT_H / 2.0);
            let k = grown.s * (1.0 + (PRESS_LIFT - 1.0) * f);
            Self::glass(d, cx, cy, INPUTS_W * k, OPT_H * k, f, grow_alpha);
            let icon = Self::input_icon(d, &input.icon);
            let row = Row { width: INPUTS_W, mark: Mark::Picture(icon), mark_box: 40.0, name: &input.label, sub: None, ink: GLYPH_INK };
            Self::row_inside(d, &row, cx, cy, k, grow_alpha);
        }
    }

    pub fn opened(&self, now: u32) -> f32 {
        self.grow.at(now)
    }

    pub fn draw(&mut self, d: &mut Draw, now: u32) {
        self.settle(now);
        self.lift_focused(now, d.look.focus_ms);
        match self.kind {
            Kind::Controls => self.draw_controls(d, now),
            Kind::Inputs(_) => self.draw_inputs(d, now),
        }
        self.drawn_at_rest = !self.busy(now);
    }

    fn busy(&self, now: u32) -> bool {
        self.grow.busy(now)
            || self.morph.is_some_and(|m| ((now.wrapping_sub(m.start) as i32) as f32) < m.ms)
            || self.lifts.iter().any(|l| l.busy(now))
            || self.input_lifts.iter().any(|l| l.busy(now))
            || self.menu.as_ref().is_some_and(|m| m.lifts.iter().any(|l| l.busy(now)))
    }

    pub fn moving(&self, now: u32) -> bool {
        self.busy(now) || !self.drawn_at_rest
    }

    pub fn where_now(&self) -> Value {
        match &self.kind {
            Kind::Controls => {
                let focused = match &self.menu {
                    Some(menu) => {
                        let label = self.menu_items(menu.cell, &tvcontrols::values()).get(menu.index).map(|o| o.label.clone()).unwrap_or_default();
                        json!({"part": "option", "label": label, "index": menu.index, "in": cell_label(menu.cell)})
                    }
                    None => {
                        let cell = cell_at(self.grid, self.row, self.x).0;
                        if cell == Cell::Backlight {
                            json!({"part": "control", "label": cell_label(cell), "row": self.row, "editing": self.backlight_editing})
                        } else {
                            json!({"part": "control", "label": cell_label(cell), "row": self.row})
                        }
                    }
                };
                json!({"panel": "controls", "focused": [focused]})
            }
            Kind::Inputs(_) => {
                let shown = self.inputs.lock().ok().and_then(|l| l.clone()).unwrap_or_default();
                let focused: Vec<Value> = shown.get(self.input_index).map(|i| json!({"part": "input", "label": i.label, "id": i.app_id, "index": self.input_index})).into_iter().collect();
                json!({"panel": "inputs", "focused": focused})
            }
        }
    }
}

fn backlight_fill(d: &mut Draw, w: f32, h: f32, percent: i32) -> Tex {
    let key = format!("shape:backlight:{percent}");
    if let Some(picture) = d.pictures.find(&key) {
        return picture;
    }
    let (pw, ph) = ((w * FOCUS_LIFT).round() as usize, (h * FOCUS_LIFT).round() as usize);
    let rgba = backlight_fill_pixels(pw, ph, percent.clamp(0, 100) as f32 / 100.0, FOCUS_LIFT);
    let picture = d.gfx.upload_rgba(&rgba, pw as i32, ph as i32);
    d.keep(&key, picture);
    picture
}

fn backlight_fill_pixels(pw: usize, ph: usize, part: f32, px: f32) -> Vec<u8> {
    let (w, h) = (pw as f32, ph as f32);
    let r = h / 2.0;
    let filled = (w * part).round();
    let stop = |t: f32| {
        let i = FILL_STOPS.windows(2).position(|s| t <= s[1].0).unwrap_or(FILL_STOPS.len() - 2);
        let (a, b) = (FILL_STOPS[i], FILL_STOPS[i + 1]);
        a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
    };
    let mut rgba = vec![0u8; pw * ph * 4];
    for y in 0..ph {
        for x in 0..pw {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (fx - w / 2.0).abs() - (w / 2.0 - r);
            let dist = (dx.max(0.0).powi(2) + (fy - h / 2.0).powi(2)).sqrt() - r;
            let inside = (0.5 - dist).clamp(0.0, 1.0);
            if inside <= 0.0 {
                continue;
            }
            let (white, black) = if fx < filled {
                let t = ((fx / filled.max(1.0)) + fy / h) / 2.0;
                let edge = |d: f32| (1.0 - d / (1.5 * px)).clamp(0.0, 1.0);
                let light = FILL_RIM_LIGHT * edge(fy).max(edge(fx)) + FILL_RIM_DARK_SIDE * edge(h - fy).max(edge(filled - fx));
                let near = fx.min(fy).min(h - fy).min(filled - fx);
                let glow = FILL_GLOW.1 * (1.0 - near / (FILL_GLOW.0 * px)).clamp(0.0, 1.0);
                ((stop(t) + light + glow).min(1.0), 0.0)
            } else {
                let past = fx - filled - FILL_SHADOW.0 * px;
                let spread = FILL_SHADOW.1 * px;
                let shadow = if filled <= 0.0 { 0.0 } else { FILL_SHADOW.2 * (1.0 - ((past + spread / 2.0) / spread).clamp(0.0, 1.0)) };
                (0.0, shadow)
            };
            let a = (white + black * (1.0 - white)) * inside;
            let v = (white * inside * 255.0).round() as u8;
            rgba[(y * pw + x) * 4..][..4].copy_from_slice(&[v, v, v, (a * 255.0).round() as u8]);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tvcontrols::BtDevice;

    static TV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn closing_shrinks_toward_its_button_and_fades_before_it_goes() {
        let look = Look::defaults();
        let mut panel = ControlCenter::fresh(Kind::Controls, "auto", SoundConfig::default(), 0);
        panel.close(1000, &look);
        let half = 1000 + look.cc_close_ms as u32 / 2;
        assert_eq!(panel.grown(CONTROLS_BUTTON, 1000, &look).1, 1.0);
        let (mid, _) = panel.grown(CONTROLS_BUTTON, half, &look);
        assert!(mid.s < 1.0 && mid.s > look.cc_close_to);
        assert!(!panel.closed(half));
        assert!(panel.closed(1000 + look.cc_close_ms as u32));
    }

    #[test]
    fn the_backlight_fill_ends_at_its_value_and_stays_inside_the_bar() {
        let (w, h) = (300, 90);
        let pixels = backlight_fill_pixels(w, h, 0.5, 1.0);
        let white = |x: usize, y: usize| pixels[(y * w + x) * 4];
        let cover = |x: usize, y: usize| pixels[(y * w + x) * 4 + 3];
        assert!(white(140, 45) > 0);
        assert_eq!(white(160, 45), 0);
        assert!(cover(155, 45) > 0, "the fill throws a shadow past its end");
        assert_eq!(cover(250, 45), 0);
        assert_eq!(cover(0, 0), 0, "the bar's round end is left clear");
    }

    fn panel() -> ControlCenter {
        ControlCenter::fresh(Kind::Controls, "auto", SoundConfig::default(), 0)
    }

    fn press(panel: &mut ControlCenter, keys: &[Key], now: u32) -> Outcome {
        keys.iter().fold(Outcome::Stay, |_, key| panel.react(*key, now, 160.0))
    }

    #[test]
    fn every_sleep_time_offered_is_one_the_tv_takes_and_the_list_is_no_longer_than_picture_modes() {
        assert!(SLEEP_CHOICES.iter().all(|m| crate::root::SLEEP_MINUTES.contains(m)));
        let p = panel();
        let values = tvcontrols::values();
        assert!(p.menu_items(Cell::Sleep, &values).len() <= p.menu_items(Cell::Picture, &values).len());
    }

    #[test]
    fn sound_menu_prioritizes_outputs_and_only_shows_sound_modes_in_a_separate_section_when_configured() {
        let mut values = tvcontrols::values();
        values.sound_output = "external_arc".into();
        values.pending_output = None;
        values.bt_devices = vec![BtDevice { address: "30:7a:d2:34:90:61".into(), name: "Vincent's AirPods(61)".into(), state: "disconnected".into() }];

        let default_panel = panel();
        let items = default_panel.menu_items(Cell::Sound, &values);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["TV Speakers", "HDMI ARC", "Vincent's AirPods(61)"]);
        assert!(items.iter().all(|i| i.kind == OptionKind::Output && i.section.is_none()));
        assert!(items[1].active && !items[0].active && !items[2].active);

        let with_modes = ControlCenter::fresh(
            Kind::Controls,
            "auto",
            SoundConfig { outputs: None, bt_names: Vec::new(), modes: vec!["standard".into(), "movie".into()] },
            0,
        );
        let items = with_modes.menu_items(Cell::Sound, &values);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["TV Speakers", "HDMI ARC", "Vincent's AirPods(61)", "Standard", "Cinema"]);
        assert_eq!(items[0].section, Some("AUDIO OUTPUT"));
        assert_eq!(items[1].section, None);
        assert_eq!(items[3].section, Some("SOUND MODE"));
        assert_eq!(items[3].kind, OptionKind::SoundMode);
        let (placements, total_h) = layout_items(&items);
        assert!(placements[3].cy - placements[2].cy > OPT_H + OPT_GAP + SECTION_H);
        assert!(total_h > 5.0 * OPT_H);
    }

    #[test]
    fn picking_a_bluetooth_output_starts_connecting_and_wired_outputs_switch_immediately() {
        let _guard = TV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        tvcontrols::patch(|c| {
            c.sound_output = "tv_speaker".into();
            c.pending_output = None;
            c.sound = "standard".into();
            c.bt_devices = vec![BtDevice { address: "30:7a:d2:34:90:61".into(), name: "Vincent's AirPods(61)".into(), state: "disconnected".into() }];
        });
        let mut p = ControlCenter::fresh(
            Kind::Controls,
            "auto",
            SoundConfig { outputs: None, bt_names: Vec::new(), modes: vec!["standard".into(), "movie".into()] },
            0,
        );
        // Open Sound menu: starts on active output (TV Speakers, index 0)
        press(&mut p, &[Key::Ok], 0);
        assert_eq!(p.menu.as_ref().map(|m| m.index), Some(0));
        // Move to HDMI ARC (index 1) and pick it
        assert_eq!(press(&mut p, &[Key::Down, Key::Ok], 1000), Outcome::Stay);
        assert_eq!(tvcontrols::values().sound_output, "external_arc");
        // Re-open Sound menu after morph closes: starts on active output (HDMI ARC, index 1)
        press(&mut p, &[Key::Ok], 2000);
        assert_eq!(p.menu.as_ref().map(|m| m.index), Some(1));
        // Move down to AirPods (index 2) and pick it
        assert_eq!(press(&mut p, &[Key::Down, Key::Ok], 3000), Outcome::Toast("Connecting to Vincent's AirPods(61)".into(), false));
        assert_eq!(tvcontrols::values().sound_output, "bt_soundbar");
        assert_eq!(tvcontrols::values().bt_devices[0].state, "connecting");
        // Re-open, move down past outputs into Sound Modes (Cinema, index 4) and pick it
        press(&mut p, &[Key::Ok], 4000);
        assert_eq!(press(&mut p, &[Key::Down, Key::Down, Key::Ok], 5000), Outcome::Stay);
        assert_eq!(tvcontrols::values().sound, "movie");
    }

    #[test]
    fn down_keeps_the_column_so_restart_leads_to_eye_comfort_and_screen_off_to_the_backlight() {
        let mut p = panel();
        press(&mut p, &[Key::Down, Key::Down, Key::Right, Key::Right, Key::Right, Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Restart);
        press(&mut p, &[Key::Down], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Eye);
        press(&mut p, &[Key::Up, Key::Left], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::ScreenOff);
        press(&mut p, &[Key::Down], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Backlight);
    }

    #[test]
    fn restart_restarts_only_on_a_second_ok() {
        let mut p = panel();
        p.grid = QUICK_GRID;
        press(&mut p, &[Key::Down, Key::Down, Key::Right, Key::Right, Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Restart);
        assert_eq!(press(&mut p, &[Key::Ok], 0), Outcome::Stay);
        assert_eq!(p.caption(&tvcontrols::values()).as_deref(), Some("Press OK again"));
        press(&mut p, &[Key::Left, Key::Right], 0);
        assert_eq!(p.caption(&tvcontrols::values()).as_deref(), Some("Restart"));
        press(&mut p, &[Key::Up], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Eye);
    }

    #[test]
    fn control_center_and_quick_settings_have_the_same_small_buttons_in_the_same_order_under_the_big_ones() {
        let small = |grid: Grid| grid.iter().find(|r| r.len() == COLUMNS).map(|r| r.iter().map(|c| c.0).collect::<Vec<_>>());
        let order = Some(vec![Cell::Art, Cell::Settings, Cell::ScreenOff, Cell::Restart]);
        assert_eq!(small(GRID), order);
        assert_eq!(small(QUICK_GRID), order);
        assert_eq!(QUICK_GRID.last().map(|r| r.len()), Some(COLUMNS));
        assert!(!QUICK_GRID.iter().flat_map(|r| r.iter()).any(|c| matches!(c.0, Cell::Clock | Cell::Sleep)));
    }

    #[test]
    fn quick_settings_sits_closer_to_the_corner_than_control_center() {
        let (quick, home) = (ControlCenter::quick(SoundConfig::default(), 0), panel());
        assert!(quick.corner.0 < home.corner.0 && quick.corner.1 < home.corner.1);
    }

    #[test]
    fn up_past_the_top_closes_and_down_twice_at_the_bottom_goes_to_the_glass_bar() {
        assert_eq!(press(&mut panel(), &[Key::Up], 0), Outcome::Close);
        let mut p = panel();
        assert_eq!(press(&mut p, &[Key::Down, Key::Down, Key::Down, Key::Down], 5000), Outcome::Stay);
        assert_eq!(press(&mut p, &[Key::Down], 7000), Outcome::Stay);
        assert_eq!(press(&mut p, &[Key::Down], 7400), Outcome::CloseDown);
    }

    #[test]
    fn a_clock_format_picked_from_its_list_comes_back_as_the_setting_once_the_list_has_opened() {
        let mut p = panel();
        press(&mut p, &[Key::Down, Key::Ok], 0);
        assert_eq!(press(&mut p, &[Key::Down], 10), Outcome::Stay);
        assert_eq!(p.menu.as_ref().map(|m| m.index), Some(0));
        assert_eq!(press(&mut p, &[Key::Down, Key::Ok], 1000), Outcome::Setting("clockFormat", json!("12h")));
        assert_eq!(p.clock_format, "12h");
        press(&mut p, &[Key::Back], 2000);
        assert!(p.menu.is_none());
    }

    #[test]
    fn inputs_open_the_one_chosen_and_up_past_the_first_closes() {
        let mut p = ControlCenter::fresh(Kind::Inputs(Vec::new()), "auto", SoundConfig::default(), 0);
        *p.inputs.lock().unwrap() = Some(vec![
            Input { app_id: "com.webos.app.livetv".into(), label: "Live TV".into(), icon: "tv.png".into() },
            Input { app_id: "com.webos.app.hdmi1".into(), label: "Chromecast".into(), icon: "HDMI_1.png".into() },
        ]);
        assert_eq!(press(&mut p, &[Key::Down, Key::Ok], 0), Outcome::Open("com.webos.app.hdmi1".into()));
        assert_eq!(press(&mut p, &[Key::Down], 5000), Outcome::Stay);
        assert_eq!(press(&mut p, &[Key::Down], 5100), Outcome::CloseDown);
        assert_eq!(press(&mut p, &[Key::Up, Key::Up], 9000), Outcome::Close);
    }

    #[test]
    fn backlight_needs_ok_to_edit_so_right_moves_to_eye_comfort_and_left_right_only_change_when_editing() {
        let _guard = TV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        tvcontrols::patch(|c| c.backlight = Some(50));
        let mut p = panel();
        // Navigate to Backlight (row 3, col 0)
        press(&mut p, &[Key::Down, Key::Down, Key::Down], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Backlight);
        assert!(!p.backlight_editing);
        assert_eq!(p.caption(&tvcontrols::values()), None);
        // Right moves to Eye Comfort instead of changing brightness
        press(&mut p, &[Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Eye);
        assert_eq!(tvcontrols::values().backlight, Some(50));
        // Left moves back to Backlight without changing brightness
        press(&mut p, &[Key::Left], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Backlight);
        assert_eq!(tvcontrols::values().backlight, Some(50));
        // OK enters editing mode
        assert_eq!(press(&mut p, &[Key::Ok], 0), Outcome::Stay);
        assert!(p.backlight_editing);
        assert_eq!(p.caption(&tvcontrols::values()), None);
        // Left/Right now adjust brightness and stay on Backlight
        press(&mut p, &[Key::Right, Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Backlight);
        assert_eq!(tvcontrols::values().backlight, Some(60));
        press(&mut p, &[Key::Left], 0);
        assert_eq!(tvcontrols::values().backlight, Some(55));
        // OK confirms and leaves editing mode without closing panel
        assert_eq!(press(&mut p, &[Key::Ok], 0), Outcome::Stay);
        assert!(!p.backlight_editing);
        // Right now moves to Eye Comfort again
        press(&mut p, &[Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Eye);
        // Back also leaves editing mode without closing panel
        press(&mut p, &[Key::Left, Key::Ok], 0);
        assert!(p.backlight_editing);
        assert_eq!(press(&mut p, &[Key::Back], 0), Outcome::Stay);
        assert!(!p.backlight_editing);
        // Before backlight is read, relative adjustment does not invent a 100% value
        tvcontrols::patch(|c| c.backlight = None);
        press(&mut p, &[Key::Ok, Key::Left], 0);
        assert_eq!(tvcontrols::values().backlight, None);
    }

    #[test]
    fn quick_settings_down_from_picture_selects_eye_comfort_instead_of_backlight() {
        let mut p = panel();
        p.grid = QUICK_GRID;
        // Row 0: Sound (cols 0-1), Picture (cols 2-3); Row 1: Backlight (cols 0-2), Eye (col 3)
        press(&mut p, &[Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Picture);
        press(&mut p, &[Key::Down], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Eye);
        // Up back to Picture, then Down again stays on Eye
        press(&mut p, &[Key::Up], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Picture);
        press(&mut p, &[Key::Down], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Eye);
        // Down from Sound lands on Backlight
        press(&mut p, &[Key::Up, Key::Left], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Sound);
        press(&mut p, &[Key::Down], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Backlight);
    }

    #[test]
    fn pointer_hover_click_and_wheel_work_on_control_center_and_menus() {
        let _guard = TV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        tvcontrols::patch(|c| {
            c.backlight = Some(50);
            c.sound_output = "tv_speaker".into();
            c.pending_output = None;
            c.picture = "normal".into();
            c.bt_devices = vec![BtDevice { address: "30:7a:d2:34:90:61".into(), name: "AirPods".into(), state: "disconnected".into() }];
        });
        let mut p = panel();
        let (left, top) = (DESIGN_W - p.corner.0 - CONTROLS_W, p.corner.1);
        let center = |grid: Grid, cell: Cell| {
            let (cx, cy, cw, ch) = cell_box(grid, cell);
            (left + cx + cw / 2.0, top + cy + ch / 2.0)
        };

        // Hover over Backlight and use scroll wheel to change brightness quickly
        let (bx, by) = center(p.grid, Cell::Backlight);
        assert!(p.point_at(bx, by, 100, 160.0));
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Backlight);
        let (out, hide) = p.wheel_at(1, 150, 160.0);
        assert_eq!(out, Outcome::Stay);
        assert!(!hide);
        assert_eq!(tvcontrols::values().backlight, Some(55));
        let (_, hide) = p.wheel_at(-1, 200, 160.0);
        assert!(!hide);
        assert_eq!(tvcontrols::values().backlight, Some(50));

        // Clicking near the right end of Backlight sets brightness directly
        let (bl_x, bl_y, bl_w, bl_h) = cell_box(p.grid, Cell::Backlight);
        assert_eq!(p.click_at(left + bl_x + bl_w - 22.0, top + bl_y + bl_h / 2.0, 250, 160.0), Outcome::Stay);
        assert_eq!(tvcontrols::values().backlight, Some(100));

        // Hover over Sound and scroll down: auto-expands menu, moves to HDMI ARC (index 1), hides pointer
        let (sx, sy) = center(p.grid, Cell::Sound);
        assert!(p.point_at(sx, sy, 300, 160.0));
        let (out, hide) = p.wheel_at(-1, 350, 160.0);
        assert_eq!(out, Outcome::Stay);
        assert!(hide);
        assert!(p.scroll_selecting());
        assert_eq!(p.menu.as_ref().map(|m| (m.cell, m.index)), Some((Cell::Sound, 1)));

        // Scroll again while morph-open is still running: advances to AirPods (index 2)
        let (_, hide) = p.wheel_at(-1, 400, 160.0);
        assert!(hide);
        assert_eq!(p.menu.as_ref().map(|m| m.index), Some(2));

        // Clicking anywhere (even at Sound's original position) confirms the scrolled item (AirPods)
        assert_eq!(p.click_at(sx, sy, 450, 160.0), Outcome::Toast("Connecting to AirPods".into(), false));
        assert!(!p.scroll_selecting());

        // After menu closes, hover Picture and scroll down -> expands Picture and scrolls
        let (px, py) = center(p.grid, Cell::Picture);
        assert!(p.point_at(px, py, 2000, 160.0));
        let (_, hide) = p.wheel_at(-1, 2050, 160.0);
        assert!(hide);
        assert_eq!(p.menu.as_ref().map(|m| m.cell), Some(Cell::Picture));
        let picked_idx = p.menu.as_ref().unwrap().index;
        assert!(picked_idx > 0);
        assert_eq!(p.click_at(10.0, 10.0, 2100, 160.0), Outcome::Stay);
        assert_eq!(tvcontrols::values().picture, PICTURE_MODES[picked_idx]);

        // Clicking outside the panel closes it
        assert_eq!(p.click_at(100.0, 100.0, 3500, 160.0), Outcome::Close);
    }

    #[test]
    fn screen_off_waits_for_ok_or_pointer_release() {
        let mut p = ControlCenter::quick(SoundConfig::default(), 0);
        assert!(!p.ok_on_release());

        // Navigate to Screen Off (row 2, col 2)
        press(&mut p, &[Key::Down, Key::Down, Key::Right, Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::ScreenOff);
        assert!(p.ok_on_release());

        // Moving away to Restart no longer defers OK
        press(&mut p, &[Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Restart);
        assert!(!p.ok_on_release());

        // Pointer down on Screen Off focuses it and defers activation until release
        let (left, top) = (DESIGN_W - p.corner.0 - CONTROLS_W, p.corner.1);
        let (sx, sy, sw, sh) = cell_box(p.grid, Cell::ScreenOff);
        assert!(p.click_on_release_at(left + sx + sw / 2.0, top + sy + sh / 2.0, 100, 160.0));
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::ScreenOff);
        assert!(p.ok_on_release());

        // Pointer down on Restart does not defer
        let (rx, ry, rw, rh) = cell_box(p.grid, Cell::Restart);
        assert!(!p.click_on_release_at(left + rx + rw / 2.0, top + ry + rh / 2.0, 200, 160.0));

        // Closing cancels release deferral
        p.close(300, &Look::defaults());
        assert!(!p.ok_on_release());
    }
}
