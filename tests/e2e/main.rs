//! Real Chromium, real gateway, real WASM bundles. Keyboard-first (the UI is a canvas), direct URLs,
//! and the browser's own `fetch` (real cookies) to check what the server really holds.

#[path = "support.rs"]
mod support;

use backend::services::{account, records, users};
use serde_json::{json, Value};
use shared::auth::SetupRequest;
use shared::modules::prayers::PrayerInput;
use shared::modules::users::{NewUser, Role};
use support::*;

fn day(date: &str, flags: [bool; 5]) -> PrayerInput {
    PrayerInput { date: date.parse().unwrap(), fajr: flags[0], dhuhr: flags[1], asr: flags[2], maghrib: flags[3], isha: flags[4], notes: None }
}

fn world(width: u32, height: u32) -> World {
    World::start(width, height)
}

fn admin(w: &World, name: &str) -> auth::Actor {
    w.rt.block_on(async {
        let s = account::setup(&w.app, SetupRequest { username: name.into(), password: PASSWORD.into() }, None).await.unwrap();
        account::actor_for_user(&w.app, s.info.user.id, "e2e").await.unwrap()
    })
}

/// Sign in with the keyboard only: the username field is focused at start, Tab moves on, Enter submits.
fn sign_in(w: &World, user: &str, password: &str) {
    w.open("/");
    w.type_text(user);
    w.press("Tab");
    w.type_text(password);
    w.press("Enter");
}

fn signed_in(w: &World) -> bool {
    w.fetch("/api/v1/session").0 == 200
}

fn session_csrf(w: &World) -> String {
    let (_, body) = w.fetch("/api/v1/session");
    serde_json::from_str::<Value>(&body).unwrap()["csrf_token"].as_str().unwrap().to_string()
}

/// POST JSON from inside the page (real cookies); returns (status, parsed body).
fn post(w: &World, path: &str, body: Value) -> (u16, Value) {
    let csrf = session_csrf(w);
    // a `null` body means "no body at all" (routes such as logout declare that they take none)
    let init = if body.is_null() {
        format!("{{method:'POST', headers:{{'x-csrf-token':'{csrf}'}}}}")
    } else {
        format!("{{method:'POST', headers:{{'content-type':'application/json','x-csrf-token':'{csrf}'}}, body: JSON.stringify({body})}}")
    };
    let js = format!("fetch('{path}', {init}).then(async r => JSON.stringify([r.status, await r.text()]))");
    let v = w.js(&js);
    let (status, text): (u16, String) = serde_json::from_str(v.as_str().unwrap()).unwrap();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

#[test]
fn first_run_set_up_creates_the_administrator_with_the_keyboard() {
    let w = world(1280, 900);
    w.open("/");
    assert!(!w.shot().has_sidebar(), "the public bundle has no sidebar");
    assert_eq!(w.fetch("/api/v1/session").0, 401);
    // fresh installation: username, password, confirm, Enter
    w.type_text("ayesha");
    w.press("Tab");
    w.type_text(PASSWORD);
    w.press("Tab");
    w.type_text(PASSWORD);
    w.press("Enter");
    wait_until("the signed-in app", 25, || signed_in(&w));
    w.settle(5000);
    assert!(w.shot().has_sidebar(), "after set-up the signed-in bundle shows the sidebar");
    let (_, body) = w.fetch("/api/v1/session");
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["user"]["role"], "admin");
    w.save_shot("e2e-setup-dashboard");
}

#[test]
fn wrong_password_is_refused_then_the_right_one_signs_in_and_sign_out_works() {
    let w = world(1280, 900);
    admin(&w, "sara");
    sign_in(&w, "sara", "definitely-not-the-password");
    w.settle(2500);
    assert!(!signed_in(&w), "a wrong password does not sign in");
    let wrong = w.shot();
    assert!(wrong.count_near((0xA8, 0x32, 0x32), 40, 400, 330, 900, 420) > 100, "the error message (red icon and words) is on screen");
    w.save_shot("e2e-wrong-password");
    // the form is still usable: clear the username field and try again
    for _ in 0..30 {
        w.press("Backspace");
    }
    w.type_text("sara");
    w.press("Tab");
    w.type_text(PASSWORD);
    w.press("Enter");
    wait_until("the signed-in app", 25, || signed_in(&w));
    w.settle(5000);
    assert!(w.shot().has_sidebar());
    // sign out through the API the app uses, then the next page load shows the public bundle again
    let (status, _) = post(&w, "/api/v1/auth/logout", json!(null));
    assert_eq!(status, 204);
    w.open("/");
    assert!(!w.shot().has_sidebar() && !signed_in(&w));
}

#[test]
fn every_screen_opens_by_its_url_and_draws_the_shell() {
    let w = world(1280, 900);
    admin(&w, "sara");
    sign_in(&w, "sara", PASSWORD);
    wait_until("the signed-in app", 25, || signed_in(&w));
    for path in [
        "/",
        "/daily",
        "/daily/new",
        "/sadaqah",
        "/transfer",
        "/settings",
        "/profile",
        "/admin/people",
        "/admin/roles",
        "/admin/security",
        "/admin/change-log",
        "/admin/audit-log",
        "/admin/backups",
    ] {
        w.open(path);
        w.settle(1500);
        let shot = w.shot();
        assert!(shot.has_sidebar(), "{path} shows the shell");
        assert!(!shot.is_blank(), "{path} is not blank");
        let overflow = w.js("document.documentElement.scrollWidth <= window.innerWidth + 1");
        assert_eq!(overflow, Value::Bool(true), "{path} does not scroll the page sideways");
    }
}

#[test]
fn a_member_gets_no_admin_screens_and_the_server_refuses_them_too() {
    let w = world(1280, 900);
    let adm = admin(&w, "root");
    w.rt.block_on(users::create(&w.app, &adm, NewUser { username: "omar".into(), password: PASSWORD.into(), role: Role::Member })).unwrap();
    sign_in(&w, "omar", PASSWORD);
    wait_until("the signed-in app", 25, || signed_in(&w));
    w.open("/admin/people");
    w.settle(1500);
    w.save_shot("e2e-member-admin-url");
    assert!(w.shot().has_sidebar());
    assert_eq!(w.fetch("/api/v1/users/1").0, 403, "the server refuses what the menu hides");
    assert_eq!(w.fetch("/api/v1/backups").0, 403);
    let (status, _) = post(&w, "/api/v1/query/audit_log", json!({}));
    assert_eq!(status, 403);
    let (status, body) = post(&w, "/api/v1/query/prayers", json!({}));
    assert_eq!((status, body["total"].as_i64()), (200, Some(0)));
}

/// Positions in the 1280 x 1500 window (read from a screenshot; update them if the form layout changes).
const MARK_ALL: (f64, f64) = (333.0, 771.0);
const CLEAR_ALL: (f64, f64) = (429.0, 771.0);
const SAVE: (f64, f64) = (514.0, 936.0);

fn rows(w: &World) -> Vec<Value> {
    let (status, body) = post(w, "/api/v1/query/prayers", json!({}));
    assert_eq!(status, 200);
    body["rows"].as_array().cloned().unwrap_or_default()
}

#[test]
fn add_a_day_in_the_browser_see_it_saved_then_change_it() {
    // a tall window so the whole form is on screen without scrolling
    let w = world(1280, 1500);
    admin(&w, "sara");
    sign_in(&w, "sara", PASSWORD);
    wait_until("the signed-in app", 25, || signed_in(&w));
    w.open("/daily/new");
    w.settle(1500);
    assert!(rows(&w).is_empty());
    w.click(MARK_ALL.0, MARK_ALL.1);
    w.save_shot("e2e-add-day-marked");
    w.click(SAVE.0, SAVE.1);
    wait_until("the day to be saved", 20, || rows(&w).len() == 1);
    let saved = rows(&w);
    assert_eq!((saved[0]["completed"].as_i64(), saved[0]["row_version"].as_i64()), (Some(5), Some(1)), "five prayers saved by the browser");
    // the app returned to the daily records; open the same day again, it loads what is stored
    w.open("/daily/new");
    w.settle(1500);
    w.save_shot("e2e-edit-day-loaded");
    w.click(CLEAR_ALL.0, CLEAR_ALL.1);
    w.save_shot("e2e-edit-day-cleared");
    w.click(SAVE.0, SAVE.1);
    w.settle(1500);
    w.save_shot("e2e-edit-day-after-save");
    wait_until("the change to be saved", 20, || rows(&w).first().and_then(|r| r["completed"].as_i64()) == Some(0));
    let changed = rows(&w);
    assert_eq!((changed.len(), changed[0]["row_version"].as_i64()), (1, Some(2)), "an update, not a second record; the version moved on");
    // the change log shows who changed what
    let (status, log) = post(&w, "/api/v1/query/change_log", json!({}));
    assert_eq!(status, 200);
    assert!(log["total"].as_i64().unwrap() >= 7, "creation and the change are in the change log");
}

#[test]
fn an_expired_session_sends_the_next_page_load_back_to_sign_in() {
    let w = world(1280, 900);
    let adm = admin(&w, "sara");
    w.rt.block_on(records::create_prayer(&w.app, &adm, day("2026-11-20", [true; 5]), None)).unwrap();
    sign_in(&w, "sara", PASSWORD);
    wait_until("the signed-in app", 25, || signed_in(&w));
    w.advance_clock(21 * 60);
    assert_eq!(w.fetch("/api/v1/session").0, 401, "20 minutes idle ends the session on the server");
    w.open("/daily");
    assert!(!w.shot().has_sidebar(), "the gateway hands out the public bundle again");
}

#[test]
fn the_public_bundle_fits_every_window_size() {
    let w = world(1280, 900);
    for (width, height) in [(320, 640), (390, 844), (768, 1024), (1280, 900), (1920, 1080), (2560, 1440)] {
        w.resize(width, height);
        // a different address each time, so every size is a fresh page load
        w.open(&format!("/?size={width}x{height}"));
        let shot = w.shot();
        assert!(!shot.is_blank(), "{width}x{height} draws something");
        assert_eq!(w.js("document.documentElement.scrollWidth <= window.innerWidth + 1"), Value::Bool(true), "{width}x{height} has no sideways scrolling");
        w.save_shot(&format!("e2e-public-{width}x{height}"));
    }
}

#[test]
fn the_signed_in_app_fits_phone_tablet_and_large_screens() {
    let w = world(1280, 900);
    admin(&w, "sara");
    sign_in(&w, "sara", PASSWORD);
    wait_until("the signed-in app", 25, || signed_in(&w));
    for (width, height) in [(320, 640), (390, 844), (768, 1024), (1920, 1080), (2560, 1440)] {
        w.resize(width, height);
        for path in ["/", "/daily", "/admin/people"] {
            w.open(path);
            w.settle(1200);
            assert!(!w.shot().is_blank(), "{path} at {width}x{height}");
            assert_eq!(w.js("document.documentElement.scrollWidth <= window.innerWidth + 1"), Value::Bool(true), "{path} at {width}x{height} scrolls sideways");
        }
        w.save_shot(&format!("e2e-app-{width}x{height}"));
    }
}

#[test]
fn legal_pages_are_reachable_without_signing_in() {
    let w = world(1280, 900);
    for path in ["/legal/privacy", "/legal/terms", "/legal/cookies"] {
        w.open(path);
        assert!(!w.shot().is_blank() && !w.shot().has_sidebar(), "{path}");
    }
    w.save_shot("e2e-legal");
}
