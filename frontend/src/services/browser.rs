//! The few browser facts Iced does not expose. On a normal computer (used only for unit tests)
//! simple stand-ins are used.

use chrono::{DateTime, Datelike, NaiveDate};

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    pub fn today() -> NaiveDate {
        let d = js_sys::Date::new_0();
        NaiveDate::from_ymd_opt(d.get_full_year() as i32, d.get_month() + 1, d.get_date()).unwrap_or_default()
    }

    pub fn now_millis() -> i64 {
        js_sys::Date::now() as i64
    }

    pub fn origin() -> String {
        web_sys::window().and_then(|w| w.location().origin().ok()).unwrap_or_default()
    }

    pub fn path() -> String {
        web_sys::window().and_then(|w| w.location().pathname().ok()).unwrap_or_else(|| "/".to_string())
    }

    pub fn push_path(path: &str) {
        if let Some(h) = web_sys::window().and_then(|w| w.history().ok()) {
            let _ = h.push_state_with_url(&JsValue::NULL, "", Some(path));
        }
    }

    pub fn replace_path(path: &str) {
        if let Some(h) = web_sys::window().and_then(|w| w.history().ok()) {
            let _ = h.replace_state_with_url(&JsValue::NULL, "", Some(path));
        }
    }

    /// Full page load of `path` (used after sign-in and sign-out so the server hands out the right bundle).
    pub fn navigate(path: &str) {
        if let Some(w) = web_sys::window() {
            let _ = w.location().set_href(path);
        }
    }

    pub fn set_title(title: &str) {
        if let Some(d) = web_sys::window().and_then(|w| w.document()) {
            d.set_title(title);
        }
    }

    /// Give the Iced canvas keyboard focus (a fresh page would otherwise spend the first Tab on it).
    pub fn focus_canvas() {
        if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.query_selector("canvas").ok().flatten()) {
            if let Ok(h) = el.dyn_into::<web_sys::HtmlElement>() {
                let _ = h.focus();
            }
        }
    }

    pub fn window_width() -> f32 {
        web_sys::window().and_then(|w| w.inner_width().ok()).and_then(|v| v.as_f64()).unwrap_or(1280.0) as f32
    }

    pub fn prefers_reduced_motion() -> bool {
        web_sys::window().and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten()).map(|m| m.matches()).unwrap_or(false)
    }

    pub fn local_parts(utc_millis: i64) -> (NaiveDate, u32, u32) {
        let d = js_sys::Date::new(&JsValue::from_f64(utc_millis as f64));
        (NaiveDate::from_ymd_opt(d.get_full_year() as i32, d.get_month() + 1, d.get_date()).unwrap_or_default(), d.get_hours(), d.get_minutes())
    }

    pub fn random_hex(n: usize) -> String {
        (0..n).map(|_| format!("{:x}", (js_sys::Math::random() * 16.0) as u32 % 16)).collect()
    }

    pub async fn sleep(ms: u32) {
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            if let Some(w) = web_sys::window() {
                let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms as i32);
            }
        });
        let _ = JsFuture::from(promise).await;
    }

    pub fn download(filename: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
        let err = |_| "The browser blocked the download.".to_string();
        let array = js_sys::Uint8Array::from(bytes);
        let parts = js_sys::Array::new();
        parts.push(&array);
        let props = web_sys::BlobPropertyBag::new();
        props.set_type(mime);
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &props).map_err(err)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(err)?;
        let document = web_sys::window().and_then(|w| w.document()).ok_or("No document.")?;
        let a: web_sys::HtmlAnchorElement = document.create_element("a").map_err(err)?.dyn_into().map_err(|_| "No link element.".to_string())?;
        a.set_href(&url);
        a.set_download(filename);
        a.click();
        let _ = web_sys::Url::revoke_object_url(&url);
        Ok(())
    }

    /// Ask the browser for a CSV file. `Ok(None)` means the person cancelled.
    pub async fn pick_csv() -> Result<Option<(String, Vec<u8>)>, String> {
        let fail = |_| "Could not open the file chooser.".to_string();
        let document = web_sys::window().and_then(|w| w.document()).ok_or("No document.")?;
        let input: web_sys::HtmlInputElement = document.create_element("input").map_err(fail)?.dyn_into().map_err(|_| "No input element.".to_string())?;
        input.set_type("file");
        input.set_accept(".csv,text/csv");
        let target = input.clone();
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            let done = Closure::once_into_js(move || {
                let _ = resolve.call0(&JsValue::NULL);
            });
            let _ = target.add_event_listener_with_callback("change", done.unchecked_ref());
            let _ = target.add_event_listener_with_callback("cancel", done.unchecked_ref());
        });
        input.click();
        JsFuture::from(promise).await.map_err(fail)?;
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return Ok(None);
        };
        let buffer = JsFuture::from(file.array_buffer()).await.map_err(fail)?;
        let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
        Ok(Some((file.name(), bytes)))
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;
    use chrono::Timelike;

    pub fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 28).unwrap_or_default()
    }

    pub fn now_millis() -> i64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
    }

    pub fn origin() -> String {
        "http://127.0.0.1:8080".to_string()
    }

    pub fn path() -> String {
        "/".to_string()
    }

    pub fn push_path(_: &str) {}

    pub fn replace_path(_: &str) {}

    pub fn navigate(_: &str) {}

    pub fn set_title(_: &str) {}

    pub fn focus_canvas() {}

    pub fn window_width() -> f32 {
        1280.0
    }

    pub fn prefers_reduced_motion() -> bool {
        false
    }

    pub fn local_parts(utc_millis: i64) -> (NaiveDate, u32, u32) {
        let dt = DateTime::from_timestamp_millis(utc_millis).unwrap_or_default();
        (dt.date_naive(), dt.hour(), dt.minute())
    }

    pub fn random_hex(n: usize) -> String {
        let t = now_millis() as u64;
        (0..n).map(|i| format!("{:x}", (t >> (i % 8)) & 0xf)).collect()
    }

    pub async fn sleep(_ms: u32) {}

    pub fn download(_: &str, _: &str, _: &[u8]) -> Result<(), String> {
        Err("Downloads need the browser.".into())
    }

    pub async fn pick_csv() -> Result<Option<(String, Vec<u8>)>, String> {
        Ok(None)
    }
}

pub use imp::{
    download, focus_canvas, navigate, now_millis, origin, path, pick_csv, prefers_reduced_motion, push_path, random_hex, replace_path, set_title, sleep, today,
    window_width,
};

/// A fresh idempotency key for one user action.
pub fn new_idempotency_key() -> String {
    format!("{}-{}", now_millis(), random_hex(12))
}

/// "Nov 28, 2026 14:05" in the device's time zone, from an RFC 3339 UTC timestamp.
pub fn format_local(utc: &str) -> String {
    match DateTime::parse_from_rfc3339(utc) {
        Ok(dt) => {
            let (date, h, m) = imp::local_parts(dt.timestamp_millis());
            format!("{} {:02}:{:02}", date.format("%b %-d, %Y"), h, m)
        }
        Err(_) => utc.to_string(),
    }
}

pub fn long_date(date: NaiveDate) -> String {
    date.format("%a, %b %-d, %Y").to_string()
}

pub fn short_date(date: NaiveDate) -> String {
    date.format("%b %-d, %Y").to_string()
}

pub fn month_year(date: NaiveDate) -> String {
    format!("{} {}", shared::modules::calendar::MONTH_NAMES[date.month0() as usize], date.year())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_format_and_dates() {
        assert_eq!(format_local("2026-11-28T14:05:09Z"), "Nov 28, 2026 14:05");
        assert_eq!(format_local("garbage"), "garbage");
        let d = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        assert_eq!((long_date(d).as_str(), short_date(d).as_str(), month_year(d).as_str()), ("Sat, Nov 28, 2026", "Nov 28, 2026", "November 2026"));
    }

    #[test]
    fn idempotency_keys_are_long_enough() {
        assert!(new_idempotency_key().len() >= 20);
    }
}
