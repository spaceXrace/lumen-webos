use crate::control_center::ControlCenter;
use crate::draw::Draw;
use crate::ffi::*;
use crate::gfx::{Tex, DESIGN_W};
use crate::settings::Settings;
use crate::transition::{SwitchOutcome, SwitchVeil};
use crate::{bus, note, post, store, ticks, App, LAUNCH, SETTINGS_FILE};
use serde_json::{json, Value};

pub const OVERLAY_APP_ID: &str = "com.samrenfrew.lumen.native.overlay";
const OVERLAY_PROGRAM: &str = "lumen-overlay";
pub const IDLE_CLOSE_MS: u32 = 30_000;
pub const CLOSE_AFTER_MS: u32 = 400;
const BANNER_HOLD_MS: f32 = 2800.0;
const BANNER_CLOSE_MS: u32 = 50;
const QUICK_GLASS_RGB: [u8; 3] = [40, 44, 58];
const SHADE_W: f32 = 900.0;
const SHADE_H: f32 = 760.0;
const SHADE_STEPS: [(f32, f32); 3] = [(0.0, 0.6), (0.45, 0.32), (0.72, 0.0)];
const SHADE_RGB: [f32; 3] = [8.0 / 255.0, 10.0 / 255.0, 18.0 / 255.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Guide,
    Quick,
    Dock,
    Banner,
    Switch,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Guide => "overlay guide",
            Side::Quick => "overlay quick",
            Side::Dock => "overlay dock",
            Side::Banner => "overlay banner",
            Side::Switch => "overlay switch",
        }
    }

}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Guide,
    Quick,
    Saver,
    Dock,
    Banner,
    Switch,
}

pub fn mode_of(args: &[String]) -> Option<Mode> {
    let program = args.first().and_then(|a| a.rsplit('/').next()).unwrap_or("");
    let first = args.get(1).map_or("", String::as_str);
    let launch = serde_json::from_str::<Value>(first).unwrap_or(Value::Null);
    let launched_as = launch["appId"].as_str();
    if launched_as == Some(crate::APP_ID) {
        return None;
    }
    let asked = match launch["parameters"]["mode"].as_str() {
        Some("guide") => Some(Mode::Guide),
        Some("quick") => Some(Mode::Quick),
        Some("saver") => Some(Mode::Saver),
        Some("dock") => Some(Mode::Dock),
        Some("banner") => Some(Mode::Banner),
        Some("switch") => Some(Mode::Switch),
        _ => None,
    };
    asked.or(match (program, launched_as) {
        (OVERLAY_PROGRAM, _) | (_, Some(OVERLAY_APP_ID)) => Some(Mode::Saver),
        _ if first == "--saver" => Some(Mode::Saver),
        _ => None,
    })
}

pub fn bus_name(args: &[String]) -> String {
    if let Some(id) = args.get(1).and_then(|a| crate::launched_as(a)) {
        return id;
    }
    match mode_of(args) {
        Some(_) => OVERLAY_APP_ID,
        None => crate::APP_ID,
    }
    .to_string()
}

pub fn side_of(args: &[String]) -> Option<Side> {
    match mode_of(args)? {
        Mode::Guide => Some(Side::Guide),
        Mode::Quick => Some(Side::Quick),
        Mode::Dock => Some(Side::Dock),
        Mode::Banner => Some(Side::Banner),
        Mode::Switch => Some(Side::Switch),
        Mode::Saver => None,
    }
}

pub fn switches_to(now: Side, parameters: &Value) -> Option<Side> {
    let asked = match parameters["mode"].as_str()? {
        "guide" => Side::Guide,
        "quick" => Side::Quick,
        "dock" => Side::Dock,
        "banner" => Side::Banner,
        "switch" => Side::Switch,
        _ => return None,
    };
    (asked != now).then_some(asked)
}

pub fn is_home_press(parameters: &Value) -> bool {
    parameters["mode"].as_str() == Some("dock")
}

pub fn asked_to_stay_hidden(launch: &Value) -> bool {
    launch["hidden"].as_bool() == Some(true) || launch["parameters"]["hidden"].as_bool() == Some(true)
}

fn shade_alpha(x: f32, y: f32) -> f32 {
    let reach = (((SHADE_W - x) / SHADE_W).powi(2) + (y / SHADE_H).powi(2)).sqrt() / std::f32::consts::SQRT_2;
    let at = SHADE_STEPS.windows(2).find(|w| reach <= w[1].0);
    match at {
        Some(w) => w[0].1 + (w[1].1 - w[0].1) * (reach - w[0].0) / (w[1].0 - w[0].0),
        None => 0.0,
    }
}

fn shade(d: &mut Draw) -> Tex {
    let key = "quick:shade";
    if let Some(picture) = d.pictures.find(key) {
        return picture;
    }
    let (w, h) = ((SHADE_W / 4.0) as usize, (SHADE_H / 4.0) as usize);
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let a = shade_alpha((x as f32 + 0.5) * 4.0, (y as f32 + 0.5) * 4.0);
            let px = [SHADE_RGB[0] * a, SHADE_RGB[1] * a, SHADE_RGB[2] * a, a].map(|c| (c * 255.0) as u8);
            rgba[(y * w + x) * 4..][..4].copy_from_slice(&px);
        }
    }
    let picture = d.gfx.upload_rgba(&rgba, w as i32, h as i32);
    d.keep(key, picture);
    picture
}

fn input_name(app_id: &str) -> String {
    if app_id == "com.webos.app.livetv" {
        return "Live TV".to_string();
    }
    if let Some(n) = app_id.strip_prefix("com.webos.app.hdmi").filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
        return format!("HDMI {n}");
    }
    if let Some(rest) = app_id.strip_prefix("com.webos.app.externalinput.") {
        if let Some(n) = rest.strip_prefix("av").filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
            return format!("AV {n}");
        }
        if rest == "component" {
            return "Component".to_string();
        }
    }
    String::new()
}

fn banner_input(parameters: &Value) -> (String, Option<String>) {
    let app_id = parameters["appId"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let label = parameters["label"].as_str().map(str::trim).unwrap_or("");
    if !label.is_empty() {
        return (label.to_string(), app_id);
    }
    let fallback = app_id.as_deref().map(input_name).unwrap_or_default();
    (fallback, app_id)
}

fn resolve_banner_label(app_id: String) {
    crate::inputs::read(move |res| {
        let Ok(list) = res else { return };
        let Some(label) = list.iter().find(|input| input.app_id == app_id).map(|input| input.label.clone()).filter(|label| !label.is_empty()) else {
            return;
        };
        crate::post(move |app| {
            if app.side == Some(Side::Banner) {
                app.home.update_toast_text(&label, &app.draw.look, crate::ticks());
                app.redraw = true;
            }
        });
    });
}

fn resolve_switch_label(app_id: String) {
    let wanted = app_id.clone();
    crate::inputs::read(move |res| {
        let Ok(list) = res else { return };
        let Some(label) = list.iter().find(|input| input.app_id == wanted).map(|input| input.label.clone()).filter(|label| !label.is_empty()) else {
            return;
        };
        crate::post(move |app| {
            if let Some(veil) = app.switch_veil.as_mut().filter(|veil| veil.target() == wanted) {
                let shown = veil.pill_shown();
                veil.set_label(label.clone());
                if shown {
                    if app.home.toast_showing() {
                        app.home.update_toast_text(&label, &app.draw.look, crate::ticks());
                    } else {
                        app.home.reduce_motion = app.settings.reduce_motion;
                        app.home.toast_with_hold(&label, BANNER_HOLD_MS, &app.draw.look, crate::ticks());
                    }
                }
                app.redraw = true;
            } else if app.side == Some(Side::Banner) {
                if app.home.toast_showing() {
                    app.home.update_toast_text(&label, &app.draw.look, crate::ticks());
                } else {
                    app.home.reduce_motion = app.settings.reduce_motion;
                    app.home.toast_with_hold(&label, BANNER_HOLD_MS, &app.draw.look, crate::ticks());
                }
                app.redraw = true;
            }
        });
    });
}

impl App {
    pub(crate) fn sync_interactive_marker(&self) {
        if !(self.alone || self.side.is_some()) {
            return;
        }
        let interactive = self.alone || matches!(self.side, Some(Side::Dock) | Some(Side::Quick) | Some(Side::Guide));
        if interactive {
            let _ = std::fs::write("/tmp/lumen-overlay-interactive", "1");
        } else {
            let _ = std::fs::remove_file("/tmp/lumen-overlay-interactive");
        }
    }

    pub(crate) fn start_side(&mut self, side: Side, launch: &Value) {
        self.sync_interactive_marker();
        if let Some(text) = store::read(SETTINGS_FILE) {
            if let Some(kept) = Settings::parse(&text) {
                self.settings = kept;
                self.saved = serde_json::from_str(&text).unwrap_or(Value::Null);
            }
        }
        self.tick_clock();
        if asked_to_stay_hidden(launch) {
            note!("{}: asked to start hidden, which a native side app does not need; closing", side.name());
            self.running = false;
            return;
        }
        self.open_side(side, &launch["parameters"]);
    }

    fn ensure_glass_backdrop(&mut self) {
        if self.draw.glass_backdrop.tex == 0 {
            let glass = QUICK_GLASS_RGB.iter().chain(&[255]).copied().cycle().take(4 * 4 * 4).collect::<Vec<u8>>();
            self.draw.glass_backdrop = self.draw.gfx.upload_rgba(&glass, 4, 4);
        }
    }

    pub(crate) fn sync_window_type(&self, topui: bool) {
        #[cfg(feature = "webos")]
        unsafe {
            lumen_set_window_type(if topui { 2 } else { 1 });
        }
        #[cfg(not(feature = "webos"))]
        let _ = topui;
    }

    fn open_side(&mut self, side: Side, parameters: &Value) {
        self.side = Some(side);
        self.sync_interactive_marker();
        self.over_live_tv = side == Side::Guide;
        self.draw.see_through = matches!(side, Side::Quick | Side::Banner | Side::Switch);
        if side != Side::Switch {
            self.switch_veil = None;
        }
        match side {
            Side::Guide => {
                self.live.load_kept();
                self.open_guide(parameters["view"].as_str() == Some("full"));
            }
            Side::Quick => {
                self.ensure_glass_backdrop();
                let sound = crate::control_center::SoundConfig::from_settings(&self.settings);
                self.panel = Some(ControlCenter::quick(sound, &self.draw.look, ticks()));
            }
            Side::Dock => self.open_dock(parameters["app"].as_str()),
            Side::Banner => {
                let (label, app_id) = banner_input(parameters);
                if label.is_empty() {
                    note!("overlay banner: empty label, closing");
                    self.running = false;
                    return;
                }
                self.ensure_glass_backdrop();
                self.home.reduce_motion = self.settings.reduce_motion;
                self.home.toast_with_hold(&label, BANNER_HOLD_MS, &self.draw.look, ticks());
                note!("overlay banner: {}", label);
                if let Some(app_id) = app_id {
                    resolve_banner_label(app_id);
                }
            }
            Side::Switch => {
                let target = parameters["target"].as_str().map(str::to_string).unwrap_or_default();
                if target.is_empty() {
                    note!("overlay switch: no target, closing");
                    self.running = false;
                    return;
                }
                let label_param = parameters["label"].as_str().map(str::trim).unwrap_or("");
                let label = if label_param.is_empty() { input_name(&target) } else { label_param.to_string() };
                let from_home = parameters["fromHome"].as_bool() == Some(true);
                self.ensure_glass_backdrop();
                self.home.reduce_motion = self.settings.reduce_motion;
                self.home.clear_toast();
                self.switch_veil = Some(SwitchVeil::new(target.clone(), label, from_home, self.settings.reduce_motion, ticks()));
                if label_param.is_empty() {
                    resolve_switch_label(target);
                }
            }
        }
        self.redraw = true;
    }

    fn switch_side(&mut self, to: Side, parameters: &Value) {
        let was_topui = matches!(self.side, Some(Side::Banner) | Some(Side::Switch));
        let to_topui = matches!(to, Side::Banner | Side::Switch);
        note!("relaunch {}: switching from {} to {}", parameters, self.side.map_or("", Side::name), to.name());
        if self.guide.take().is_some() {
            self.live.guide_opened(false, &self.settings, crate::clock::unix_now());
        }
        self.panel = None;
        self.panel_release_ok = false;
        self.quit_at = None;
        if to == Side::Switch {
            self.sync_window_type(true);
        } else if was_topui != to_topui {
            self.sync_window_type(to_topui);
        }
        self.open_side(to, parameters);
        self.sync_interactive_marker();
    }

    pub(crate) fn become_saver(&mut self, parameters: &Value) {
        let was_topui = matches!(self.side, Some(Side::Banner) | Some(Side::Switch));
        note!("relaunch {}: switching from {} to the screensaver", parameters, self.side.map_or("", Side::name));
        if self.guide.take().is_some() {
            self.live.guide_opened(false, &self.settings, crate::clock::unix_now());
        }
        self.panel = None;
        self.panel_release_ok = false;
        self.quit_at = None;
        self.side = None;
        self.switch_veil = None;
        self.over_live_tv = false;
        self.alone = true;
        if was_topui {
            self.sync_window_type(false);
        }
        self.home = crate::home::Home::new();
        self.start_alone();
        self.sync_interactive_marker();
    }

    pub(crate) fn close_side(&mut self) {
        self.panel_release_ok = false;
        self.restore_cursor();
        if self.quit_at.is_some() {
            return;
        }
        note!("{}: closing", self.side.map_or("", Side::name));
        if self.side == Some(Side::Dock) {
            self.home.drop_dock(ticks());
        }
        if self.side == Some(Side::Switch) {
            self.switch_veil = None;
        }
        self.guide = None;
        if let Some(panel) = self.panel.as_mut() {
            panel.close(ticks(), &self.draw.look);
        }
        self.quit_at = Some(ticks().wrapping_add(CLOSE_AFTER_MS));
        self.redraw = true;
        self.sync_interactive_marker();
    }

    pub(crate) fn side_relaunched(&mut self, parameters: &Value) {
        if asked_to_stay_hidden(parameters) {
            return note!("relaunch {}: hidden start while up, left as it is", parameters);
        }
        if parameters["mode"].as_str() == Some("switch") {
            let target = parameters["target"].as_str().map(str::to_string).unwrap_or_default();
            if target.is_empty() {
                return note!("relaunch {}: switch without target, ignored", parameters);
            }
            let label_param = parameters["label"].as_str().map(str::trim).unwrap_or("").to_string();
            let label = if label_param.is_empty() { input_name(&target) } else { label_param.clone() };
            let now = ticks();
            if self.side == Some(Side::Switch) {
                self.quit_at = None;
                self.home.clear_toast();
                if let Some(veil) = self.switch_veil.as_mut() {
                    veil.retarget(target.clone(), label, now);
                } else {
                    self.switch_veil = Some(SwitchVeil::new(target.clone(), label, false, self.settings.reduce_motion, now));
                }
                if label_param.is_empty() {
                    resolve_switch_label(target);
                }
                self.redraw = true;
                return;
            }
            return self.switch_side(Side::Switch, parameters);
        }
        if parameters["mode"].as_str() == Some("banner") {
            let (label, app_id) = banner_input(parameters);
            if self.side == Some(Side::Switch) {
                let now = ticks();
                if let Some(veil) = self.switch_veil.as_mut() {
                    veil.on_banner_signal(&label, now);
                    if parameters["label"].as_str().map(str::trim).unwrap_or("").is_empty() {
                        if let Some(app_id) = app_id {
                            resolve_switch_label(app_id);
                        }
                    }
                }
                self.redraw = true;
                return;
            }
            if label.is_empty() {
                return;
            }
            if self.side == Some(Side::Banner) {
                self.quit_at = None;
                if self.home.toast_text() != Some(label.as_str()) {
                    note!("overlay banner: updating to {}", label);
                    self.home.toast_with_hold(&label, BANNER_HOLD_MS, &self.draw.look, ticks());
                    self.redraw = true;
                }
                if let Some(app_id) = app_id {
                    resolve_banner_label(app_id);
                }
                return;
            }
            if self.quit_at.is_some() {
                return self.switch_side(Side::Banner, parameters);
            }
            return note!("relaunch {}: active {} open, ignoring banner", parameters, self.side.map_or("", Side::name));
        }
        if parameters["mode"].as_str() == Some("saver") {
            return self.become_saver(parameters);
        }
        if let Some(to) = self.side.and_then(|now| switches_to(now, parameters)) {
            return self.switch_side(to, parameters);
        }
        if self.side == Some(Side::Dock) && is_home_press(parameters) {
            note!("relaunch {}: Home pressed again over the Dock, so home opens", parameters);
            return self.leave_dock(crate::home::DockExit::Bar);
        }
        note!("relaunch {}: closing, as LIST or the gear pressed again does", parameters);
        self.close_side();
    }

    pub(crate) fn side_wait_ms(&mut self) -> Option<u32> {
        self.side?;
        let now = ticks();
        if let Some(at) = self.quit_at {
            let left = at.wrapping_sub(now) as i32;
            if left <= 0 {
                self.running = false;
                return None;
            }
            return Some(left as u32);
        }
        if self.side == Some(Side::Switch) {
            return None;
        }
        if self.side == Some(Side::Banner) {
            if !self.home.toast_showing() {
                self.quit_at = Some(now.wrapping_add(BANNER_CLOSE_MS));
                return Some(BANNER_CLOSE_MS);
            }
            return None;
        }
        let idle = now.wrapping_sub(self.touched_at);
        let idle_close_ms = match self.side? {
            Side::Dock if self.settings.dock_hide_seconds == 0 => return None,
            Side::Dock => self.settings.dock_hide_seconds * 1000,
            _ => IDLE_CLOSE_MS,
        };
        if idle >= idle_close_ms {
            note!("closing after {} s without a key", idle_close_ms / 1000);
            self.close_side();
            return Some(CLOSE_AFTER_MS);
        }
        Some(idle_close_ms - idle)
    }

    pub(crate) fn start_switch_in_place(&mut self, target: String, label: String) {
        let now = ticks();
        let label_param = label.trim().to_string();
        let shown_label = if label_param.is_empty() { input_name(&target) } else { label_param.clone() };
        note!("switch in place: {} ({})", target, shown_label);
        self.restore_cursor();
        self.sync_window_type(true);
        self.quit_at = None;
        self.panel = None;
        self.panel_release_ok = false;
        self.guide = None;
        self.over_live_tv = false;
        self.home.clear_toast();
        self.ensure_glass_backdrop();
        self.home.reduce_motion = self.settings.reduce_motion;
        self.draw.see_through = true;
        self.side = Some(Side::Switch);
        self.sync_interactive_marker();
        self.switch_veil = Some(SwitchVeil::new(target.clone(), shown_label, false, self.settings.reduce_motion, now));
        if label_param.is_empty() {
            resolve_switch_label(target);
        }
        self.redraw = true;
    }

    pub(crate) fn tick_switch(&mut self, now: u32) {
        let Some(outcome) = self.switch_veil.as_mut().map(|veil| veil.update(now)) else { return };
        match outcome {
            SwitchOutcome::Continue => {}
            SwitchOutcome::AlreadyThere => {
                let Some((label, show_pill)) = self.switch_veil.as_ref().map(|veil| (veil.label().to_string(), veil.show_pill())) else { return };
                if !show_pill {
                    note!("switch: already in front, closing");
                    self.switch_veil = None;
                    self.running = false;
                    return;
                }
                note!("switch: already in front, showing {}", label);
                self.finish_switch_to_banner(now, label, false);
            }
            SwitchOutcome::Launch => {
                let Some((target, gen)) = self.switch_veil.as_ref().map(|veil| (veil.target().to_string(), veil.generation())) else { return };
                note!("switch: launching {}", target);
                bus::call(LAUNCH, json!({"id": target}), 6000, move |reply| {
                    if let Err(why) = reply {
                        note!("switch {}: {}", target, why);
                        post(move |app| {
                            if let Some(veil) = app.switch_veil.as_mut().filter(|veil| veil.generation() == gen) {
                                veil.launch_failed(ticks());
                                app.redraw = true;
                            }
                        });
                    }
                });
            }
            SwitchOutcome::ShowPill => {
                let label = self.switch_veil.as_ref().map(|veil| veil.label().to_string()).unwrap_or_default();
                self.ensure_glass_backdrop();
                self.home.reduce_motion = self.settings.reduce_motion;
                if !label.is_empty() {
                    self.home.toast_with_hold(&label, BANNER_HOLD_MS, &self.draw.look, now);
                }
                self.redraw = true;
            }
            SwitchOutcome::Done => {
                let Some((label, pill_shown, show_pill)) = self.switch_veil.as_ref().map(|veil| (veil.label().to_string(), veil.pill_shown(), veil.show_pill())) else { return };
                if !show_pill {
                    self.switch_veil = None;
                    if !self.home.toast_showing() {
                        self.quit_at = Some(now.wrapping_add(BANNER_CLOSE_MS));
                    }
                    self.redraw = true;
                    return;
                }
                self.finish_switch_to_banner(now, label, pill_shown);
            }
        }
    }

    fn finish_switch_to_banner(&mut self, now: u32, label: String, pill_shown: bool) {
        self.switch_veil = None;
        self.side = Some(Side::Banner);
        self.sync_interactive_marker();
        self.draw.see_through = true;
        self.quit_at = None;
        if !pill_shown && !label.is_empty() {
            self.ensure_glass_backdrop();
            self.home.reduce_motion = self.settings.reduce_motion;
            self.home.toast_with_hold(&label, BANNER_HOLD_MS, &self.draw.look, now);
        }
        self.redraw = true;
    }

    pub(crate) fn draw_banner(&mut self, now: u32) {
        self.draw.pictures.next_frame();
        self.draw.gfx.into_screen();
        unsafe {
            glClearColor(0.0, 0.0, 0.0, 0.0);
            glClear(GL_COLOR_BUFFER_BIT);
        }
        self.home.toast_over(&mut self.draw, now);
        if !self.home.toast_showing() && self.quit_at.is_none() {
            self.quit_at = Some(now.wrapping_add(BANNER_CLOSE_MS));
        }
    }

    pub(crate) fn draw_switch(&mut self, now: u32) {
        self.draw.pictures.next_frame();
        self.draw.gfx.into_screen();
        unsafe {
            glClearColor(0.0, 0.0, 0.0, 0.0);
            glClear(GL_COLOR_BUFFER_BIT);
            glEnable(GL_BLEND);
            glBlendFuncSeparate(GL_ONE, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
        }
        if let Some(veil) = self.switch_veil.as_mut() {
            veil.draw(&mut self.draw, now);
        }
        self.home.toast_over(&mut self.draw, now);
    }

    pub(crate) fn draw_quick(&mut self, now: u32) {
        self.draw.pictures.next_frame();
        self.draw.gfx.into_screen();
        unsafe {
            glClearColor(0.0, 0.0, 0.0, 0.0);
            glClear(GL_COLOR_BUFFER_BIT);
            glEnable(GL_BLEND);
            glBlendFuncSeparate(GL_ONE, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
        }
        let Some(panel) = self.panel.as_mut() else { return };
        let grown = panel.shade_alpha(now);
        let shade = shade(&mut self.draw);
        self.draw.picture(shade, DESIGN_W - SHADE_W, 0.0, SHADE_W, SHADE_H, grown);
        panel.draw(&mut self.draw, now);
        self.home.toast_over(&mut self.draw, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(program: &str, launch: &str) -> Vec<String> {
        vec![program.to_string(), launch.to_string()]
    }

    #[test]
    fn a_relaunch_in_the_other_mode_switches_and_the_same_mode_or_none_closes() {
        let params = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        assert_eq!(switches_to(Side::Guide, &params(r#"{"mode":"quick"}"#)), Some(Side::Quick));
        assert_eq!(switches_to(Side::Quick, &params(r#"{"mode":"guide","view":"full"}"#)), Some(Side::Guide));
        assert_eq!(switches_to(Side::Guide, &params(r#"{"mode":"guide"}"#)), None);
        assert_eq!(switches_to(Side::Quick, &params("{}")), None);
        assert_eq!(switches_to(Side::Guide, &params(r#"{"mode":"saver"}"#)), None);
        assert_eq!(switches_to(Side::Guide, &params(r#"{"mode":"dock","app":"com.webos.app.livetv"}"#)), Some(Side::Dock));
        assert_eq!(switches_to(Side::Dock, &params(r#"{"mode":"quick"}"#)), Some(Side::Quick));
        assert_eq!(switches_to(Side::Dock, &params(r#"{"mode":"dock"}"#)), None);
    }

    #[test]
    fn only_a_launch_in_dock_mode_is_a_home_press() {
        assert!(is_home_press(&serde_json::json!({"mode": "dock", "app": "youtube.leanback.v4"})));
        assert!(!is_home_press(&serde_json::json!({"mode": "guide"})));
        assert!(!is_home_press(&serde_json::json!({})));
    }

    #[test]
    fn the_overlay_is_known_by_its_program_or_the_app_id_it_was_launched_as_and_the_old_side_apps_are_not() {
        assert_eq!(mode_of(&args("/apps/x/lumen-overlay", "{}")), Some(Mode::Saver));
        assert_eq!(side_of(&args("lumen", r#"{"appId":"com.samrenfrew.lumen.native.overlay","parameters":{"mode":"guide","view":"full"}}"#)), Some(Side::Guide));
        assert_eq!(mode_of(&args("/apps/x/lumen-guide", "{}")), None);
        assert_eq!(mode_of(&args("lumen", r#"{"appId":"com.samrenfrew.lumen.native.quick"}"#)), None);
        assert_eq!(side_of(&args("lumen", r#"{"appId":"com.samrenfrew.lumen.native"}"#)), None);
    }

    #[test]
    fn the_mode_in_the_launch_parameters_wins_over_the_program_and_app_id() {
        let overlay = |mode: &str| args("lumen-overlay", &format!(r#"{{"appId":"com.samrenfrew.lumen.native.overlay","parameters":{{"mode":"{mode}"}}}}"#));
        assert_eq!(mode_of(&overlay("guide")), Some(Mode::Guide));
        assert_eq!(mode_of(&overlay("quick")), Some(Mode::Quick));
        assert_eq!(mode_of(&overlay("saver")), Some(Mode::Saver));
        assert_eq!(mode_of(&overlay("dock")), Some(Mode::Dock));
        assert_eq!(mode_of(&overlay("switch")), Some(Mode::Switch));
        assert_eq!(side_of(&args("lumen-overlay", r#"{"parameters":{"mode":"switch","target":"com.webos.app.hdmi1"}}"#)), Some(Side::Switch));
        assert_eq!(switches_to(Side::Banner, &serde_json::json!({"mode":"switch","target":"com.webos.app.hdmi1"})), Some(Side::Switch));
        assert_eq!(mode_of(&args("lumen-overlay", r#"{"parameters":{"mode":"quick"}}"#)), Some(Mode::Quick));
        assert_eq!(mode_of(&args("lumen-overlay", r#"{"parameters":{"mode":"nonsense"}}"#)), Some(Mode::Saver));
    }

    #[test]
    fn it_joins_the_bus_as_the_app_the_tv_launched_whatever_its_mode() {
        assert_eq!(bus_name(&args("lumen-overlay", r#"{"appId":"com.webos.app.screensaver","parameters":{}}"#)), "com.webos.app.screensaver");
        assert_eq!(bus_name(&args("lumen-overlay", r#"{"parameters":{"mode":"quick"}}"#)), OVERLAY_APP_ID);
        assert_eq!(bus_name(&args("lumen", "--saver")), OVERLAY_APP_ID);
        assert_eq!(bus_name(&args("lumen", "--shot")), crate::APP_ID);
    }

    #[test]
    fn the_overlay_app_with_no_mode_is_the_screensaver() {
        assert_eq!(mode_of(&args("lumen-overlay", "{}")), Some(Mode::Saver));
        assert_eq!(mode_of(&args("lumen", r#"{"appId":"com.samrenfrew.lumen.native.overlay","parameters":{}}"#)), Some(Mode::Saver));
    }

    #[test]
    fn home_stays_home_whatever_mode_it_is_asked_for() {
        assert_eq!(mode_of(&args("lumen", r#"{"appId":"com.samrenfrew.lumen.native","parameters":{"mode":"quick"}}"#)), None);
        assert_eq!(mode_of(&args("lumen", "--shot")), None);
    }

    #[test]
    fn a_hidden_start_is_seen_in_the_launch_or_its_parameters() {
        assert!(asked_to_stay_hidden(&serde_json::json!({"parameters": {"hidden": true}})));
        assert!(asked_to_stay_hidden(&serde_json::json!({"hidden": true})));
        assert!(!asked_to_stay_hidden(&serde_json::json!({"parameters": {"view": "full"}})));
    }

    #[test]
    fn the_dark_corner_is_darkest_at_the_top_right_and_gone_towards_the_far_corner() {
        assert!((shade_alpha(SHADE_W, 0.0) - 0.6).abs() < 0.01);
        assert!(shade_alpha(SHADE_W - 200.0, 100.0) > 0.3);
        assert_eq!(shade_alpha(0.0, SHADE_H), 0.0);
    }
}
