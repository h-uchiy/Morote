//! 実行ファイル（morote.exe、morotew.exe）にバージョン情報を入れる（エクスプローラーのプロパティの「詳細」、タスク マネージャーの名前）。
//!
//! 数の版は MSI と同じ形（`morote_core::version`。specs/005-installer/research.md R-06）、文字の版は Cargo の版にする。
//! リソースの台本（.rc）を作り、MSVC の rc.exe で .res にして、リンカーに渡す。Windows（MSVC）向けのビルドのときだけ。

use std::path::{Path, PathBuf};
use std::process::Command;

/// 実行ファイルの名前と、説明（タスク マネージャーの「名前」に出る）。
const BINARIES: [(&str, &str); 2] = [("morote", "Morote（コンソール版）"), ("morotew", "Morote")];

const COPYRIGHT: &str = "Copyright (c) 2026 Hiroyoshi Uchiyama";

fn rc_text(bin: &str, description: &str) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let n = morote_core::version::numeric_version(version)
        .unwrap_or_else(|e| panic!("{e}（Cargo.toml の版を確かめてください）"));
    let flags = if n.prerelease {
        "VS_FF_PRERELEASE"
    } else {
        "0"
    };
    let numbers = format!("{},{},{},0", n.major, n.minor, n.build);
    format!(
        r#"#include <winver.h>

VS_VERSION_INFO VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEFLAGSMASK VS_FFI_FILEFLAGSMASK
FILEFLAGS {flags}
FILEOS VOS_NT_WINDOWS32
FILETYPE VFT_APP
FILESUBTYPE VFT2_UNKNOWN
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "041104B0"
        BEGIN
            VALUE "CompanyName", "Morote"
            VALUE "FileDescription", "{description}"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "{bin}"
            VALUE "LegalCopyright", "{COPYRIGHT}"
            VALUE "OriginalFilename", "{bin}.exe"
            VALUE "ProductName", "Morote"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0411, 0x04B0
    END
END
"#
    )
}

/// rc.exe は UTF-16（BOM 付き）の台本をそのまま読む（日本語の説明をコードページによらず入れるため）。
fn write_utf16(path: &Path, text: &str) {
    let bytes: Vec<u8> = std::iter::once(0xFEFF)
        .chain(text.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{} に書けません: {e}", path.display()));
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let windows_msvc = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if !windows_msvc {
        return;
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR がない"));
    let target = std::env::var("TARGET").expect("TARGET がない");
    // cl.exe 用に整えた環境変数（INCLUDE、PATH）で rc.exe を動かす（xtask の build-kbd と同じ）
    let cl = cc::windows_registry::find_tool(&target, "cl.exe").expect(
        "MSVC（cl.exe）が見つかりません。Visual Studio の C++ のビルドツールを入れてください（バージョン情報の rc.exe に使う）",
    );
    for (bin, description) in BINARIES {
        let rc = out.join(format!("{bin}.rc"));
        let res = out.join(format!("{bin}.res"));
        write_utf16(&rc, &rc_text(bin, description));
        let mut command = Command::new("rc.exe");
        for (key, value) in cl.to_command().get_envs() {
            match value {
                Some(value) => command.env(key, value),
                None => command.env_remove(key),
            };
        }
        let status = command
            .arg("/nologo")
            .arg("/fo")
            .arg(&res)
            .arg(&rc)
            .status()
            .expect("rc.exe を起動できません（Windows SDK を入れてください）");
        assert!(status.success(), "rc.exe が失敗しました（{status}）");
        println!("cargo:rustc-link-arg-bin={bin}={}", res.display());
    }
}
