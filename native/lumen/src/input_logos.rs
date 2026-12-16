// Pictures for HDMI inputs: the generated brand tiles in icons/inputs/logos/ (catalog.json)
// and pictures from a URL the user pasted. Stored per input appId in config.inputLogos as
// a logo id or url:<address>; missing keeps LG's own input icon.

use crate::draw::{decoded_bytes, Decoded};
use crate::{store, util};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

pub const URL_PREFIX: &str = "url:";
pub const CUSTOM_GROUP: &str = "Custom";

#[derive(Clone, PartialEq, Debug)]
pub struct Logo {
    pub id: String,
    pub group: String,
    pub title: String,
    pub file: String,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Catalog {
    pub groups: Vec<String>,
    pub logos: Vec<Logo>,
}

pub fn parse_catalog(text: &str) -> Catalog {
    let Ok(root) = serde_json::from_str::<Value>(text) else { return Catalog::default() };
    let groups: Vec<String> = root["groups"].as_array().into_iter().flatten().filter_map(|g| g.as_str().map(String::from)).collect();
    let logos: Vec<Logo> = root["logos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            let id = l["id"].as_str()?;
            let group = l["group"].as_str()?;
            let title = l["title"].as_str()?;
            let file = l["file"].as_str()?;
            let plain = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            let safe_file = file.ends_with(".png") && !file.contains('/') && !file.contains('\\') && file.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_');
            (plain && safe_file).then(|| Logo { id: id.into(), group: group.into(), title: title.into(), file: file.into() })
        })
        .collect();
    Catalog { groups, logos }
}

pub fn load_catalog(app_dir: &str) -> Catalog {
    parse_catalog(&std::fs::read_to_string(format!("{app_dir}/icons/inputs/logos/catalog.json")).unwrap_or_default())
}

pub fn logo_file<'a>(catalog: &'a Catalog, id: &str) -> Option<&'a str> {
    catalog.logos.iter().find(|l| l.id == id).map(|l| l.file.as_str())
}

pub fn valid_image_url(raw: &str) -> bool {
    let url = raw.trim();
    !url.is_empty() && url.len() <= 4096 && (url.starts_with("http://") || url.starts_with("https://")) && !url.bytes().any(|b| b.is_ascii_whitespace() || b == b'"' || b == b'\'')
}

pub fn valid_value(value: &str, catalog: &Catalog) -> bool {
    if let Some(url) = value.strip_prefix(URL_PREFIX) {
        valid_image_url(url)
    } else {
        logo_file(catalog, value).is_some()
    }
}

fn cache_name(value: &str) -> Option<String> {
    let url = value.strip_prefix(URL_PREFIX)?;
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in url.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    Some(format!("input-{hash:016x}.img"))
}

pub fn cached_path(value: &str) -> Option<String> {
    cache_name(value).map(|name| store::path(&name))
}

/// The file for a stored choice: a bundled logo tile, or the downloaded copy of a URL picture.
pub fn art_path(app_dir: &str, value: &str, catalog: &Catalog) -> Option<String> {
    if value.starts_with(URL_PREFIX) {
        cached_path(value)
    } else {
        logo_file(catalog, value).map(|file| format!("{app_dir}/icons/inputs/logos/{file}"))
    }
}

pub fn art_key(value: &str) -> String {
    match cache_name(value) {
        Some(name) => format!("inputart:{name}"),
        None => format!("inputart:{value}"),
    }
}

fn in_flight() -> &'static Mutex<HashSet<String>> {
    static ASKING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    ASKING.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Downloads a URL picture into the store once and decodes it to check it is an image.
/// `then` runs on the worker thread when a download finishes (or failed); it is not called
/// when the picture is already kept.
pub fn ensure(value: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    let Some(url) = value.strip_prefix(URL_PREFIX) else { return };
    if !valid_image_url(url) {
        then(Err("not a valid image URL".into()));
        return;
    }
    let Some(name) = cache_name(value) else { return };
    if store::has(&name) {
        return;
    }
    {
        let Ok(mut asking) = in_flight().lock() else { return };
        if !asking.insert(value.to_string()) {
            return;
        }
    }
    let owned = value.to_string();
    let url = url.to_string();
    std::thread::spawn(move || {
        let fetched = util::http_get(&url).and_then(|bytes| {
            let Some(_) = decoded_bytes(&bytes) else { return Err("the answer was not an image".to_string()) };
            if !store::write(&name, &bytes) {
                return Err("the picture could not be kept".to_string());
            }
            Ok(())
        });
        // Keep the entry marked after a failure too, so a broken URL does not retry and toast every frame.
        let _ = owned;
        then(fetched);
    });
}

/// A decoded picture, rounded at the corners for the picker tiles (cached in Draw's picture cache).
pub fn decoded_art(path: &str, round: f32) -> Option<Decoded> {
    let mut picture = crate::draw::decoded(path)?;
    if round > 0.0 && picture.w > 1 && picture.h > 1 {
        let radius = round * picture.w as f32 / 360.0;
        let (w, h) = (picture.w as f32, picture.h as f32);
        for y in 0..picture.h as usize {
            for x in 0..picture.w as usize {
                let (px, py) = (x as f32 + 0.5 - w / 2.0, y as f32 + 0.5 - h / 2.0);
                let (qx, qy) = (px.abs() - w / 2.0 + radius, py.abs() - h / 2.0 + radius);
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
                let cover = (0.5 - d).clamp(0.0, 1.0);
                if cover < 1.0 {
                    let at = (y * picture.w as usize + x) * 4;
                    for c in 0..4 {
                        picture.rgba[at + c] = (picture.rgba[at + c] as f32 * cover) as u8;
                    }
                }
            }
        }
    }
    Some(picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_keeps_only_safe_logo_names() {
        let catalog = parse_catalog(r#"{"groups":["Games","Other"],"logos":[
            {"id":"ps5","group":"Games","title":"PlayStation 5","file":"ps5.png"},
            {"id":"bad/id","group":"Games","title":"Bad","file":"x.png"},
            {"id":"ok","group":"Games","title":"Bad file","file":"../x.png"}
        ]}"#);
        assert_eq!(catalog.groups, ["Games", "Other"]);
        assert_eq!(catalog.logos.len(), 1);
        assert_eq!(catalog.logos[0].file, "ps5.png");
        assert!(valid_value("ps5", &catalog));
        assert!(!valid_value("missing", &catalog));
    }

    #[test]
    fn url_values_are_checked_and_map_to_a_stable_cache_name() {
        assert!(valid_image_url("https://example.com/a.jpg"));
        assert!(!valid_image_url("example.com/a.jpg"));
        assert!(!valid_image_url("https://example.com/a b.jpg"));
        assert!(valid_value("url:https://example.com/a.jpg", &Catalog::default()));
        assert!(!valid_value("url:javascript:alert(1)", &Catalog::default()));
        assert_eq!(cache_name("url:https://example.com/a.jpg"), cache_name("url:https://example.com/a.jpg"));
        assert_ne!(cache_name("url:https://example.com/a.jpg"), cache_name("url:https://example.com/b.jpg"));
    }
}
