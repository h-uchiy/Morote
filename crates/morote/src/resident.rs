//! 常駐部の起動と終了の手順（tasks.md T039、contracts/cli.md の `morote run`）。
//!
//! 起動時に、入出力の方式（MVP は Interception）と独自レイアウトが使えることを確かめ、使えなければ案内を出して終わる（FR-027）。
//! Ctrl+C（コンソールのとき）では、停止の印を立て、イベントループがフィルタを外して戻るのを待つ。

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use morote_core::config::{Config, DEFAULT_CONFIG_TOML};
use morote_core::layout::nicola;
use morote_core::session::Session;
use morote_core::trace::NoTrace;
use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

use crate::backend::{ExitReason, InputBackend, OpenError, RunContext};
use crate::interception::{InterceptionBackend, default_library_path};
use crate::layout_install::{RegistryStore, layout_is_loaded, registry_points_to_us};
use crate::watcher;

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
        Err("独自レイアウトが導入されていません。管理者として morote layout install を実行し、Windows を再起動してください".into())
    }
}

/// 既定の設定ファイルの場所（`%APPDATA%\Morote\config.toml`。contracts/config-file.md の「所在」）。
fn default_config_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("Morote").join("config.toml"))
}

/// 起動時に設定を読む。ファイルがなければフォルダと既定のファイルを作る（FR-019）。
/// 誤りがあれば、既定の設定で動く（FR-021）。
fn load_config(path: &std::path::Path) -> Config {
    if !path.exists() {
        let created = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, DEFAULT_CONFIG_TOML));
        match created {
            Ok(()) => tracing::info!(path = %path.display(), "既定の設定ファイルを作りました"),
            Err(e) => tracing::warn!(path = %path.display(), "既定の設定ファイルを作れません: {e}"),
        }
        return Config::default();
    }
    match watcher::load(path) {
        Ok(config) => {
            tracing::info!(path = %path.display(), "設定ファイルを読みました");
            config
        }
        Err(message) => {
            tracing::warn!("設定ファイルに誤りがあります。既定の設定で動きます: {message}");
            eprintln!("morote: 設定ファイルに誤りがあります。既定の設定で動きます: {message}");
            Config::default()
        }
    }
}

/// `morote run`。
pub fn run(config_path: Option<PathBuf>) -> ExitCode {
    let config_path = config_path.or_else(default_config_path);
    let config = match &config_path {
        Some(path) => load_config(path),
        None => {
            tracing::warn!("設定ファイルの場所（%APPDATA%）が分かりません。既定の設定で動きます");
            Config::default()
        }
    };

    let Some(dll) = default_library_path() else {
        eprintln!("morote: 実行ファイルの場所が分かりません");
        return ExitCode::from(exit::UNEXPECTED);
    };
    let mut backend = match InterceptionBackend::open(&dll) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("morote: {e}");
            tracing::error!(reason = %kind_of(&e), "入出力の方式を開けません");
            return ExitCode::from(exit::NO_INTERCEPTION);
        }
    };
    if let Err(message) = check_layout() {
        eprintln!("morote: {message}");
        return ExitCode::from(exit::LAYOUT_NOT_ACTIVE);
    }

    // SAFETY: 関数は static で、プロセスの終わりまで有効。
    if unsafe { SetConsoleCtrlHandler(Some(on_console_control), 1) } == 0 {
        tracing::warn!("Ctrl+C の処理を設定できませんでした");
    }

    let mut session = Session::new(&config, nicola(), Box::new(NoTrace));
    // 設定ファイルの監視（FR-020）。監視できなくても変換は続ける
    let (config_sender, configs) = std::sync::mpsc::channel::<Config>();
    let _watcher = config_path.as_ref().and_then(|path| {
        watcher::watch(path.clone(), config.clone(), config_sender)
            .inspect_err(|e| {
                tracing::warn!(
                    "設定ファイルを監視できません。変更は再起動するまで反映されません: {e}"
                )
            })
            .ok()
    });
    let toggle = config
        .toggle
        .keys
        .iter()
        .map(|k| k.name().unwrap_or("?"))
        .collect::<Vec<_>>()
        .join(" + ");
    tracing::info!(backend = backend.name(), "変換を始めます");
    eprintln!("morote: 変換を始めました。");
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
            eprintln!("morote: 緊急脱出のキー操作で終了しました");
            ExitCode::from(exit::OK)
        }
        ExitReason::Stopped => {
            eprintln!("morote: 終了しました");
            ExitCode::from(exit::OK)
        }
        ExitReason::Failed(message) => {
            eprintln!("morote: エラーのため終了しました: {message}");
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
