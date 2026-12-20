//! 第三者のライセンスの表示（THIRD-PARTY-NOTICES.md）を生成する（tasks.md T067）。
//!
//! 配布する `morote.exe` に組み込まれる Rust のクレート（手続きマクロとビルド専用のものを除く）について、
//! ライセンスの種類と、クレートに含まれるライセンスの本文を並べる。
//! Interception は同梱しないので、入手先と利用条件の注意だけを書く。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

/// 配布物の対象のプラットフォーム。
const TARGET: &str = "x86_64-pc-windows-msvc";

const HEADER: &str = "\
# 第三者のライセンス

<!-- 生成物（cargo xtask notices）。手で編集しない。 -->

Morote の配布物（`morote.exe`）には、次のソフトウェアが含まれています。それぞれのライセンスの本文を、この後に載せます。

## Interception（同梱していません）

Morote は、キー入力の受け取りと送り出しに [Interception](https://github.com/oblitum/Interception)（Francisco Lopes 作）を使います。
Interception のドライバと `interception.dll` は Morote に同梱していません。利用者が Interception の配布元から入手して導入します。

- 非商用の利用は、LGPL-3.0（ライブラリ）のもとで無償です。
- 商用の利用には、Interception の商用ライセンスが必要です。利用条件は Interception の配布元で確かめてください。
- ソースコードの入手先: <https://github.com/oblitum/Interception>

## Rust のクレート
";

/// 配布物に組み込まれるクレート（名前と版）。
fn shipped_crates(root: &Path) -> Result<BTreeSet<(String, String)>> {
    let output = Command::new(env!("CARGO"))
        .current_dir(root)
        .args([
            "tree",
            "-p",
            "morote",
            "-e",
            "normal,no-proc-macro",
            "--target",
            TARGET,
            "--prefix",
            "none",
            "-f",
            "{p}",
        ])
        .output()
        .context("cargo tree を実行できません")?;
    if !output.status.success() {
        bail!(
            "cargo tree が失敗しました: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let mut crates = BTreeSet::new();
    for line in String::from_utf8(output.stdout)?.lines() {
        // 「名前 v版」。ワークスペースのクレートは後ろにパスが付く
        let line = line.trim_end_matches(" (*)");
        let mut words = line.split_whitespace();
        let (Some(name), Some(version)) = (words.next(), words.next()) else {
            continue;
        };
        if words.next().is_some() {
            continue; // ワークスペースのクレート（本ソフト）
        }
        crates.insert((
            name.to_string(),
            version.trim_start_matches('v').to_string(),
        ));
    }
    Ok(crates)
}

/// `cargo metadata` のクレートの情報。
struct Package {
    name: String,
    version: String,
    license: String,
    repository: Option<String>,
    dir: PathBuf,
}

fn packages(root: &Path) -> Result<Vec<Package>> {
    let output = Command::new(env!("CARGO"))
        .current_dir(root)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            TARGET,
        ])
        .output()
        .context("cargo metadata を実行できません")?;
    if !output.status.success() {
        bail!(
            "cargo metadata が失敗しました: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let text = |v: &serde_json::Value| v.as_str().map(str::to_string);
    let list = json["packages"]
        .as_array()
        .context("packages がありません")?;
    list.iter()
        .map(|p| {
            let manifest = text(&p["manifest_path"]).context("manifest_path がありません")?;
            Ok(Package {
                name: text(&p["name"]).unwrap_or_default(),
                version: text(&p["version"]).unwrap_or_default(),
                license: text(&p["license"]).unwrap_or_else(|| "（記載なし）".into()),
                repository: text(&p["repository"]),
                dir: Path::new(&manifest)
                    .parent()
                    .context("manifest_path の親がありません")?
                    .to_path_buf(),
            })
        })
        .collect()
}

/// クレートのライセンスの本文のファイル。MIT を選べるときは MIT の本文だけにする。
fn license_files(package: &Package) -> Result<Vec<PathBuf>> {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(&package.dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let upper = name.to_ascii_uppercase();
        let is_license = ["LICENSE", "LICENCE", "COPYING", "UNLICENSE", "NOTICE"]
            .iter()
            .any(|prefix| upper.starts_with(prefix));
        if is_license && path.is_file() {
            files.push((upper, path));
        }
    }
    files.sort();
    let mit: Vec<PathBuf> = files
        .iter()
        .filter(|(n, _)| n.contains("MIT"))
        .map(|(_, p)| p.clone())
        .collect();
    let notices = files.iter().filter(|(n, _)| n.starts_with("NOTICE"));
    if package.license.contains("MIT") && !mit.is_empty() {
        return Ok(mit
            .into_iter()
            .chain(notices.map(|(_, p)| p.clone()))
            .collect());
    }
    Ok(files.into_iter().map(|(_, p)| p).collect())
}

/// 本文を表示用に整える（改行を LF に、行末の空白と前後の空行を除く）。
fn normalize(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    lines.join("\n").trim_matches('\n').to_string()
}

/// THIRD-PARTY-NOTICES.md の中身を作る。
pub fn notices_md(root: &Path) -> Result<String> {
    let shipped = shipped_crates(root)?;
    let mut packages: Vec<Package> = packages(root)?
        .into_iter()
        .filter(|p| shipped.contains(&(p.name.clone(), p.version.clone())))
        .collect();
    packages.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    if packages.len() != shipped.len() {
        bail!(
            "cargo tree のクレート（{}）と cargo metadata のクレート（{}）の数が合いません",
            shipped.len(),
            packages.len()
        );
    }

    let mut md = String::from(HEADER);
    for package in &packages {
        md.push_str(&format!("\n### {} {}\n\n", package.name, package.version));
        md.push_str(&format!("- ライセンス: {}\n", package.license));
        if let Some(repository) = &package.repository {
            md.push_str(&format!("- 入手先: <{repository}>\n"));
        }
        let files = license_files(package)?;
        if files.is_empty() {
            md.push_str("- ライセンスの本文はクレートに含まれていません\n");
        }
        for file in files {
            let bytes =
                std::fs::read(&file).with_context(|| format!("{} を読めません", file.display()))?;
            let text = String::from_utf8_lossy(&bytes);
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            md.push_str(&format!(
                "\n{name}:\n\n````text\n{}\n````\n",
                normalize(&text)
            ));
        }
    }
    Ok(md)
}

/// THIRD-PARTY-NOTICES.md の場所。
pub fn notices_path(root: &Path) -> PathBuf {
    root.join("THIRD-PARTY-NOTICES.md")
}
