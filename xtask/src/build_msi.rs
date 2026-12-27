//! `cargo xtask build-msi`: インストーラ（MSI）をビルドする（specs/005-installer/plan.md。Windows のみ）。
//!
//! リリースのビルド → レイアウト DLL のビルド → MSI の版の計算 → 入れるファイルを target/msi に集める → `dotnet build installer/Morote.wixproj`。
//! できる MSI は target/msi/morote-<版>-windows-x64.msi。

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

/// MSI のファイル名（拡張子なし）。zip と同じ形（contracts/msi.md）。
pub(crate) fn msi_name(cargo_version: &str) -> String {
    format!("morote-{cargo_version}-windows-x64")
}

/// スタートメニューの「Morote の導入手順」（インターネットのショートカット）。その版のタグの docs/install.md を開く。
pub(crate) fn guide_shortcut(cargo_version: &str) -> String {
    format!(
        "[InternetShortcut]\r\nURL=https://github.com/h-uchiy/Morote/blob/v{cargo_version}/docs/install.md\r\n"
    )
}

fn run(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .with_context(|| format!("{:?} を起動できません", command.get_program()))?;
    if !status.success() {
        bail!("{:?} が失敗しました（{status}）", command.get_program());
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    std::fs::copy(from, to)
        .with_context(|| format!("{} を {} に写せません", from.display(), to.display()))?;
    Ok(())
}

pub fn build(root: &Path) -> Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    let msi_version = msi_version(version)?;
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let target = root.join("target");
    // CARGO_TARGET_DIR によらず、ワークスペースの target に作る（下で写すため）
    run(Command::new(cargo)
        .current_dir(root)
        .args(["build", "--release", "-p", "morote", "-p", "morote-msica"])
        .arg("--target-dir")
        .arg(&target))?;
    crate::build_kbd::build(root)?;

    let out = target.join("msi");
    let (bin, stage) = (out.join("bin"), out.join("stage"));
    for dir in [&bin, &stage] {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir)?;
    }
    let release = target.join("release");
    for name in ["morote.exe", "morotew.exe", "morote_msica.dll"] {
        copy(&release.join(name), &bin.join(name))?;
    }
    copy(
        &target.join("kbd").join("kbdmorote.dll"),
        &bin.join("kbdmorote.dll"),
    )?;
    // zip と同じ文書（FR-014。.github/workflows/release.yml）
    for name in ["README.md", "LICENSE", "THIRD-PARTY-NOTICES.md"] {
        copy(&root.join(name), &stage.join(name))?;
    }
    copy(
        &root.join("docs").join("install.md"),
        &stage.join("導入手順.md"),
    )?;
    crate::write(
        &stage.join("Morote の導入手順.url"),
        &guide_shortcut(version),
    )?;

    let as_dir = |p: &Path| format!("{}\\", p.display());
    let name = msi_name(version);
    run(Command::new("dotnet")
        .current_dir(root.join("installer"))
        .args(["build", "Morote.wixproj", "-c", "Release", "-nologo"])
        .arg(format!("-p:MsiVersion={msi_version}"))
        .arg(format!("-p:BinDir={}", bin.display()))
        .arg(format!("-p:StageDir={}", stage.display()))
        .arg(format!("-p:OutputName={name}"))
        .arg(format!("-p:OutputPath={}", as_dir(&out))))
    .context(
        "WiX のビルドに失敗しました（.NET SDK が要ります。specs/005-installer/research.md R-01）",
    )?;
    println!(
        "作りました: {}（MSI の版 {msi_version}）",
        out.join(format!("{name}.msi")).display()
    );
    Ok(())
}

/// Cargo の版（`0.1.0-alpha.6` など）を MSI の `ProductVersion`（`major.minor.build`）にする（research.md R-06）。
///
/// `build = patch × 1000 + 段階`。段階は `alpha.n` → `n`、`beta.n` → `300 + n`、`rc.n` → `600 + n`、正式版 → `999`（n は 1〜299）。
/// Windows Installer は版の 4 つ目の数を比べず、プレリリースの印も持たないので、この変換で Cargo の版の順と MSI の版の順を揃える。
/// MSI の制約で major と minor は 255、build は 65535 まで。正式版まで表せるよう、patch は 64 までにする。
pub(crate) fn msi_version(cargo_version: &str) -> Result<String> {
    let invalid = || anyhow::anyhow!("MSI の版にできない版です: {cargo_version}");
    let (core, pre) = match cargo_version.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (cargo_version, None),
    };
    let numbers: Vec<u32> = core
        .split('.')
        .map(|n| n.parse().map_err(|_| invalid()))
        .collect::<Result<_>>()?;
    let [major, minor, patch] = numbers[..] else {
        return Err(invalid());
    };
    let stage = match pre {
        None => 999,
        Some(pre) => {
            let (name, n) = pre.split_once('.').ok_or_else(invalid)?;
            let n: u32 = n.parse().map_err(|_| invalid())?;
            if !(1..=299).contains(&n) {
                return Err(invalid());
            }
            match name {
                "alpha" => n,
                "beta" => 300 + n,
                "rc" => 600 + n,
                _ => return Err(invalid()),
            }
        }
    };
    if major > 255 || minor > 255 || patch > 64 {
        bail!(
            "MSI の版にできない版です（major と minor は 255、patch は 64 まで）: {cargo_version}"
        );
    }
    let build = patch * 1000 + stage;
    Ok(format!("{major}.{minor}.{build}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// research.md R-06 の例のとおりに変換する。
    #[test]
    fn converts_examples_from_research() {
        assert_eq!(msi_version("0.1.0-alpha.6").unwrap(), "0.1.6");
        assert_eq!(msi_version("0.1.0").unwrap(), "0.1.999");
        assert_eq!(msi_version("0.1.2").unwrap(), "0.1.2999");
        assert_eq!(msi_version("0.1.0-beta.1").unwrap(), "0.1.301");
        assert_eq!(msi_version("0.1.0-rc.2").unwrap(), "0.1.602");
        assert_eq!(msi_version("1.2.64").unwrap(), "1.2.64999");
    }

    #[test]
    fn names_follow_cargo_version() {
        assert_eq!(
            msi_name("0.1.0-alpha.6"),
            "morote-0.1.0-alpha.6-windows-x64"
        );
        assert_eq!(
            guide_shortcut("0.1.0-alpha.6"),
            "[InternetShortcut]\r\nURL=https://github.com/h-uchiy/Morote/blob/v0.1.0-alpha.6/docs/install.md\r\n"
        );
    }

    /// Cargo の版の順と MSI の版の順が一致する。
    #[test]
    fn preserves_order() {
        let versions = [
            "0.1.0-alpha.1",
            "0.1.0-alpha.299",
            "0.1.0-beta.1",
            "0.1.0-rc.1",
            "0.1.0-rc.299",
            "0.1.0",
            "0.1.1-alpha.1",
            "0.1.1",
            "0.2.0-alpha.1",
        ];
        let build = |v: &str| -> (u32, u32, u32) {
            let msi = msi_version(v).unwrap();
            let n: Vec<u32> = msi.split('.').map(|x| x.parse().unwrap()).collect();
            (n[0], n[1], n[2])
        };
        for pair in versions.windows(2) {
            assert!(build(pair[0]) < build(pair[1]), "{pair:?}");
        }
    }

    /// 表せない版は誤りにする。
    #[test]
    fn rejects_out_of_range_versions() {
        for v in [
            "0.1.65-alpha.1",  // patch は 64 まで（65 の正式版は 65999 で 65535 を超える）
            "0.1.0-alpha.0",   // n は 1 から
            "0.1.0-alpha.300", // n は 299 まで
            "0.1.0-dev.1",     // 知らない段階
            "0.1.0-alpha",     // 番号がない
            "0.1",             // 数が足りない
            "256.0.0",         // major は 255 まで
            "0.256.0",         // minor は 255 まで
            "0.1.0-alpha.1.2", // 余計な部分
            "x.1.0",
        ] {
            assert!(msi_version(v).is_err(), "{v}");
        }
    }
}
