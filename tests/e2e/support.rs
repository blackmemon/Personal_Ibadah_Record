#![allow(dead_code)]
//! Browser harness: the real gateway (temporary database), the packaged WASM bundles in `dist/`, a real Chromium.
//! The UI is drawn on a canvas, so tests use the keyboard (Tab order, typing, Enter), direct URLs, and mouse clicks
//! at positions of a fixed window; results are checked through the browser's own `fetch` (the real cookies) and screenshot pixels.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use backend::App;
use configs::Settings;
use headless_chrome::browser::tab::point::Point;
use headless_chrome::protocol::cdp::Emulation::SetDeviceMetricsOverride;
use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;
use headless_chrome::{Browser, LaunchOptions, Tab};

pub const PASSWORD: &str = "correct-horse-battery";

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().expect("root")
}

fn chrome() -> PathBuf {
    if let Ok(p) = std::env::var("IBADAH_CHROME") {
        return p.into();
    }
    for e in std::fs::read_dir("/opt/pw-browsers").into_iter().flatten().flatten() {
        let c = e.path().join("chrome-linux64/chrome");
        if e.file_name().to_string_lossy().starts_with("chromium-") && c.is_file() {
            return c;
        }
    }
    panic!("No Chromium found. Set IBADAH_CHROME=/path/to/chrome");
}

pub struct World {
    pub rt: tokio::runtime::Runtime,
    pub server: Option<gateway::RunningServer>,
    pub app: Arc<App>,
    pub base: String,
    pub browser: Browser,
    pub tab: Arc<Tab>,
    dir: PathBuf,
}

impl World {
    pub fn start(width: u32, height: u32) -> World {
        let dist = root().join("dist");
        assert!(dist.join("public/index.html").is_file() && dist.join("protected/index.html").is_file(), "dist/ is missing: run ./scripts/build_wasm.sh");
        let dir = std::env::temp_dir().join(format!(
            "ibadah-e2e-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let mut settings = Settings::new(dir.join("data"), dist);
        settings.bind = "127.0.0.1:0".parse().unwrap();
        settings.embedded_worker = false;
        let app = rt.block_on(App::open(settings)).expect("app");
        let server = rt.block_on(gateway::start(app.clone())).expect("server");
        let base = format!("http://{}", server.addr);
        let browser = Browser::new(
            LaunchOptions::default_builder()
                .path(Some(chrome()))
                .headless(true)
                .sandbox(false)
                .window_size(Some((width, height)))
                .idle_browser_timeout(Duration::from_secs(600))
                .build()
                .unwrap(),
        )
        .expect("Chromium starts");
        let tab = browser.new_tab().unwrap();
        // the unoptimised debug bundles draw large windows slowly
        tab.set_default_timeout(Duration::from_secs(120));
        let w = World { rt, server: Some(server), app, base, browser, tab, dir };
        w.resize(width, height);
        w
    }

    pub fn resize(&self, width: u32, height: u32) {
        self.tab
            .call_method(SetDeviceMetricsOverride {
                width,
                height,
                device_scale_factor: 1.0,
                mobile: false,
                scale: None,
                screen_width: None,
                screen_height: None,
                position_x: None,
                position_y: None,
                dont_set_visible_size: None,
                screen_orientation: None,
                viewport: None,
                display_feature: None,
                device_posture: None,
            })
            .expect("window size");
    }

    pub fn open(&self, path: &str) {
        let url = format!("{}{}", self.base, path);
        // loading the very same address again fires no navigation event, so reload it instead
        if self.tab.get_url() == url {
            self.tab.reload(true, None).expect("reload");
        } else {
            self.tab.navigate_to(&url).expect("navigate");
        }
        self.tab.wait_until_navigated().expect("loaded");
        self.settle(4500);
    }

    pub fn click(&self, x: f64, y: f64) {
        self.tab.click_point(Point { x, y }).expect("click");
        self.settle(400);
    }

    pub fn type_text(&self, text: &str) {
        self.tab.type_str(text).expect("type");
        self.settle(250);
    }

    pub fn press(&self, key: &str) {
        self.tab.press_key(key).expect("key");
        self.settle(300);
    }

    pub fn settle(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    /// Run JavaScript in the page (the browser's real cookies and origin).
    pub fn js(&self, expression: &str) -> serde_json::Value {
        // the app reloads the page itself after sign-in; a call that races with that is simply repeated
        for _ in 0..10 {
            if let Ok(r) = self.tab.evaluate(expression, true) {
                return r.value.unwrap_or(serde_json::Value::Null);
            }
            self.settle(1000);
        }
        panic!("the page never became ready for: {expression}");
    }

    /// `fetch(path)` from inside the page, answer as (status, body text).
    pub fn fetch(&self, path: &str) -> (u16, String) {
        let v = self.js(&format!("fetch('{path}').then(async r => JSON.stringify([r.status, await r.text()]))"));
        let pair: (u16, String) = serde_json::from_str(v.as_str().expect("string")).expect("pair");
        pair
    }

    pub fn shot(&self) -> Shot {
        let bytes = self.tab.capture_screenshot(CaptureScreenshotFormatOption::Png, None, None, true).expect("screenshot");
        Shot::decode(&bytes)
    }

    pub fn save_shot(&self, name: &str) {
        if let Ok(dir) = std::env::var("IBADAH_E2E_SHOTS") {
            let bytes = self.tab.capture_screenshot(CaptureScreenshotFormatOption::Png, None, None, true).expect("screenshot");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(PathBuf::from(dir).join(format!("{name}.png")), bytes);
        }
    }

    pub fn advance_clock(&self, secs: i64) {
        self.app.clock.advance(secs);
    }
}

impl Drop for World {
    fn drop(&mut self) {
        if let Some(s) = self.server.take() {
            self.rt.block_on(s.stop());
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub fn wait_until(what: &str, secs: u64, mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        if check() {
            return;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    panic!("Timed out waiting for: {what}");
}

pub struct Shot {
    pub width: u32,
    pub height: u32,
    channels: usize,
    data: Vec<u8>,
}

impl Shot {
    fn decode(bytes: &[u8]) -> Shot {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().expect("png");
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).expect("frame");
        let channels = match info.color_type {
            png::ColorType::Rgba => 4,
            png::ColorType::Rgb => 3,
            o => panic!("png colour {o:?}"),
        };
        buf.truncate(info.buffer_size());
        Shot { width: info.width, height: info.height, channels, data: buf }
    }

    pub fn px(&self, x: u32, y: u32) -> (u8, u8, u8) {
        let i = (y as usize * self.width as usize + x as usize) * self.channels;
        (self.data[i], self.data[i + 1], self.data[i + 2])
    }

    pub fn count_near(&self, c: (u8, u8, u8), tol: i32, x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
        let mut n = 0;
        for y in y0..y1.min(self.height) {
            for x in x0..x1.min(self.width) {
                let (r, g, b) = self.px(x, y);
                if (r as i32 - c.0 as i32).abs() <= tol && (g as i32 - c.1 as i32).abs() <= tol && (b as i32 - c.2 as i32).abs() <= tol {
                    n += 1;
                }
            }
        }
        n
    }

    /// The dark emerald sidebar is on screen (true only in the signed-in app at a wide size).
    pub fn has_sidebar(&self) -> bool {
        self.count_near((0x1F, 0x4D, 0x43), 30, 0, 100, 200.min(self.width), 300.min(self.height)) > 2000
    }

    pub fn is_blank(&self) -> bool {
        let first = self.px(2, 2);
        self.count_near(first, 2, 0, 0, self.width, self.height) > (self.width * self.height) as usize * 99 / 100
    }
}
