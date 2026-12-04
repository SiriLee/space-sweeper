//! Space Sweeper core.
//!
//! Layering: this crate knows the rule catalogue and the filesystem. It does
//! not know Tauri, the webview, or the UI language. Every destructive operation
//! takes a rule id from the catalogue and re-resolves its paths internally.

pub mod clean;
pub mod engine;
pub mod error;
pub mod glob;
pub mod model;
pub mod platform;
pub mod recycle;
pub mod resolve;
pub mod rules;
pub mod scan;
pub(crate) mod util;

pub use engine::Engine;
pub use error::{AppError, AppResult};
pub use model::*;
#[cfg(not(windows))]
pub use platform::UnixPlatform;
#[cfg(windows)]
pub use platform::WindowsPlatform;
pub use platform::{default_platform, parse_library_folders_vdf, Platform, TestingPlatform};
pub use rules::{Rule, RuleSet};
