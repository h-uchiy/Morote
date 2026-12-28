//! 実行ファイルのバージョン情報（エクスプローラーのプロパティの「詳細」）。
//!
//! 数の版は MSI と同じ形（`morote_core::version`）、文字の版は Cargo の版にする。

#![cfg(windows)]

use morote_core::version::numeric_version;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FF_PRERELEASE, VS_FIXEDFILEINFO,
    VerQueryValueW,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// ファイルのバージョン情報の塊。
fn version_block(path: &str) -> Vec<u8> {
    let path = wide(path);
    // SAFETY: path は 0 で終わる UTF-16。
    let size = unsafe { GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut()) };
    assert!(size > 0, "バージョン情報がない");
    let mut block = vec![0u8; size as usize];
    // SAFETY: block は size バイトの書き込み可能な領域。
    let ok = unsafe { GetFileVersionInfoW(path.as_ptr(), 0, size, block.as_mut_ptr().cast()) };
    assert_ne!(ok, 0);
    block
}

/// `VerQueryValueW` の戻り（場所と長さ。長さは、文字の値なら文字数、固定の情報ならバイト数）。
fn query(block: &[u8], sub: &str) -> Option<(*const u8, usize)> {
    let sub = wide(sub);
    let mut pointer: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: block は GetFileVersionInfoW が埋めた塊。戻る場所は block の中を指す。
    let ok = unsafe { VerQueryValueW(block.as_ptr().cast(), sub.as_ptr(), &mut pointer, &mut len) };
    (ok != 0 && !pointer.is_null()).then_some((pointer.cast::<u8>().cast_const(), len as usize))
}

fn string(block: &[u8], name: &str) -> String {
    let (pointer, chars) = query(block, &format!(r"\StringFileInfo\041104B0\{name}"))
        .unwrap_or_else(|| panic!("{name} がない"));
    // SAFETY: 文字の値は、block の中の chars 文字の UTF-16（2 バイトに整列している）。
    let units = unsafe { std::slice::from_raw_parts(pointer.cast::<u16>(), chars) };
    let units: Vec<u16> = units.iter().copied().take_while(|&u| u != 0).collect();
    String::from_utf16(&units).unwrap()
}

fn check(path: &str, file_name: &str) {
    let block = version_block(path);
    let (pointer, bytes) = query(&block, r"\").expect("固定の情報がない");
    assert!(bytes >= size_of::<VS_FIXEDFILEINFO>());
    // SAFETY: 大きさを確かめた。VerQueryValueW の戻りは整列している。
    let info = unsafe { &*(pointer.cast::<VS_FIXEDFILEINFO>()) };
    let version = env!("CARGO_PKG_VERSION");
    let n = numeric_version(version).unwrap();
    let expected_ms = (u32::from(n.major) << 16) | u32::from(n.minor);
    let expected_ls = u32::from(n.build) << 16;
    assert_eq!(info.dwFileVersionMS, expected_ms, "{file_name}");
    assert_eq!(info.dwFileVersionLS, expected_ls, "{file_name}");
    assert_eq!(info.dwProductVersionMS, expected_ms, "{file_name}");
    assert_eq!(info.dwProductVersionLS, expected_ls, "{file_name}");
    assert_eq!(
        info.dwFileFlags & VS_FF_PRERELEASE != 0,
        n.prerelease,
        "{file_name}"
    );
    assert_eq!(string(&block, "FileVersion"), version);
    assert_eq!(string(&block, "ProductVersion"), version);
    assert_eq!(string(&block, "ProductName"), "Morote");
    assert_eq!(string(&block, "OriginalFilename"), file_name);
    assert!(string(&block, "LegalCopyright").contains("Hiroyoshi Uchiyama"));
    assert!(!string(&block, "FileDescription").is_empty());
}

#[test]
fn console_exe_has_version_info() {
    check(env!("CARGO_BIN_EXE_morote"), "morote.exe");
}

#[test]
fn tray_exe_has_version_info() {
    check(env!("CARGO_BIN_EXE_morotew"), "morotew.exe");
}
