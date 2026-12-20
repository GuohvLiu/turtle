//! 全局热键与托盘菜单里显示的加速键。
//!
//! 主修饰键按系统分：macOS 用 Command，Windows 与 Linux 用 Ctrl。
//! 都写成常量而不是运行时拼字符串——注册全局热键和托盘菜单用的是同一份，
//! 写一处改一处，不会出现菜单上标 Ctrl、实际注册的是 Cmd 这种事。

#[cfg(target_os = "macos")]
pub const REGION: &str = "Cmd+Shift+A";
#[cfg(not(target_os = "macos"))]
pub const REGION: &str = "Ctrl+Shift+A";

#[cfg(target_os = "macos")]
pub const WINDOW: &str = "Cmd+Shift+W";
#[cfg(not(target_os = "macos"))]
pub const WINDOW: &str = "Ctrl+Shift+W";

/// 整屏截图不带修饰键，各系统一样。
pub const FULL: &str = "F1";

#[cfg(target_os = "macos")]
pub const SCROLL: &str = "Cmd+Shift+S";
#[cfg(not(target_os = "macos"))]
pub const SCROLL: &str = "Ctrl+Shift+S";

#[cfg(target_os = "macos")]
pub const RECORD: &str = "Cmd+Shift+R";
#[cfg(not(target_os = "macos"))]
pub const RECORD: &str = "Ctrl+Shift+R";

#[cfg(target_os = "macos")]
pub const PIN: &str = "Cmd+D";
#[cfg(not(target_os = "macos"))]
pub const PIN: &str = "Ctrl+D";

#[cfg(target_os = "macos")]
pub const ALBUM: &str = "Cmd+L";
#[cfg(not(target_os = "macos"))]
pub const ALBUM: &str = "Ctrl+L";
