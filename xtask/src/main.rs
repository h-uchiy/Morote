//! Morote のビルド補助。
//!
//! - `cargo xtask gen-kbd`: 配列表からレイアウト DLL のデータ表と代替文字の一覧を生成する（T031）
//! - `cargo xtask build-kbd`: 生成してから、レイアウト DLL をビルドする（T033。Windows のみ）
//! - `cargo xtask build-msi`: リリースのビルドとレイアウト DLL のビルドの後、インストーラ（MSI）を作る（specs/005-installer。Windows のみ）
//! - `cargo xtask notices`: 第三者のライセンスの表示（THIRD-PARTY-NOTICES.md）を生成する（T067）
//! - `cargo xtask check-docs`: 生成する文書（docs/substitutes.md、THIRD-PARTY-NOTICES.md）がリポジトリのものと一致するかを確かめる（CI 用）

mod build_kbd;
mod build_msi;
mod gen_kbd;
mod jis106;
mod notices;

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
    let layout = morote_core::layout::nicola();
    let generated = root.join("kbd").join("generated");
    write(
        &generated.join("kbd_tables.h"),
        &gen_kbd::kbd_tables(layout)?,
    )?;
    write(&generated.join("version.h"), &version_h()?)?;
    write(&substitutes_path(root), &gen_kbd::substitutes_md(layout))?;
    println!("生成しました: {}", generated.display());
    Ok(())
}

/// リソースのバージョン（ワークスペースの版から作る）。数の版は MSI と同じ形（`morote_core::version`）。
fn version_h() -> Result<String> {
    let version = env!("CARGO_PKG_VERSION");
    let n = morote_core::version::numeric_version(version)?;
    Ok(format!(
        "/* 生成物（cargo xtask gen-kbd）。手で編集しない。 */\n#define MOROTE_VERSION_COMMA {},{},{},0\n#define MOROTE_VERSION_STR \"{version}\\0\"\n",
        n.major, n.minor, n.build
    ))
}

fn check_docs(root: &Path) -> Result<()> {
    let read = |path: &Path| {
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .replace("\r\n", "\n")
    };
    let path = substitutes_path(root);
    if read(&path) != gen_kbd::substitutes_md(morote_core::layout::nicola()) {
        bail!(
            "{} が配列表と一致しません。cargo xtask gen-kbd を実行してください",
            path.display()
        );
    }
    println!("一致しています: {}", path.display());
    let path = notices::notices_path(root);
    if read(&path) != notices::notices_md(root)? {
        bail!(
            "{} が依存のクレートと一致しません。cargo xtask notices を実行してください",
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
        Some("build-msi") => build_msi::build(&root),
        Some("check-docs") => check_docs(&root),
        Some("notices") => {
            let path = notices::notices_path(&root);
            write(&path, &notices::notices_md(&root)?)?;
            println!("生成しました: {}", path.display());
            Ok(())
        }
        _ => {
            eprintln!(
                "使い方: cargo xtask <gen-kbd | build-kbd | build-msi | notices | check-docs>"
            );
            std::process::exit(2);
        }
    }
}
