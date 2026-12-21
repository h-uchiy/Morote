//! 二重起動の防止の結合テスト（specs/002-tray-resident/tasks.md T010、FR-020、FR-023。Windows のみ）。
//!
//! テストのプロセスが `Global\Morote.Converter` を持った状態で `morote.exe` を動かし、終了コードを確かめる。
//! `morote run` は Interception を開く前に終わるので、キー入力には影響しない。
#![cfg(windows)]

use std::process::Command;

use morote::instance::{self, CONVERTER_MUTEX, InstanceError};
use morote::layout_install::is_admin;

/// 変換を動かしている印を持つ。すでにほかの Morote が持っていれば、それでよい（どちらでも印はある）。
fn hold_converter_mutex() -> Option<instance::InstanceGuard> {
    match instance::acquire(CONVERTER_MUTEX) {
        Ok(guard) => Some(guard),
        Err(InstanceError::AlreadyRunning) => None,
        Err(e) => panic!("{e}"),
    }
}

#[test]
/// ほかの Morote が動いていれば、`morote run` は終了コード 6 で終わる。`morote layout` は確認をしない（FR-023）。
///
/// 印は 1 つのテストの中でだけ持つ（テストは並行して動くので、別のテストで持つと先に手放されることがある）。
fn run_exits_with_6_but_layout_ignores_running_instance() {
    let _guard = hold_converter_mutex();
    let output = Command::new(env!("CARGO_BIN_EXE_morote"))
        .arg("run")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(6), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("すでに動いています"), "{stderr}");

    // 管理者でなければ、動いていても「管理者権限が必要」（終了コード 5）になる。
    // 管理者として動かすと本当に削除してしまうので、そのときは確かめない
    if is_admin() {
        eprintln!("管理者として動いているので、layout は確かめない");
        return;
    }
    let output = Command::new(env!("CARGO_BIN_EXE_morote"))
        .args(["layout", "uninstall"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5), "{output:?}");
}
