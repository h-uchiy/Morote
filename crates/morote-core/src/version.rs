//! 版の数の形（specs/005-installer/research.md R-06）。
//!
//! Windows の版（MSI の `ProductVersion`、実行ファイルと DLL の `FILEVERSION`）は数だけで、プレリリースの印を持たない。
//! Cargo の版（`0.1.0-alpha.7` など）から `major.minor.build` を作り、`build = patch × 1000 + 段階` とする。
//! 段階は `alpha.n` → `n`、`beta.n` → `300 + n`、`rc.n` → `600 + n`、正式版 → `999`（n は 1〜299）。
//! これで Cargo の版の順と、数の版の順が一致する。MSI の制約で major と minor は 255、build は 65535 まで。
//! 正式版まで表せるよう、patch は 64 までにする。

use std::fmt;

/// 数の版。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NumericVersion {
    pub major: u16,
    pub minor: u16,
    pub build: u16,
    /// プレリリース（alpha・beta・rc）か。ファイルのバージョン情報の `VS_FF_PRERELEASE` にする
    pub prerelease: bool,
}

impl fmt::Display for NumericVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.build)
    }
}

/// 数の版にできない版。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionError(pub String);

impl fmt::Display for VersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "数の版にできない版です（major と minor は 255、patch は 64 まで、段階は alpha.n・beta.n・rc.n で n は 1〜299）: {}",
            self.0
        )
    }
}

impl std::error::Error for VersionError {}

/// Cargo の版を数の版にする。
pub fn numeric_version(cargo_version: &str) -> Result<NumericVersion, VersionError> {
    let invalid = || VersionError(cargo_version.to_owned());
    let (core, pre) = match cargo_version.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (cargo_version, None),
    };
    let numbers: Vec<u32> = core
        .split('.')
        .map(|n| n.parse().map_err(|_| invalid()))
        .collect::<Result<_, _>>()?;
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
        return Err(invalid());
    }
    Ok(NumericVersion {
        major: major as u16,
        minor: minor as u16,
        build: (patch * 1000 + stage) as u16,
        prerelease: pre.is_some(),
    })
}
