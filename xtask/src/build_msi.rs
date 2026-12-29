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
    // コンソール版（morote.exe）は入れない（zip 版だけに入れる）
    for name in ["morotew.exe", "morote_msica.dll"] {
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
        .arg(format!("-p:AppVersion={version}"))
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

/// Cargo の版を MSI の `ProductVersion`（`major.minor.build`）にする（research.md R-06。`morote_core::version`）。
pub(crate) fn msi_version(cargo_version: &str) -> Result<String> {
    Ok(morote_core::version::numeric_version(cargo_version)?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// 版の変換そのものは crates/morote-core/tests/version.rs で確かめる。
    #[test]
    fn msi_version_uses_numeric_version() {
        assert_eq!(msi_version("0.1.0-alpha.7").unwrap(), "0.1.7");
        assert!(msi_version("0.1.0-dev.1").is_err());
    }
}
