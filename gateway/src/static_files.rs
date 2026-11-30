//! Serves the generated loader and the WASM bundles.
//! `dist/public/` is for everybody; `dist/protected/` (the signed-in bundle) only after sign-in.
//! Precompressed `.br` files are used when the browser accepts Brotli.

use std::path::{Component, Path, PathBuf};

use hyper::StatusCode;

use crate::http::{percent_decode, Req, Resp};
use crate::problem;

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "json" => "application/json",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Map a URL path to a file inside `root`. Anything that could leave `root` is refused.
pub fn resolve(root: &Path, relative_url_path: &str) -> Option<PathBuf> {
    let decoded = percent_decode(relative_url_path, false)?;
    if decoded.contains('\0') || decoded.contains('\\') {
        return None;
    }
    let relative = decoded.trim_start_matches('/');
    if relative.is_empty() {
        return None;
    }
    let mut out = root.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(part) => out.push(part),
            _ => return None,
        }
    }
    Some(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The tiny generated loader page: always revalidated.
    Loader,
    /// Hashed file names: cached for a year.
    Asset { protected: bool },
}

pub async fn serve_file(req: &Req, path: PathBuf, kind: Kind, request_id: &str) -> Resp {
    if !path.is_file() {
        return problem::not_found(request_id);
    }
    let accepts_br = req.header("accept-encoding").is_some_and(|v| v.split(',').any(|e| e.trim().starts_with("br")));
    let mut file = path.clone();
    let mut compressed = false;
    if accepts_br {
        let mut os = path.clone().into_os_string();
        os.push(".br");
        let br = PathBuf::from(os);
        if br.is_file() {
            file = br;
            compressed = true;
        }
    }
    let Ok(bytes) = tokio::fs::read(&file).await else {
        return problem::not_found(request_id);
    };
    let mut resp = Resp::bytes(StatusCode::OK, content_type(&path), bytes.into());
    if compressed {
        resp.set("content-encoding", "br");
    }
    resp.set("vary", "accept-encoding");
    resp.set(
        "cache-control",
        match kind {
            Kind::Loader => "no-cache",
            Kind::Asset { protected: false } => "public, max-age=31536000, immutable",
            Kind::Asset { protected: true } => "private, max-age=31536000, immutable",
        },
    );
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_blocks_traversal() {
        let root = Path::new("/srv/dist");
        assert_eq!(resolve(root, "app.js").unwrap(), root.join("app.js"));
        assert_eq!(resolve(root, "a/b.wasm").unwrap(), root.join("a/b.wasm"));
        for bad in ["../etc/passwd", "a/../../etc/passwd", "%2e%2e/etc/passwd", "..%2fetc/passwd", "a\\..\\b", "a%00b", "/", ""] {
            assert!(resolve(root, bad).is_none_or(|p| p.starts_with(root) && !p.to_string_lossy().contains("..")), "{bad}");
        }
        assert!(resolve(root, "../x").is_none());
        assert!(resolve(root, "%2e%2e/x").is_none());
    }

    #[test]
    fn mime_types() {
        assert_eq!(content_type(Path::new("a.wasm")), "application/wasm");
        assert_eq!(content_type(Path::new("a.js")), "text/javascript; charset=utf-8");
        assert_eq!(content_type(Path::new("a.html")), "text/html; charset=utf-8");
    }
}
