//! Shared helpers (included with `#[path]`). Real Turso/libSQL file, real services, no mocks.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use auth::Actor;
use backend::services::{account, users};
use backend::App;
use chrono::NaiveDate;
use configs::Settings;
use shared::auth::SetupRequest;
use shared::modules::prayers::PrayerInput;
use shared::modules::users::{NewUser, Role};

pub struct Env {
    pub app: Arc<App>,
    dir: PathBuf,
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub const PASSWORD: &str = "correct horse battery";

pub async fn env() -> Env {
    let dir = std::env::temp_dir().join(format!(
        "ibadah-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    let settings = Settings::new(dir.join("data"), dir.join("dist"));
    Env { app: App::open(settings).await.expect("app opens"), dir }
}

pub fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// First account (administrator) through the real set-up use case.
pub async fn admin(env: &Env, name: &str) -> Actor {
    let started = account::setup(&env.app, SetupRequest { username: name.into(), password: PASSWORD.into() }, None).await.expect("setup");
    account::actor_for_user(&env.app, started.info.user.id, "test").await.unwrap()
}

pub async fn member(env: &Env, admin: &Actor, name: &str) -> Actor {
    let u = users::create(&env.app, admin, NewUser { username: name.into(), password: PASSWORD.into(), role: Role::Member }).await.expect("create member");
    account::actor_for_user(&env.app, u.id, "test").await.unwrap()
}

pub fn day(d: NaiveDate, flags: [bool; 5]) -> PrayerInput {
    PrayerInput { date: d, fajr: flags[0], dhuhr: flags[1], asr: flags[2], maghrib: flags[3], isha: flags[4], notes: None }
}

pub async fn add_day(env: &Env, who: &Actor, d: NaiveDate, flags: [bool; 5]) -> shared::modules::prayers::PrayerRecord {
    backend::services::records::create_prayer(&env.app, who, day(d, flags), None).await.expect("create day")
}
