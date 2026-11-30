//! Personal Ibadah Record: the Iced web application (Rust compiled to WebAssembly).
pub mod app;
pub mod components;
pub mod layouts;
pub mod modules;
pub mod navigation;
pub mod services;
pub mod theme;
pub mod universal_query;

/// WebAssembly entry points. Exactly one bundle feature is enabled per build (`scripts/build_wasm.sh`):
/// the public bundle (sign-in, set-up, legal pages) or the signed-in bundle (the application).
#[cfg(all(target_arch = "wasm32", feature = "bundle-public"))]
mod wasm_public {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(start)]
    pub fn start() {
        console_error_panic_hook::set_once();
        if let Err(e) = crate::app::public::run() {
            web_sys::console::error_1(&format!("The app stopped: {e}").into());
        }
    }
}

#[cfg(all(target_arch = "wasm32", feature = "bundle-app"))]
mod wasm_app {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(start)]
    pub fn start() {
        console_error_panic_hook::set_once();
        if let Err(e) = crate::app::signed_in::run() {
            web_sys::console::error_1(&format!("The app stopped: {e}").into());
        }
    }
}
