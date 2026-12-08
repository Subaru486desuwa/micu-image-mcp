//! Helpers shared by the integration tests; each test crate uses a subset.
#![allow(dead_code)]

use std::path::Path;

use micu_devtools::{Result, stdio::Session};

/// The server binary under test.
pub fn binary() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_micu-image-mcp"))
}

/// Spawns the server over stdio in `root` with `env` and completes `initialize`.
pub fn start(root: &Path, env: &[(&str, &str)]) -> Result<Session> {
    let mut server = Session::new(binary(), root, env)?;
    server.initialize()?;
    Ok(server)
}

/// A path as UTF-8 text; test paths are always Unicode.
pub fn path_text(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}
