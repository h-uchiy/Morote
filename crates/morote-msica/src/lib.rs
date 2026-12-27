//! Morote のインストーラ（MSI）のカスタムアクション（specs/005-installer/plan.md の表）。
//!
//! 判断はすべて純粋な関数にし（このクレートの `data`・`plan`、`morote` の `layout_install`・`autostart`）、
//! DLL の入口（`actions`）は MSI の API とのやりとり（`msi`）だけにする。

#[cfg(windows)]
mod actions;
pub mod data;
#[cfg(windows)]
mod msi;
pub mod plan;
pub mod stop;
