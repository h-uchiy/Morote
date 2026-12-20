//! 常駐部の起動と終了の手順（tasks.md T039、contracts/cli.md の `kasane run`）。
//!
//! 起動時に、入出力の方式（MVP は Interception）と独自レイアウトが使えることを確かめ、使えなければ案内を出して終わる（FR-027）。
//! Ctrl+C（コンソールのとき）では、停止の印を立て、イベントループがフィルタを外して戻るのを待つ。

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use kasane_core::config::Config;
use kasane_core::layout::nicola;
use kasane_core::session::Session;
use kasane_core::trace::NoTrace;
use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

use crate::backend::{ExitReason, InputBackend, OpenError, RunContext};
use crate::interception::{InterceptionBackend, default_library_path};
use crate::layout_install::{RegistryStore, layout_is_loaded, registry_points_to_us};

/// 終了コード（contracts/cli.md）。
pub mod exit {
    pub const OK: u8 = 0;
    pub const UNEXPECTED: u8 = 1;
    pub const NO_INTERCEPTION: u8 = 3;
    pub const LAYOUT_NOT_ACTIVE: u8 = 4;
    pub const NOT_ADMIN: u8 = 5;
}

/// 停止の要求（Ctrl+C など）。
static STOP: AtomicBool = AtomicBool::new(false);
/// イベントループが戻り、フィルタを外し終えた。
static FINISHED: AtomicBool = AtomicBool::new(false);

/// コンソールの Ctrl+C・Ctrl+Break・ウィンドウを閉じる操作を受ける。
///
/// 停止の印を立て、イベントループが戻るのを最大 2 秒待つ。戻らなければ `FALSE` を返して既定の処理（プロセスの終了）に任せる。
/// プロセスが終われば Interception のフィルタも外れるので、キー入力が止まったままになることはない。
unsafe extern "system" fn on_console_control(_kind: u32) -> windows_sys::core::BOOL {
    STOP.store(true, Ordering::SeqCst);
    for _ in 0..40 {
        if FINISHED.load(Ordering::SeqCst) {
            return 1;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    0
}

/// 独自レイアウトが有効か（R-05 の検出）。有効でなければ案内を返す。
fn check_layout() -> Result<(), String> {
    let registry = registry_points_to_us(&RegistryStore).map_err(|e| e.to_string())?;
    if layout_is_loaded() {
        return Ok(());
    }
    if registry {
        Err("独自レイアウトは導入済みですが、まだ読み込まれていません。Windows を再起動してください".into())
    } else {
        Err("独自レイアウトが導入されていません。管理者として kasane layout install を実行し、Windows を再起動してください".into())
    }
}

/// `kasane run`。
pub fn run(config_path: Option<PathBuf>) -> ExitCode {
    if config_path.is_some() {
        // 設定ファイルの解析（tasks.md T056）ができるまでは、既定の設定で動く
        tracing::warn!("設定ファイルはまだ読み込めません。既定の設定で動きます");
    }
    let config = Config::default();

    let Some(dll) = default_library_path() else {
        eprintln!("kasane: 実行ファイルの場所が分かりません");
        return ExitCode::from(exit::UNEXPECTED);
    };
    let mut backend = match InterceptionBackend::open(&dll) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("kasane: {e}");
            tracing::error!(reason = %kind_of(&e), "入出力の方式を開けません");
            return ExitCode::from(exit::NO_INTERCEPTION);
        }
    };
    if let Err(message) = check_layout() {
        eprintln!("kasane: {message}");
        return ExitCode::from(exit::LAYOUT_NOT_ACTIVE);
    }

    // SAFETY: 関数は static で、プロセスの終わりまで有効。
    if unsafe { SetConsoleCtrlHandler(Some(on_console_control), 1) } == 0 {
        tracing::warn!("Ctrl+C の処理を設定できませんでした");
    }

    let mut session = Session::new(&config, nicola(), Box::new(NoTrace));
    // 設定の切替（tasks.md T057）ができるまでは、送り手のないチャネルを渡す
    let (_config_sender, configs) = std::sync::mpsc::channel::<Config>();
    let toggle = config
        .toggle
        .keys
        .iter()
        .map(|k| k.name().unwrap_or("?"))
        .collect::<Vec<_>>()
        .join(" + ");
    tracing::info!(backend = backend.name(), "変換を始めます");
    eprintln!("kasane: 変換を始めました。");
    eprintln!("  切替（素通しと変換）: {toggle}");
    eprintln!("  緊急脱出: LeftCtrl + RightCtrl + Esc（このコンソールで Ctrl+C でも終了します）");
    let reason = backend.run(
        &mut session,
        RunContext {
            configs: &configs,
            stop: &STOP,
        },
    );
    FINISHED.store(true, Ordering::SeqCst);
    match reason {
        ExitReason::EmergencyExit => {
            eprintln!("kasane: 緊急脱出のキー操作で終了しました");
            ExitCode::from(exit::OK)
        }
        ExitReason::Stopped => {
            eprintln!("kasane: 終了しました");
            ExitCode::from(exit::OK)
        }
        ExitReason::Failed(message) => {
            eprintln!("kasane: エラーのため終了しました: {message}");
            tracing::error!("エラーのため終了しました");
            ExitCode::from(exit::UNEXPECTED)
        }
    }
}

/// ログ用の、開けなかった理由の種類（パスなどの細かな内容はログに出さない）。
fn kind_of(e: &OpenError) -> &'static str {
    match e {
        OpenError::LibraryNotFound { .. } => "DLL がない",
        OpenError::MissingFunction { .. } => "関数がない",
        OpenError::DriverNotLoaded => "ドライバが読み込まれていない",
    }
}
