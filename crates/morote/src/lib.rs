//! Morote の常駐部の共通の処理（specs/002-tray-resident/research.md R-01）。
//!
//! CLI の `morote.exe`（src/main.rs）と、通知領域のアイコンで常駐する `morotew.exe`（src/bin/morotew.rs）が、
//! どちらもこのライブラリを組み込む。違うのは入口（引数の扱い、案内の出し方）だけ。Windows 専用。

pub mod autostart;
#[cfg(windows)]
pub mod backend;
#[cfg(windows)]
mod event_loop;
#[cfg(windows)]
pub mod hook;
#[cfg(windows)]
pub mod instance;
#[cfg(windows)]
pub mod interception;
#[cfg(windows)]
pub mod layout_install;
#[cfg(windows)]
pub mod logging;
#[cfg(windows)]
pub mod resident;
#[cfg(windows)]
pub mod tray;
#[cfg(windows)]
pub mod watcher;
