//! 版の数の形（src/version.rs、specs/005-installer/research.md R-06）。

use morote_core::version::numeric_version;

fn text(v: &str) -> String {
    numeric_version(v).unwrap().to_string()
}

/// research.md R-06 の例のとおりに変換する。
#[test]
fn converts_examples_from_research() {
    assert_eq!(text("0.1.0-alpha.6"), "0.1.6");
    assert_eq!(text("0.1.0"), "0.1.999");
    assert_eq!(text("0.1.2"), "0.1.2999");
    assert_eq!(text("0.1.0-beta.1"), "0.1.301");
    assert_eq!(text("0.1.0-rc.2"), "0.1.602");
    assert_eq!(text("1.2.64"), "1.2.64999");
}

/// プレリリースの印は、alpha・beta・rc のときだけ立つ。
#[test]
fn marks_prereleases() {
    assert!(numeric_version("0.1.0-alpha.7").unwrap().prerelease);
    assert!(numeric_version("0.1.0-rc.1").unwrap().prerelease);
    assert!(!numeric_version("0.1.0").unwrap().prerelease);
}

/// Cargo の版の順と数の版の順が一致する。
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
    for pair in versions.windows(2) {
        let (a, b) = (
            numeric_version(pair[0]).unwrap(),
            numeric_version(pair[1]).unwrap(),
        );
        assert!(
            (a.major, a.minor, a.build) < (b.major, b.minor, b.build),
            "{pair:?}"
        );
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
        assert!(numeric_version(v).is_err(), "{v}");
    }
}

/// いまのワークスペースの版は、数の版にできる（できなければ、リリースのビルドが失敗する）。
#[test]
fn workspace_version_is_representable() {
    numeric_version(env!("CARGO_PKG_VERSION")).unwrap();
}
