//! Public static files and opt-in client-side navigation fallback.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

type Reply = (u16, Vec<u8>, Option<String>, Option<String>, &'static str);

#[derive(Clone)]
pub(super) struct StaticFiles {
    root: PathBuf,
    fallback: Option<String>,
}

fn error(status: u16) -> Reply {
    let status = if status == 403 { 404 } else { status };
    let message = match status {
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    (
        status,
        message.as_bytes().to_vec(),
        None,
        None,
        "text/plain; charset=utf-8",
    )
}

// Reject hidden files, traversal, Windows separators and drive/stream syntax on
// every platform. The public directory must not be writable by untrusted users.
fn safe_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(['\\', '\0', ':'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'))
}

fn decode(url: &str) -> Result<String, u16> {
    let mut bytes = url.split('?').next().unwrap_or(url).bytes();
    let mut decoded = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = bytes
                .next()
                .and_then(|b| (b as char).to_digit(16))
                .ok_or(400u16)?;
            let low = bytes
                .next()
                .and_then(|b| (b as char).to_digit(16))
                .ok_or(400u16)?;
            decoded.push((high * 16 + low) as u8);
        } else {
            decoded.push(byte);
        }
    }
    String::from_utf8(decoded).map_err(|_| 400)
}

impl StaticFiles {
    pub(super) fn new(directory: &str, fallback: Option<&str>) -> io::Result<Self> {
        let root = fs::canonicalize(directory)?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "static root must be a directory",
            ));
        }
        let files = Self {
            root,
            fallback: fallback.map(str::to_owned),
        };
        if let Some(path) = fallback {
            if !safe_relative(path) || !path.ends_with(".html") {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "fallback must be a relative public .html file",
                ));
            }
            files.read(path).map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "fallback must be an existing readable public file",
                )
            })?;
        }
        Ok(files)
    }

    // Only regular files are served: never follow symlinks or open devices/FIFOs.
    fn read(&self, relative: &str) -> Result<Vec<u8>, u16> {
        let mut path = self.root.clone();
        for part in relative.split('/') {
            path.push(part);
            let metadata = fs::symlink_metadata(&path).map_err(io_status)?;
            if metadata.file_type().is_symlink() || (!metadata.is_dir() && !metadata.is_file()) {
                return Err(403);
            }
        }
        if !fs::metadata(&path).map_err(io_status)?.is_file() {
            return Err(403);
        }
        fs::read(path).map_err(io_status)
    }

    pub(super) fn serve(&self, url: &str) -> Reply {
        let path = match decode(url) {
            Ok(path) => path,
            Err(status) => return error(status),
        };
        let Some(relative) = path.strip_prefix('/') else {
            return error(404);
        };
        // Reserve these namespaces even when the missing asset has no extension.
        let namespace = relative.split('/').next().unwrap_or("");
        if namespace == "api" {
            return error(404);
        }
        let relative = relative.strip_suffix('/').unwrap_or(relative);
        if !relative.is_empty() && !safe_relative(relative) {
            return error(404);
        }
        // Repeated slashes must not become an index request.
        if path.contains("//") {
            return error(404);
        }
        let file = if relative.is_empty() {
            "index.html"
        } else {
            relative
        };
        match self.read(file) {
            Ok(body) => (200, body, None, None, mime(file)),
            Err(404) => {
                let navigation = !matches!(namespace, "assets" | "static")
                    && Path::new(relative).extension().is_none();
                if navigation {
                    if let Some(fallback) = &self.fallback {
                        return match self.read(fallback) {
                            Ok(body) => (200, body, None, None, mime(fallback)),
                            Err(status) => error(status),
                        };
                    }
                }
                error(404)
            }
            Err(403) => error(404),
            Err(status) => error(status),
        }
    }
}

fn io_status(error: io::Error) -> u16 {
    match error.kind() {
        io::ErrorKind::NotFound
        | io::ErrorKind::NotADirectory
        | io::ErrorKind::PermissionDenied => 404,
        _ => 500,
    }
}

fn mime(path: &str) -> &'static str {
    match Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spa_navigation_assets_and_private_paths() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("index.html"), b"<h1>SPA</h1>").unwrap();
        fs::write(dir.path().join("icon.png"), [0, 255, 1]).unwrap();
        fs::write(dir.path().join(".secret"), b"private").unwrap();
        let files = StaticFiles::new(dir.path().to_str().unwrap(), Some("index.html")).unwrap();
        for path in ["/", "/dashboard", "/users/42?tab=profile", "/dashboard/"] {
            let reply = files.serve(path);
            assert_eq!(reply.0, 200, "{path}");
            assert_eq!(reply.1, b"<h1>SPA</h1>");
            assert_eq!(reply.4, "text/html; charset=utf-8");
        }
        let image = files.serve("/icon.png?v=1");
        assert_eq!(image.1, [0, 255, 1]);
        assert_eq!(image.4, "image/png");
        for path in [
            "/api",
            "/api/unknown",
            "/%61pi/unknown",
            "/assets/missing",
            "/static/missing",
            "/missing.js",
            "/.secret",
            "/%2e%2e/secret",
            "/a%5cb",
            "/%00",
            "//",
            "/a//b",
            "/C:/secret",
        ] {
            assert_eq!(files.serve(path).0, 404, "{path}");
        }
        assert_eq!(files.serve("/bad%xx").0, 400);
        assert_eq!(files.serve("/%ff").0, 400);
        let plain = StaticFiles::new(dir.path().to_str().unwrap(), None).unwrap();
        assert_eq!(plain.serve("/dashboard").0, 404);
        assert_eq!(plain.serve("/").0, 200);
        for fallback in ["missing.html", "../index.html", "/index.html", ".secret"] {
            assert!(StaticFiles::new(dir.path().to_str().unwrap(), Some(fallback)).is_err());
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_expose_files_or_supply_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.html"), b"private").unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("linked")).unwrap();
        fs::write(dir.path().join("index.html"), b"SPA").unwrap();
        let files = StaticFiles::new(dir.path().to_str().unwrap(), Some("index.html")).unwrap();
        assert_eq!(files.serve("/linked/secret.html").0, 404);
        assert_eq!(files.serve("/linked/dashboard").0, 404);
        assert!(
            StaticFiles::new(dir.path().to_str().unwrap(), Some("linked/secret.html")).is_err()
        );
    }
}
