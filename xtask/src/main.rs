//! Kasane のビルド補助。
//!
//! - `cargo xtask gen-kbd`: 配列表からレイアウト DLL のデータ表と代替文字の一覧を生成する
//! - `cargo xtask build-kbd`: レイアウト DLL をビルドする

use anyhow::{Result, bail};

fn main() -> Result<()> {
    let task = std::env::args().nth(1);
    match task.as_deref() {
        Some("gen-kbd") => bail!("gen-kbd はまだ実装されていません（tasks.md T031）"),
        Some("build-kbd") => bail!("build-kbd はまだ実装されていません（tasks.md T033）"),
        _ => {
            eprintln!("使い方: cargo xtask <gen-kbd | build-kbd>");
            std::process::exit(2);
        }
    }
}
