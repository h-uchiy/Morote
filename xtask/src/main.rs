//! Kasane のビルド補助。
//!
//! - `cargo xtask gen-kbd`: 配列表からレイアウト DLL のデータ表と代替文字の一覧を生成する（T031）
//! - `cargo xtask build-kbd`: 生成してから、レイアウト DLL をビルドする（T033。Windows のみ）
//! - `cargo xtask check-docs`: 生成する文書（docs/substitutes.md）がリポジトリのものと一致するかを確かめる（CI 用）

mod build_kbd;
mod gen_kbd;
mod jis106;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// ワークスペースのルート。
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask はワークスペースの直下にある")
        .to_path_buf()
}

/// 改行を LF にして書く（.gitattributes で LF に決めている）。
fn write(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text).with_context(|| format!("{} に書けません", path.display()))
}

fn substitutes_path(root: &Path) -> PathBuf {
    root.join("docs").join("substitutes.md")
}

/// データ表・バージョンのヘッダー・代替文字の一覧を生成する。
pub(crate) fn generate(root: &Path) -> Result<()> {
    let layout = kasane_core::layout::nicola();
    let generated = root.join("kbd").join("generated");
    write(
        &generated.join("kbd_tables.h"),
        &gen_kbd::kbd_tables(layout)?,
    )?;
    write(&generated.join("version.h"), &version_h())?;
    write(&substitutes_path(root), &gen_kbd::substitutes_md(layout))?;
    println!("生成しました: {}", generated.display());
    Ok(())
}

/// リソースのバージョン（ワークスペースの版から作る）。
fn version_h() -> String {
    let version = env!("CARGO_PKG_VERSION");
    let mut parts: Vec<&str> = version.split(['.', '-']).take(3).collect();
    parts.resize(3, "0");
    format!(
        "/* 生成物（cargo xtask gen-kbd）。手で編集しない。 */\n#define KASANE_VERSION_COMMA {},0\n#define KASANE_VERSION_STR \"{version}\\0\"\n",
        parts.join(",")
    )
}

fn check_docs(root: &Path) -> Result<()> {
    let path = substitutes_path(root);
    let expected = gen_kbd::substitutes_md(kasane_core::layout::nicola());
    let actual = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    if actual != expected {
        bail!(
            "{} が配列表と一致しません。cargo xtask gen-kbd を実行してください",
            path.display()
        );
    }
    println!("一致しています: {}", path.display());
    Ok(())
}

fn main() -> Result<()> {
    let root = root();
    match std::env::args().nth(1).as_deref() {
        Some("gen-kbd") => generate(&root),
        Some("build-kbd") => build_kbd::build(&root),
        Some("check-docs") => check_docs(&root),
        _ => {
            eprintln!("使い方: cargo xtask <gen-kbd | build-kbd | check-docs>");
            std::process::exit(2);
        }
    }
}
