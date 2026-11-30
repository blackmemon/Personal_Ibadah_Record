use rand::RngCore;

use crate::tokens::encode;

pub const CSRF_COOKIE: &str = "ibadah_csrf";

pub fn new_csrf_token() -> String {
    let mut buf = [0u8; 24];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    encode(&buf)
}

/// Constant-time comparison for tokens.
pub fn same_token(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() || a.is_empty() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// `Set-Cookie` value for the pre-login (double-submit) CSRF token.
pub fn csrf_cookie(token: &str, secure: bool) -> String {
    let mut c = format!("{CSRF_COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=3600");
    if secure {
        c.push_str("; Secure");
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparison() {
        assert!(same_token("abc", "abc"));
        assert!(!same_token("abc", "abd"));
        assert!(!same_token("abc", "abcd"));
        assert!(!same_token("", ""));
        assert_ne!(new_csrf_token(), new_csrf_token());
    }

    #[test]
    fn cookie_flags() {
        assert!(csrf_cookie("t", true).contains("; Secure"));
        assert!(csrf_cookie("t", false).contains("HttpOnly; SameSite=Strict"));
    }
}
