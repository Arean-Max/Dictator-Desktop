pub mod config;
pub mod error;
pub mod paths;
pub mod theme;

pub use config::{AgentLane, HarnessConfig, SandboxMode, ThemeMode, UiLanguage};
pub use error::CoreError;
pub use paths::AppPaths;
pub use theme::{AccentColors, LayoutMetrics, MonoPalette, Rgb};
