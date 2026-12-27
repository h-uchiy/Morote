//! インストーラ（MSI）のビルド（specs/005-installer）。

use anyhow::{Result, bail};

/// Cargo の版（`0.1.0-alpha.6` など）を MSI の `ProductVersion`（`major.minor.build`）にする（research.md R-06）。
///
/// `build = patch × 1000 + 段階`。段階は `alpha.n` → `n`、`beta.n` → `300 + n`、`rc.n` → `600 + n`、正式版 → `999`（n は 1〜299）。
/// Windows Installer は版の 4 つ目の数を比べず、プレリリースの印も持たないので、この変換で Cargo の版の順と MSI の版の順を揃える。
/// MSI の制約で major と minor は 255、build は 65535 まで。正式版まで表せるよう、patch は 64 までにする。
#[cfg_attr(not(test), expect(dead_code, reason = "T013 の build-msi で使う"))]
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
