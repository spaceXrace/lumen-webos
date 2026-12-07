use crate::root;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const ON_TV: bool = cfg!(feature = "webos");
const READ_ALL_DEDUP: Duration = Duration::from_millis(500);

pub const DEFAULT_SOUND_OUTPUTS: [&str; 2] = ["tv_speaker", "external_arc"];

#[derive(Clone, PartialEq, Debug)]
pub struct BtDevice {
    pub address: String,
    pub name: String,
    pub state: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PendingOutput {
    pub id: String,
    pub label: String,
    pub gen: u64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Controls {
    pub picture: String,
    pub sound: String,
    pub sound_output: String,
    pub bt_devices: Vec<BtDevice>,
    pub pending_output: Option<PendingOutput>,
    pub backlight: Option<i32>,
    pub eye_comfort: bool,
    pub sleep: String,
}

static LAST: Mutex<Option<Controls>> = Mutex::new(None);
static AUDIO_GEN: AtomicU64 = AtomicU64::new(0);
static READ_ALL_AT: Mutex<Option<Instant>> = Mutex::new(None);

pub fn next_audio_gen() -> u64 {
    AUDIO_GEN.fetch_add(1, Ordering::SeqCst) + 1
}

fn before_any_read() -> Controls {
    Controls {
        picture: "normal".into(),
        sound: "standard".into(),
        sound_output: "tv_speaker".into(),
        bt_devices: Vec::new(),
        pending_output: None,
        backlight: if ON_TV { None } else { Some(100) },
        eye_comfort: false,
        sleep: "off".into(),
    }
}

pub fn picture_label(mode: &str) -> &str {
    match mode {
        "vivid" => "Vivid",
        "normal" => "Standard",
        "eco" => "Eco",
        "cinema" => "Cinema",
        "sports" => "Sports",
        "game" => "Game",
        "filmMaker" => "FILMMAKER",
        "expert1" => "Expert (bright room)",
        "expert2" => "Expert (dark room)",
        "hdrEffect" => "HDR Effect",
        "hdrStandard" => "HDR Standard",
        "hdrCinema" => "HDR Cinema",
        "hdrGame" => "HDR Game",
        other => other,
    }
}

pub fn sound_label(mode: &str) -> &str {
    match mode {
        "standard" => "Standard",
        "news" => "Clear Voice",
        "movie" => "Cinema",
        "music" => "Music",
        "sports" => "Sports",
        "game" => "Game Optimizer",
        "aiSound" => "AI Sound",
        "aiSoundPlus" => "AI Sound Pro",
        "custom" => "Custom",
        other => other,
    }
}

pub fn sound_output_label(output: &str) -> &str {
    match output {
        "tv_speaker" => "TV Speakers",
        "external_arc" => "HDMI ARC",
        "external_optical" => "Optical",
        "headphone" => "Headphones",
        "lineout" => "Line Out",
        "tv_speaker_headphone" => "TV Speakers + Headphones",
        "tv_external_speaker" => "TV + Optical",
        "tv_speaker_bluetooth" => "TV Speakers + Bluetooth",
        "tv_speaker_external_arc" => "TV Speakers + HDMI ARC",
        "bt_soundbar" | "bt_audio" | "bt_atmos" => "Bluetooth",
        "wisa_speaker" => "WiSA Speakers",
        "usb_speaker" => "USB Audio",
        "wow_cast" => "WOWCAST",
        other => other,
    }
}

pub fn is_bt_sound_output(output: &str) -> bool {
    matches!(output, "bt_soundbar" | "bt_audio" | "tv_speaker_bluetooth" | "bt_atmos")
}

pub fn bt_output_id(address: &str) -> String {
    format!("bt:{}", address.to_ascii_lowercase())
}

pub fn bt_address_of(id: &str) -> Option<&str> {
    id.strip_prefix("bt:").filter(|a| root::bt_address_ok(a))
}

pub fn bt_devices_from_json(text: &str) -> Vec<BtDevice> {
    let reply: Value = serde_json::from_str(text.trim()).unwrap_or(Value::Null);
    let mut devices = Vec::new();
    for item in reply["devices"].as_array().map_or(&[][..], Vec::as_slice) {
        let Some(address) = item["address"].as_str().map(|a| a.to_ascii_lowercase()).filter(|a| root::bt_address_ok(a)) else { continue };
        let Some(name) = item["name"].as_str().map(str::trim).filter(|n| !n.is_empty()) else { continue };
        if devices.iter().any(|d: &BtDevice| d.address == address) {
            continue;
        }
        let state = item["state"].as_str().unwrap_or("disconnected").to_ascii_lowercase();
        devices.push(BtDevice { address, name: name.to_string(), state });
    }
    devices
}

pub fn active_output_id(values: &Controls) -> String {
    if let Some(pending) = &values.pending_output {
        return pending.id.clone();
    }
    if is_bt_sound_output(&values.sound_output) {
        if let Some(d) = values.bt_devices.iter().find(|d| d.state == "connected").or_else(|| values.bt_devices.iter().find(|d| d.state == "connecting")) {
            return bt_output_id(&d.address);
        }
    }
    values.sound_output.clone()
}

pub fn active_output_label(values: &Controls) -> String {
    if let Some(pending) = &values.pending_output {
        if bt_address_of(&pending.id).is_some() {
            return "Connecting…".to_string();
        }
        return pending.label.clone();
    }
    if is_bt_sound_output(&values.sound_output) {
        if let Some(d) = values.bt_devices.iter().find(|d| d.state == "connected").or_else(|| values.bt_devices.iter().find(|d| d.state == "connecting")) {
            return d.name.clone();
        }
        return "Bluetooth".to_string();
    }
    sound_output_label(&values.sound_output).to_string()
}

pub fn is_pending_output(values: &Controls, id: &str) -> bool {
    values.pending_output.as_ref().is_some_and(|p| p.id == id)
}

pub fn is_bt_active(values: &Controls) -> bool {
    if let Some(pending) = &values.pending_output {
        return bt_address_of(&pending.id).is_some();
    }
    is_bt_sound_output(&values.sound_output)
}

fn clear_pending_if_settled(c: &mut Controls) {
    let settled = match &c.pending_output {
        Some(pending) => match bt_address_of(&pending.id) {
            Some(addr) => is_bt_sound_output(&c.sound_output) && c.bt_devices.iter().any(|d| d.address == addr && d.state == "connected"),
            None => c.sound_output == pending.id,
        },
        None => false,
    };
    if settled {
        c.pending_output = None;
    }
}

pub fn clear_pending(gen: u64) {
    patch(|c| {
        if c.pending_output.as_ref().is_some_and(|p| p.gen == gen) {
            c.pending_output = None;
        }
    });
}

pub fn poll_audio_until_settled(gen: u64, intervals_ms: &'static [u64]) {
    if !ON_TV {
        return;
    }
    std::thread::spawn(move || {
        read_audio();
        for &delay in intervals_ms {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            if !values().pending_output.as_ref().is_some_and(|p| p.gen == gen) {
                return;
            }
            read_audio();
        }
        std::thread::sleep(std::time::Duration::from_millis(800));
        clear_pending(gen);
        read_audio();
    });
}

pub fn values() -> Controls {
    LAST.lock().ok().and_then(|last| last.clone()).unwrap_or_else(before_any_read)
}

pub fn patch(change: impl FnOnce(&mut Controls)) {
    if let Ok(mut last) = LAST.lock() {
        let mut now = last.clone().unwrap_or_else(before_any_read);
        change(&mut now);
        *last = Some(now);
    }
    crate::wake();
}

fn backlight_level(text: &str) -> Option<i32> {
    text.parse::<i32>().ok().filter(|level| (0..=100).contains(level))
}

pub fn read_audio() {
    if !ON_TV {
        return;
    }
    root::get_setting("soundOutput", |v| {
        if let Some(output) = v.ok().filter(|o| !o.is_empty()) {
            patch(|c| {
                c.sound_output = output;
                clear_pending_if_settled(c);
            });
        }
    });
    root::bt_paired_audio(|v| {
        if let Ok(text) = v {
            let devices = bt_devices_from_json(&text);
            patch(|c| {
                c.bt_devices = devices;
                clear_pending_if_settled(c);
            });
        }
    });
}

pub fn read_all() {
    if !ON_TV {
        return;
    }
    if let Ok(mut at) = READ_ALL_AT.lock() {
        if at.is_some_and(|t| t.elapsed() < READ_ALL_DEDUP) {
            return;
        }
        *at = Some(Instant::now());
    }
    read_backlight();
    read_audio();
    root::get_setting("pictureMode", |v| {
        if let Some(mode) = v.ok().filter(|m| !m.is_empty()) {
            patch(|c| c.picture = mode);
        }
    });
    root::get_setting("soundMode", |v| {
        if let Some(mode) = v.ok().filter(|m| !m.is_empty()) {
            patch(|c| c.sound = mode);
        }
    });
    root::get_setting("sleepTimer", |v| {
        if let Some(minutes) = v.ok().filter(|m| !m.is_empty()) {
            patch(|c| c.sleep = minutes);
        }
    });
    root::get_setting("eyeComfortMode", |v| {
        if let Ok(mode) = v {
            patch(|c| c.eye_comfort = mode == "on");
        }
    });
}

pub fn read_backlight() {
    if !ON_TV {
        return;
    }
    root::get_setting("backlight", |v| {
        if let Some(level) = v.ok().as_deref().and_then(backlight_level) {
            patch(|c| c.backlight = Some(level));
        }
    });
}

fn set(key: &str, value: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    if ON_TV {
        root::set_setting(key, value, then);
    } else {
        then(Ok(()));
    }
}

pub fn set_picture_mode(mode: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    set("pictureMode", mode, then);
}

pub fn set_sound_mode(mode: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    set("soundMode", mode, then);
}

pub fn set_sound_output(output: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    if ON_TV {
        root::set_sound_output(output, then);
    } else {
        then(Ok(()));
    }
}

pub fn connect_bt_audio(address: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    if ON_TV {
        root::bt_connect_audio(address, then);
    } else {
        then(Ok(()));
    }
}

pub fn set_sleep_timer(minutes: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    set("sleepTimer", minutes, then);
}

pub fn sleep_label(minutes: &str) -> String {
    match minutes.parse::<u32>() {
        Ok(m) if m >= 60 && m % 60 == 0 => format!("{} hr", m / 60),
        Ok(m) if m >= 60 => format!("{} hr {} min", m / 60, m % 60),
        Ok(m) => format!("{m} min"),
        Err(_) => "Off".to_string(),
    }
}

pub fn set_backlight(level: i32, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    set("backlight", &level.to_string(), then);
}

pub fn set_eye_comfort(on: bool, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    set("eyeComfortMode", if on { "on" } else { "off" }, then);
}

pub fn screen_off(then: impl FnOnce(Result<(), String>) + Send + 'static) {
    root::screen_off(then);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sleep_timer_reads_in_minutes_then_hours_and_off_when_unset() {
        let shown: Vec<String> = crate::root::SLEEP_MINUTES.iter().map(|m| sleep_label(m)).collect();
        assert_eq!(shown, ["Off", "10 min", "20 min", "30 min", "1 hr", "1 hr 30 min", "2 hr", "3 hr", "4 hr"]);
    }

    #[test]
    fn paired_bluetooth_audio_devices_are_parsed_and_validated() {
        let reply = r#"{"returnValue":true,"count":2,"devices":[{"name":"Vincent's AirPods(61)","state":"disconnected","address":"30:7A:D2:34:90:61"},{"name":"Bad","state":"connected","address":"not-a-mac"},{"name":"Vincent's AirPods(61)","state":"connected","address":"30:7a:d2:34:90:61"}]}"#;
        let devices = bt_devices_from_json(reply);
        assert_eq!(devices, [BtDevice { address: "30:7a:d2:34:90:61".into(), name: "Vincent's AirPods(61)".into(), state: "disconnected".into() }]);
    }

    #[test]
    fn the_active_output_shows_the_connected_bluetooth_device_name_when_on_bluetooth() {
        let mut c = before_any_read();
        assert_eq!(active_output_label(&c), "TV Speakers");
        assert_eq!(active_output_id(&c), "tv_speaker");
        c.sound_output = "external_arc".into();
        assert_eq!(active_output_label(&c), "HDMI ARC");
        c.sound_output = "bt_soundbar".into();
        assert_eq!(active_output_label(&c), "Bluetooth");
        c.bt_devices.push(BtDevice { address: "30:7a:d2:34:90:61".into(), name: "Vincent's AirPods(61)".into(), state: "connected".into() });
        assert_eq!(active_output_label(&c), "Vincent's AirPods(61)");
        assert_eq!(active_output_id(&c), "bt:30:7a:d2:34:90:61");
    }

    #[test]
    fn a_pending_bluetooth_connect_survives_intermediate_tv_speaker_reads_until_connected() {
        let mut c = before_any_read();
        c.bt_devices.push(BtDevice { address: "30:7a:d2:34:90:61".into(), name: "Vincent's AirPods(61)".into(), state: "disconnected".into() });
        c.pending_output = Some(PendingOutput { id: "bt:30:7a:d2:34:90:61".into(), label: "Vincent's AirPods(61)".into(), gen: 1 });
        // Intermediate read still sees tv_speaker and connecting: pending stays active
        c.sound_output = "tv_speaker".into();
        c.bt_devices[0].state = "connecting".into();
        clear_pending_if_settled(&mut c);
        assert!(c.pending_output.is_some());
        assert_eq!(active_output_id(&c), "bt:30:7a:d2:34:90:61");
        assert_eq!(active_output_label(&c), "Connecting…");
        assert!(is_bt_active(&c));
        // Once TV switches soundOutput to bt_soundbar and reports connected, pending clears
        c.sound_output = "bt_soundbar".into();
        c.bt_devices[0].state = "connected".into();
        clear_pending_if_settled(&mut c);
        assert!(c.pending_output.is_none());
        assert_eq!(active_output_id(&c), "bt:30:7a:d2:34:90:61");
        assert_eq!(active_output_label(&c), "Vincent's AirPods(61)");
    }
}
