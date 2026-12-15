use crate::anim::{eased, Anim, Spring, EASE_OUT, EASE_VEIL};
use crate::draw::Draw;
use crate::ffi::*;
use crate::gfx::{Tex, DESIGN_H, DESIGN_W};
use crate::{bus, note, post, LAUNCH};
use serde_json::json;

const HOME_LAUNCH_MS: f32 = 250.0;
const HOME_LAUNCH_REDUCE_MS: f32 = 110.0;
const HOME_LAUNCH_FALLBACK_MS: u32 = 550;
const HOME_LAUNCH_CANCEL_MS: u32 = 1100;
const HOME_ARRIVE_MS: f32 = 220.0;
const SWITCH_COVER_MS: f32 = 150.0;
const SWITCH_COVER_HOME_MS: f32 = 110.0;
const SWITCH_COVER_REDUCE_MS: f32 = 80.0;
const SWITCH_TIMEOUT_MS: u32 = 1250;
const SWITCH_TIMEOUT_NON_SOURCE_MS: u32 = 1600;
const SWITCH_SETTLE_MS: u32 = 120;
const SWITCH_SETTLE_NON_SOURCE_MS: u32 = 140;
const SWITCH_BANNER_WAIT_MS: u32 = 350;
const SWITCH_FG_POLL_MS: u32 = 80;
const SWITCH_UNVEIL_MS: f32 = 340.0;
const SWITCH_UNVEIL_REDUCE_MS: f32 = 140.0;
const SWITCH_PILL_OPEN: f32 = 0.25;
const GET_FOREGROUND: &str = "luna://com.webos.applicationManager/getForegroundAppInfo";

pub fn is_source_app(id: &str) -> bool {
    id.starts_with("com.webos.app.hdmi") || id.starts_with("com.webos.app.externalinput.") || id == "com.webos.app.livetv"
}

fn is_hdmi_like(id: &str) -> bool {
    id.starts_with("com.webos.app.hdmi") || id.starts_with("com.webos.app.externalinput.")
}

pub fn uses_switch_veil(id: &str) -> bool {
    !(id.is_empty()
        || id.starts_with("lumen:")
        || id.starts_with("com.samrenfrew.lumen")
        || id == "com.palm.app.settings"
        || id == "com.webos.app.volume")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Origin {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
}

impl Origin {
    pub fn center() -> Origin {
        let (w, h) = (240.0, 144.0);
        Origin { x: (DESIGN_W - w) / 2.0, y: (DESIGN_H - h) / 2.0, w, h, radius: 34.0 }
    }
}

fn ms_since(now: u32, start: u32) -> i32 {
    now.wrapping_sub(start) as i32
}

pub struct HomeLaunch {
    pub target: String,
    pub label: String,
    pub origin: Origin,
    pub use_overlay: bool,
    pub reduce_motion: bool,
    pub started_at: u32,
    progress: Spring,
    reduce_progress: Anim,
    layer: Option<Tex>,
    pub launched: bool,
    pub overlay_requested: bool,
    pub overlay_failed: bool,
    pub done_at: Option<u32>,
}

impl HomeLaunch {
    pub fn new(target: String, label: String, origin: Origin, reduce_motion: bool, now: u32) -> HomeLaunch {
        let use_overlay = uses_switch_veil(&target);
        let mut progress = Spring::still(0.0);
        progress.to(1.0, HOME_LAUNCH_MS, 0.0, now);
        let mut reduce_progress = Anim::still(0.0);
        reduce_progress.go(1.0, HOME_LAUNCH_REDUCE_MS, &EASE_OUT, now);
        let mut overlay_requested = false;
        if use_overlay {
            overlay_requested = true;
            let payload = json!({
                "id": crate::side_apps::OVERLAY_APP_ID,
                "params": {
                    "mode": "switch",
                    "target": target.clone(),
                    "label": label.clone(),
                    "fromHome": true
                }
            });
            let target_cb = target.clone();
            bus::call(LAUNCH, payload, 4000, move |reply| {
                if let Err(why) = reply {
                    note!("home launch {}: overlay request failed: {}", target_cb, why);
                    let target_post = target_cb.clone();
                    post(move |app| {
                        if let Some(launch) = app.home_launch.as_mut().filter(|l| l.target == target_post) {
                            launch.overlay_failed = true;
                            app.redraw = true;
                        }
                    });
                }
            });
        }
        HomeLaunch {
            target,
            label,
            origin,
            use_overlay,
            reduce_motion,
            started_at: now,
            progress,
            reduce_progress,
            layer: None,
            launched: false,
            overlay_requested,
            overlay_failed: false,
            done_at: None,
        }
    }

    pub fn set_layer(&mut self, layer: Tex) {
        self.layer = Some(layer);
    }

    pub fn progress(&self, now: u32) -> f32 {
        let p = if self.reduce_motion { self.reduce_progress.at(now) } else { self.progress.at(now) };
        p.clamp(0.0, 1.0)
    }

    pub fn cancelled(&self) -> bool {
        self.done_at.is_some()
    }

    pub fn cleanup(&mut self, d: &Draw) {
        if let Some(tex) = self.layer.take() {
            d.gfx.drop_tex(tex);
        }
    }

    pub fn tick(&mut self, now: u32) {
        let elapsed = ms_since(now, self.started_at);
        if !self.launched {
            let want = if self.use_overlay {
                self.overlay_requested && (self.overlay_failed || elapsed >= HOME_LAUNCH_FALLBACK_MS as i32)
            } else {
                self.progress(now) >= 0.45 || elapsed >= 100
            };
            if want {
                self.launched = true;
                self.fire_launch();
            }
        }
        if self.done_at.is_none() && elapsed >= HOME_LAUNCH_CANCEL_MS as i32 {
            note!("home launch {}: no focus change after {} ms; cancelling", self.target, elapsed);
            self.done_at = Some(now);
        }
    }

    fn fire_launch(&self) {
        let target = self.target.clone();
        let target_cb = target.clone();
        note!("home launch {} ({}): launching", target, self.label);
        bus::call(LAUNCH, json!({"id": target}), 6000, move |reply| {
            if let Err(why) = reply {
                note!("home launch {}: {}", target_cb, why);
                let target_post = target_cb.clone();
                post(move |app| {
                    if let Some(launch) = app.home_launch.as_mut().filter(|l| l.target == target_post) {
                        launch.done_at.get_or_insert(crate::ticks());
                        app.home.toast("The app did not open", true, crate::ticks());
                        app.redraw = true;
                    }
                });
            }
        });
    }

    pub fn draw(&mut self, d: &mut Draw, now: u32) {
        let p = self.progress(now);
        d.pictures.next_frame();
        d.clip(None);
        d.gfx.into_screen();
        unsafe {
            glClearColor(0.0, 0.0, 0.0, 1.0);
            glClear(GL_COLOR_BUFFER_BIT);
            glEnable(GL_BLEND);
            glBlendFuncSeparate(GL_ONE, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
        }
        if let Some(layer) = self.layer {
            let scale = 1.0 - 0.065 * p;
            let alpha = (1.0 - p).clamp(0.0, 1.0).powf(1.35);
            let (w, h) = (DESIGN_W * scale, DESIGN_H * scale);
            d.picture(layer, (DESIGN_W - w) / 2.0, (DESIGN_H - h) / 2.0, w, h, alpha);
        }
        if self.reduce_motion {
            d.fill(0.0, 0.0, DESIGN_W, DESIGN_H, 0.0, [0.0, 0.0, 0.0, p]);
            return;
        }
        let t = eased(&EASE_OUT, p).clamp(0.0, 1.0);
        let o = self.origin;
        let px = o.x + (0.0 - o.x) * t;
        let py = o.y + (0.0 - o.y) * t;
        let pw = o.w + (DESIGN_W - o.w) * t;
        let ph = o.h + (DESIGN_H - o.h) * t;
        let pr = (o.radius * (1.0 - t)).max(0.0);
        let rim_a = 0.28 * (p * std::f32::consts::PI).sin().max(0.0) * (1.0 - p);
        if rim_a > 0.001 {
            d.fill(px - 2.0, py - 2.0, pw + 4.0, ph + 4.0, pr + 2.0, [1.0, 1.0, 1.0, rim_a]);
        }
        let inner_a = (0.86 + 0.14 * p).min(1.0);
        d.fill(px, py, pw, ph, pr, [0.0, 0.0, 0.0, inner_a]);
    }
}

pub struct HomeArrive {
    started_at: u32,
    progress: Spring,
    layer: Option<Tex>,
}

impl HomeArrive {
    pub fn new(layer: Tex, now: u32) -> HomeArrive {
        let mut progress = Spring::still(0.0);
        progress.to(1.0, HOME_ARRIVE_MS, 0.0, now);
        HomeArrive { started_at: now, progress, layer: Some(layer) }
    }

    pub fn progress(&self, now: u32) -> f32 {
        let elapsed = ms_since(now, self.started_at);
        if elapsed >= HOME_ARRIVE_MS as i32 {
            1.0
        } else {
            self.progress.at(now).clamp(0.0, 1.0)
        }
    }

    pub fn finished(&self, now: u32) -> bool {
        ms_since(now, self.started_at) >= HOME_ARRIVE_MS as i32
    }

    pub fn cleanup(&mut self, d: &Draw) {
        if let Some(tex) = self.layer.take() {
            d.gfx.drop_tex(tex);
        }
    }

    pub fn draw(&mut self, d: &mut Draw, now: u32) {
        let p = self.progress(now);
        d.pictures.next_frame();
        d.clip(None);
        d.gfx.into_screen();
        unsafe {
            glClearColor(0.0, 0.0, 0.0, 1.0);
            glClear(GL_COLOR_BUFFER_BIT);
            glEnable(GL_BLEND);
            glBlendFuncSeparate(GL_ONE, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
        }
        let scale = 0.955 + 0.045 * p;
        let alpha = p.powf(0.85);
        let (w, h) = (DESIGN_W * scale, DESIGN_H * scale);
        if let Some(layer) = self.layer {
            d.picture(layer, (DESIGN_W - w) / 2.0, (DESIGN_H - h) / 2.0, w, h, alpha);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchOutcome {
    Continue,
    AlreadyThere,
    Launch,
    ShowPill,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VeilPhase {
    CheckFg,
    Cover,
    Switching,
    Settle,
    Unveil,
    AlreadyThere,
    Done,
}

pub struct SwitchVeil {
    target: String,
    label: String,
    from_home: bool,
    reduce_motion: bool,
    show_pill: bool,
    phase: VeilPhase,
    cover: Anim,
    cover_started: u32,
    check_started: u32,
    launched_at: Option<u32>,
    settle_started: Option<u32>,
    unveil_started: Option<u32>,
    pill_shown: bool,
    last_fg_poll: Option<u32>,
    fg_poll_in_flight: bool,
    fg_matched_at: Option<u32>,
    gen: u32,
}

impl SwitchVeil {
    pub fn new(target: String, label: String, from_home: bool, reduce_motion: bool, now: u32) -> SwitchVeil {
        let show_pill = is_source_app(&target);
        let mut veil = SwitchVeil {
            target,
            label,
            from_home,
            reduce_motion,
            show_pill,
            phase: VeilPhase::Cover,
            cover: Anim::still(0.0),
            cover_started: now,
            check_started: now,
            launched_at: None,
            settle_started: None,
            unveil_started: None,
            pill_shown: false,
            last_fg_poll: None,
            fg_poll_in_flight: false,
            fg_matched_at: None,
            gen: 1,
        };
        if from_home {
            veil.start_cover_from(0.0, now);
        } else {
            veil.begin_check(now);
        }
        veil
    }

    pub fn target(&self) -> &str {
        &self.target
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn set_label(&mut self, label: String) {
        if !label.is_empty() {
            self.label = label;
        }
    }

    pub fn generation(&self) -> u32 {
        self.gen
    }

    pub fn pill_shown(&self) -> bool {
        self.pill_shown
    }

    pub fn show_pill(&self) -> bool {
        self.show_pill
    }

    pub fn is_done(&self) -> bool {
        matches!(self.phase, VeilPhase::Done)
    }

    #[cfg(test)]
    pub fn phase(&self) -> VeilPhase {
        self.phase
    }

    fn cover_ms(&self) -> f32 {
        if self.reduce_motion {
            SWITCH_COVER_REDUCE_MS
        } else if self.from_home {
            SWITCH_COVER_HOME_MS
        } else {
            SWITCH_COVER_MS
        }
    }

    fn unveil_ms(&self) -> f32 {
        if self.reduce_motion { SWITCH_UNVEIL_REDUCE_MS } else { SWITCH_UNVEIL_MS }
    }

    fn begin_check(&mut self, now: u32) {
        self.phase = VeilPhase::CheckFg;
        self.check_started = now;
        let gen = self.gen;
        let target = self.target.clone();
        bus::call(GET_FOREGROUND, json!({}), 300, move |reply| {
            let fg = match reply {
                Ok(value) => value["appId"].as_str().map(str::to_string),
                Err(_) => None,
            };
            post(move |app| {
                if let Some(veil) = app.switch_veil.as_mut() {
                    if veil.gen == gen && veil.target == target {
                        veil.fg_arrived(fg, crate::ticks());
                        app.redraw = true;
                    }
                }
            });
        });
    }

    fn fg_arrived(&mut self, fg: Option<String>, now: u32) {
        if self.phase != VeilPhase::CheckFg {
            return;
        }
        if fg.as_deref() == Some(self.target.as_str()) {
            note!("switch {}: already in front", self.target);
            self.phase = VeilPhase::AlreadyThere;
        } else {
            self.start_cover_from(0.0, now);
        }
    }

    fn start_cover_from(&mut self, alpha: f32, now: u32) {
        self.phase = VeilPhase::Cover;
        self.cover = Anim::still(alpha.clamp(0.0, 1.0));
        self.cover.go(1.0, self.cover_ms(), &EASE_VEIL, now);
        self.cover_started = now;
        self.launched_at = None;
        self.settle_started = None;
        self.unveil_started = None;
        self.pill_shown = false;
        self.last_fg_poll = None;
        self.fg_poll_in_flight = false;
        self.fg_matched_at = None;
    }

    fn enter_settle(&mut self, now: u32, why: &str) {
        if self.phase != VeilPhase::Switching {
            return;
        }
        self.phase = VeilPhase::Settle;
        self.settle_started = Some(now);
        note!("switch {}: {}, settling", self.target, why);
    }

    fn fg_poll_result(&mut self, fg: Option<String>, now: u32) {
        if self.phase != VeilPhase::Switching {
            return;
        }
        if fg.as_deref() != Some(self.target.as_str()) {
            return;
        }
        if is_hdmi_like(&self.target) {
            self.fg_matched_at.get_or_insert(now);
        } else {
            self.enter_settle(now, "foreground ready");
        }
    }

    fn switch_timeout_ms(&self) -> i32 {
        if is_source_app(&self.target) { SWITCH_TIMEOUT_MS as i32 } else { SWITCH_TIMEOUT_NON_SOURCE_MS as i32 }
    }

    fn settle_ms(&self) -> i32 {
        if self.reduce_motion {
            0
        } else if self.show_pill {
            SWITCH_SETTLE_MS as i32
        } else {
            SWITCH_SETTLE_NON_SOURCE_MS as i32
        }
    }

    fn begin_unveil(&mut self, now: u32) {
        self.phase = VeilPhase::Unveil;
        self.unveil_started = Some(now);
        self.pill_shown = false;
    }

    fn unveiled_x(&self, now: u32) -> f32 {
        let Some(start) = self.unveil_started else { return 0.0 };
        let elapsed = ms_since(now, start).max(0) as f32;
        (elapsed / self.unveil_ms().max(1.0)).clamp(0.0, 1.0)
    }

    fn unveil_open(&self, now: u32) -> f32 {
        eased(&EASE_OUT, self.unveiled_x(now)).clamp(0.0, 1.0)
    }

    fn unveil_alpha(&self, now: u32) -> f32 {
        (1.0 - eased(&EASE_VEIL, self.unveiled_x(now))).clamp(0.0, 1.0)
    }

    fn black_alpha(&self, now: u32) -> f32 {
        match self.phase {
            VeilPhase::Cover => self.cover.at(now).clamp(0.0, 1.0),
            VeilPhase::Switching | VeilPhase::Settle => 1.0,
            VeilPhase::Unveil => self.unveil_alpha(now),
            VeilPhase::CheckFg | VeilPhase::AlreadyThere | VeilPhase::Done => 0.0,
        }
    }

    pub fn retarget(&mut self, target: String, label: String, now: u32) {
        self.gen = self.gen.wrapping_add(1);
        self.target = target;
        self.show_pill = is_source_app(&self.target);
        if !label.is_empty() {
            self.label = label;
        }
        let alpha = self.black_alpha(now);
        self.start_cover_from(alpha, now);
        note!("switch: retargeting to {} ({})", self.target, self.label);
    }

    pub fn on_banner_signal(&mut self, label: &str, now: u32) {
        if !label.is_empty() {
            self.label = label.to_string();
        }
        match self.phase {
            VeilPhase::Switching => {
                self.enter_settle(now, "banner signal");
            }
            VeilPhase::Cover | VeilPhase::Settle | VeilPhase::Unveil if !self.pill_shown => {
                // keep the latest label if it arrived before the veil finished
            }
            _ => {}
        }
    }

    pub fn launch_failed(&mut self, now: u32) {
        if matches!(self.phase, VeilPhase::Cover | VeilPhase::Switching | VeilPhase::Settle) {
            note!("switch {}: launch failed, unveiling", self.target);
            self.begin_unveil(now);
        }
    }

    pub fn update(&mut self, now: u32) -> SwitchOutcome {
        match self.phase {
            VeilPhase::CheckFg => {
                if ms_since(now, self.check_started) >= 380 {
                    self.start_cover_from(0.0, now);
                }
                SwitchOutcome::Continue
            }
            VeilPhase::AlreadyThere => SwitchOutcome::AlreadyThere,
            VeilPhase::Cover => {
                let elapsed = ms_since(now, self.cover_started);
                let done = self.cover.at(now) >= 0.995 || elapsed >= self.cover_ms() as i32;
                if done {
                    self.phase = VeilPhase::Switching;
                    self.launched_at = Some(now);
                    SwitchOutcome::Launch
                } else {
                    SwitchOutcome::Continue
                }
            }
            VeilPhase::Switching => {
                if self.launched_at.is_some_and(|at| ms_since(now, at) >= self.switch_timeout_ms()) {
                    self.begin_unveil(now);
                    return SwitchOutcome::Continue;
                }
                if self.fg_matched_at.is_some_and(|at| ms_since(now, at) >= SWITCH_BANNER_WAIT_MS as i32) {
                    self.enter_settle(now, "foreground matched");
                }
                if self.phase == VeilPhase::Switching
                    && self.last_fg_poll.is_none_or(|at| ms_since(now, at) >= SWITCH_FG_POLL_MS as i32)
                    && !self.fg_poll_in_flight
                {
                    self.last_fg_poll = Some(now);
                    self.fg_poll_in_flight = true;
                    let gen = self.gen;
                    let target = self.target.clone();
                    bus::call(GET_FOREGROUND, json!({}), 300, move |reply| {
                        let fg = match reply {
                            Ok(value) => value["appId"].as_str().map(str::to_string),
                            Err(_) => None,
                        };
                        post(move |app| {
                            if let Some(veil) = app.switch_veil.as_mut() {
                                if veil.gen == gen && veil.target == target {
                                    veil.fg_poll_in_flight = false;
                                    veil.fg_poll_result(fg, crate::ticks());
                                    app.redraw = true;
                                }
                            }
                        });
                    });
                }
                SwitchOutcome::Continue
            }
            VeilPhase::Settle => {
                let settle = self.settle_ms();
                if self.settle_started.is_none_or(|at| ms_since(now, at) >= settle) {
                    self.begin_unveil(now);
                }
                SwitchOutcome::Continue
            }
            VeilPhase::Unveil => {
                if self.show_pill && !self.pill_shown && self.unveil_open(now) >= SWITCH_PILL_OPEN {
                    self.pill_shown = true;
                    return SwitchOutcome::ShowPill;
                }
                if self.unveiled_x(now) >= 1.0 {
                    self.phase = VeilPhase::Done;
                    SwitchOutcome::Done
                } else {
                    SwitchOutcome::Continue
                }
            }
            VeilPhase::Done => SwitchOutcome::Done,
        }
    }

    pub fn draw(&self, d: &mut Draw, now: u32) {
        match self.phase {
            VeilPhase::CheckFg | VeilPhase::AlreadyThere | VeilPhase::Done => {}
            VeilPhase::Cover => {
                let alpha = self.cover.at(now).clamp(0.0, 1.0);
                if alpha > 0.001 {
                    d.fill(0.0, 0.0, DESIGN_W, DESIGN_H, 0.0, [0.0, 0.0, 0.0, alpha]);
                }
            }
            VeilPhase::Switching | VeilPhase::Settle => {
                d.aperture_veil(1.0, 0.0, 0.30);
            }
            VeilPhase::Unveil => {
                let open = self.unveil_open(now);
                let alpha = self.unveil_alpha(now);
                if self.reduce_motion {
                    d.fill(0.0, 0.0, DESIGN_W, DESIGN_H, 0.0, [0.0, 0.0, 0.0, alpha]);
                } else {
                    d.aperture_veil(alpha, open, 0.30);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_apps_are_hdmi_external_inputs_and_live_tv() {
        assert!(is_source_app("com.webos.app.hdmi1"));
        assert!(is_source_app("com.webos.app.hdmi4"));
        assert!(is_source_app("com.webos.app.externalinput.av1"));
        assert!(is_source_app("com.webos.app.externalinput.component"));
        assert!(is_source_app("com.webos.app.livetv"));
        assert!(!is_source_app("com.webos.app.home"));
        assert!(!is_source_app("youtube.leanback.v4"));
    }

    #[test]
    fn switch_veil_covers_apps_but_not_lumen_or_system_panels() {
        assert!(!uses_switch_veil(""));
        assert!(!uses_switch_veil("lumen:home"));
        assert!(!uses_switch_veil("com.samrenfrew.lumen"));
        assert!(!uses_switch_veil("com.samrenfrew.lumen.native"));
        assert!(!uses_switch_veil("com.samrenfrew.lumen.native.overlay"));
        assert!(!uses_switch_veil("com.palm.app.settings"));
        assert!(!uses_switch_veil("com.webos.app.volume"));
        assert!(uses_switch_veil("com.webos.app.hdmi1"));
        assert!(uses_switch_veil("com.webos.app.livetv"));
        assert!(uses_switch_veil("youtube.leanback.v4"));
        assert!(uses_switch_veil("org.webosbrew.hbchannel.app"));
    }

    #[test]
    fn non_source_app_fg_match_settles_and_unveils_without_a_pill() {
        let now = 0;
        let mut veil = SwitchVeil::new("youtube.leanback.v4".into(), "YouTube".into(), true, false, now);
        assert!(!veil.show_pill());
        let mut launch_at = 0;
        for at in 0..300 {
            if veil.update(at) == SwitchOutcome::Launch {
                launch_at = at;
                break;
            }
        }
        assert_eq!(veil.phase(), VeilPhase::Switching);
        veil.fg_poll_result(Some("youtube.leanback.v4".into()), launch_at + 20);
        assert_eq!(veil.phase(), VeilPhase::Settle);
        let mut pill_count = 0;
        let mut done = false;
        for at in launch_at + 20..launch_at + 2200 {
            match veil.update(at) {
                SwitchOutcome::ShowPill => pill_count += 1,
                SwitchOutcome::Done => {
                    done = true;
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(pill_count, 0);
        assert!(done);
    }

    #[test]
    fn already_there_for_a_non_source_app_does_not_show_a_pill() {
        let mut veil = SwitchVeil::new("youtube.leanback.v4".into(), "YouTube".into(), false, false, 0);
        assert_eq!(veil.phase(), VeilPhase::CheckFg);
        assert!(!veil.show_pill());
        veil.fg_arrived(Some("youtube.leanback.v4".into()), 10);
        assert_eq!(veil.phase(), VeilPhase::AlreadyThere);
        assert_eq!(veil.update(20), SwitchOutcome::AlreadyThere);
    }

    #[test]
    fn the_fallback_origin_is_centred() {
        let o = Origin::center();
        assert!((o.x + o.w / 2.0 - DESIGN_W / 2.0).abs() < 0.01);
        assert!((o.y + o.h / 2.0 - DESIGN_H / 2.0).abs() < 0.01);
        assert!(o.w > 0.0 && o.h > 0.0 && o.radius > 0.0);
    }

    #[test]
    fn home_launch_starts_at_zero_and_reaches_one_without_overshoot() {
        let now = 1000;
        let launch = HomeLaunch::new("youtube.leanback.v4".into(), "YouTube".into(), Origin::center(), false, now);
        assert_eq!(launch.progress(now), 0.0);
        let mut last = 0.0;
        for at in (now..now + 800).step_by(10) {
            let p = launch.progress(at);
            assert!(p >= last - 1e-4 && p <= 1.0 + 1e-4);
            last = p;
        }
        assert!((launch.progress(now + 800) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn switch_cover_reaches_switching_and_hard_timeout_unveils() {
        let now = 1000;
        let mut veil = SwitchVeil::new("com.webos.app.hdmi1".into(), "HDMI 1".into(), true, false, now);
        assert_eq!(veil.phase(), VeilPhase::Cover);
        let mut launched_at = None;
        for at in now..now + 400 {
            if veil.update(at) == SwitchOutcome::Launch {
                launched_at = Some(at);
                break;
            }
        }
        let launched_at = launched_at.expect("cover should finish and launch");
        assert_eq!(veil.phase(), VeilPhase::Switching);
        let mut unveiled = false;
        for at in launched_at..launched_at + SWITCH_TIMEOUT_MS + 50 {
            veil.update(at);
            if veil.phase() == VeilPhase::Unveil {
                unveiled = true;
                break;
            }
        }
        assert!(unveiled, "hard timeout enters unveil");
    }

    #[test]
    fn banner_signal_enters_settle_and_unveil_finishes_with_pill_once() {
        let now = 0;
        let mut veil = SwitchVeil::new("com.webos.app.hdmi1".into(), "HDMI 1".into(), true, false, now);
        let mut launch_at = 0;
        for at in 0..200 {
            if veil.update(at) == SwitchOutcome::Launch {
                launch_at = at;
                break;
            }
        }
        veil.on_banner_signal("Chromecast", launch_at);
        assert_eq!(veil.phase(), VeilPhase::Settle);
        assert_eq!(veil.label(), "Chromecast");
        let mut pill_count = 0;
        let mut done = false;
        for at in launch_at..launch_at + 3000 {
            match veil.update(at) {
                SwitchOutcome::ShowPill => pill_count += 1,
                SwitchOutcome::Done => {
                    done = true;
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(pill_count, 1);
        assert!(done);
    }

    #[test]
    fn retarget_from_unveil_returns_to_cover() {
        let mut veil = SwitchVeil::new("com.webos.app.hdmi1".into(), "HDMI 1".into(), true, false, 0);
        for at in 0..150 {
            if veil.update(at) == SwitchOutcome::Launch {
                break;
            }
        }
        veil.on_banner_signal("HDMI 1", 100);
        for at in 100..400 {
            veil.update(at);
            if veil.phase() == VeilPhase::Unveil {
                break;
            }
        }
        veil.retarget("com.webos.app.hdmi2".into(), "HDMI 2".into(), 350);
        assert_eq!(veil.phase(), VeilPhase::Cover);
        assert_eq!(veil.target(), "com.webos.app.hdmi2");
        assert_eq!(veil.label(), "HDMI 2");
    }
}
