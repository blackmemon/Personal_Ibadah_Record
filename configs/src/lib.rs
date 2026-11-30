//! One typed `Settings` struct, loaded from environment variables, validated at start.
//! Secrets come from the environment (or a secret manager), never from files in the repository.

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Development,
    Staging,
    Production,
}

impl Environment {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "development" | "dev" => Some(Self::Development),
            "staging" => Some(Self::Staging),
            "production" | "prod" => Some(Self::Production),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Invalid(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Invalid(m) => write!(f, "invalid configuration: {m}"),
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Clone, Debug)]
pub struct Settings {
    pub environment: Environment,
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    /// Folder with `public/` and `protected/` build outputs (see scripts/build_wasm.sh).
    pub dist_dir: PathBuf,
    /// `__Host-` cookie prefix and the `Secure` flag.
    pub secure_cookies: bool,
    pub idle_timeout_secs: u64,
    /// Fixed by the standard: 24 hours. Not editable in the admin panel.
    pub session_max_secs: u64,
    pub max_login_failures: u32,
    pub lockout_secs: u64,
    pub max_body_bytes: usize,
    pub max_json_bytes: usize,
    /// How long one request may take before the gateway gives up.
    pub request_timeout_secs: u64,
    /// Run the daily automatic backup inside the gateway process (the worker does it when it runs).
    pub embedded_worker: bool,
}

impl Settings {
    pub const DB_FILE: &'static str = "personal_ibadah_record.db";

    pub fn new(data_dir: PathBuf, dist_dir: PathBuf) -> Self {
        Self {
            environment: Environment::Development,
            bind: "127.0.0.1:8080".parse().expect("valid default address"),
            data_dir,
            dist_dir,
            secure_cookies: false,
            idle_timeout_secs: 20 * 60,
            session_max_secs: 24 * 60 * 60,
            max_login_failures: 5,
            lockout_secs: 15 * 60,
            max_body_bytes: 3 * 1024 * 1024,
            max_json_bytes: 64 * 1024,
            request_timeout_secs: 30,
            embedded_worker: true,
        }
    }

    pub fn from_env() -> Result<Self, ConfigError> {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        let mut s = Settings::new(
            var("IBADAH_DATA_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("data")),
            var("IBADAH_DIST_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("dist")),
        );
        if let Some(e) = var("IBADAH_ENV") {
            s.environment =
                Environment::parse(&e).ok_or_else(|| ConfigError::Invalid(format!("IBADAH_ENV must be development, staging or production, not {e}")))?;
        }
        if let Some(b) = var("IBADAH_BIND") {
            s.bind = b.parse().map_err(|_| ConfigError::Invalid(format!("IBADAH_BIND is not a valid address: {b}")))?;
        }
        s.secure_cookies = match var("IBADAH_SECURE_COOKIES") {
            Some(v) => matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes"),
            None => s.environment == Environment::Production,
        };
        if let Some(v) = var("IBADAH_EMBEDDED_WORKER") {
            s.embedded_worker = matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes");
        }
        s.validate()?;
        Ok(s)
    }

    /// The process refuses to start on invalid configuration.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.session_max_secs != 24 * 60 * 60 {
            return Err(ConfigError::Invalid("the session hard limit is fixed at 24 hours".into()));
        }
        if !(60..=self.session_max_secs).contains(&self.idle_timeout_secs) {
            return Err(ConfigError::Invalid("idle timeout must be between 1 minute and 24 hours".into()));
        }
        if self.environment == Environment::Production && !self.secure_cookies {
            return Err(ConfigError::Invalid("production needs secure cookies (HTTPS)".into()));
        }
        if self.max_login_failures == 0 || self.max_json_bytes > self.max_body_bytes {
            return Err(ConfigError::Invalid("login failure limit or body limits are not sensible".into()));
        }
        Ok(())
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join(Self::DB_FILE)
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    pub fn public_dir(&self) -> PathBuf {
        self.dist_dir.join("public")
    }

    pub fn protected_dir(&self) -> PathBuf {
        self.dist_dir.join("protected")
    }

    /// Name of the session cookie. `__Host-` needs `Secure`, so it is only used with secure cookies.
    pub fn cookie_name(&self) -> &'static str {
        if self.secure_cookies {
            "__Host-ibadah_session"
        } else {
            "ibadah_session"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Settings {
        Settings::new("d".into(), "w".into())
    }

    #[test]
    fn defaults_follow_the_standard() {
        let s = base();
        assert_eq!(s.session_max_secs, 86_400);
        assert_eq!(s.idle_timeout_secs, 1_200);
        assert!(s.validate().is_ok());
        assert_eq!(s.cookie_name(), "ibadah_session");
    }

    #[test]
    fn invalid_settings_are_refused() {
        let mut s = base();
        s.session_max_secs = 3_600;
        assert!(s.validate().is_err());
        let mut s = base();
        s.idle_timeout_secs = 5;
        assert!(s.validate().is_err());
        let mut s = base();
        s.environment = Environment::Production;
        assert!(s.validate().is_err());
        s.secure_cookies = true;
        assert!(s.validate().is_ok());
        assert_eq!(s.cookie_name(), "__Host-ibadah_session");
    }

    #[test]
    fn environment_names() {
        assert_eq!(Environment::parse("PROD"), Some(Environment::Production));
        assert_eq!(Environment::parse("x"), None);
    }
}
