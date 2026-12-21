//! `morotew.exe`: 通知領域のアイコンで常駐する入口（specs/002-tray-resident/contracts/tray.md）。
//!
//! コンソールを持たない（`windows_subsystem = "windows"`）。エクスプローラーから起動しても、コンソールのウィンドウは出ない。
//! 引数は取らない（research.md R-12）。処理の本体はライブラリ（src/lib.rs）にあり、CLI の `morote.exe` と共有する。
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    morote::tray::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("morotew は Windows 専用です");
    std::process::exit(1);
}
