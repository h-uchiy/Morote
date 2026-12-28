//! 常駐部の起動と終了の手順（tasks.md T039、contracts/cli.md の `morote run`）。
//!
//! 起動の手順は、準備（`prepare`）と変換（`convert`）に分かれる（specs/002-tray-resident/research.md R-08）。
//! 準備では、二重起動でないこと、入出力の方式（設定の `input.method`。Interception かキーボードフック）と独自レイアウトが使えることを確かめ、
//! 使えなければ案内（`StartupError`）を返す（FR-027）。案内の中身はここにだけ持ち、出し方は入口（CLI・アイコン版）が決める。
//! CLI 版（`run`）は、Ctrl+C で停止の印を立て、イベントループがフィルタを外して戻るのを待つ。

use std::fmt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use morote_core::config::{Config, DEFAULT_CONFIG_TOML, InputMethod};
use morote_core::layout::nicola;
use morote_core::session::Session;
use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

use crate::backend::{
    Command, ExitReason, InputBackend, NoObserver, OpenError, RunContext, StateObserver,
};
use crate::hook::HookBackend;
use crate::instance::{
    self, CONVERTER_MUTEX, InstanceError, InstanceGuard, STOP_EVENT, StopListener,
};
use crate::interception::{InterceptionBackend, default_library_path};
use crate::layout_install::{RegistryStore, is_admin, layout_is_loaded, registry_points_to_us};
use crate::logging::{self, LogTrace};
use crate::watcher;

/// 終了コード（contracts/cli.md）。
pub mod exit {
    pub const OK: u8 = 0;
    pub const UNEXPECTED: u8 = 1;
    pub const NO_INTERCEPTION: u8 = 3;
    pub const LAYOUT_NOT_ACTIVE: u8 = 4;
    pub const NOT_ADMIN: u8 = 5;
    /// ほかの Morote がすでに変換を動かしている（specs/002-tray-resident/contracts/cli-changes.md）
    pub const ALREADY_RUNNING: u8 = 6;
}

/// 起動の失敗の種類（specs/002-tray-resident/data-model.md §4）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartupErrorKind {
    /// ほかの Morote が変換を動かしている（FR-020）
    AlreadyRunning,
    /// Interception を使えない（FR-027）
    NoInterception,
    /// 独自レイアウトが有効でない、または再起動が要る
    LayoutNotActive,
    /// 想定していない失敗
    Unexpected,
}

impl StartupErrorKind {
    /// CLI の終了コード。
    pub fn exit_code(self) -> u8 {
        match self {
            Self::AlreadyRunning => exit::ALREADY_RUNNING,
            Self::NoInterception => exit::NO_INTERCEPTION,
            Self::LayoutNotActive => exit::LAYOUT_NOT_ACTIVE,
            Self::Unexpected => exit::UNEXPECTED,
        }
    }
}

/// 起動の失敗（specs/002-tray-resident/data-model.md §4）。打鍵の内容を含まない。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StartupError {
    pub kind: StartupErrorKind,
    /// 利用者への案内（何が足りず、どうすればよいか）
    pub message: String,
    /// ログに書く文（ファイルのパスなど、細かな内容を省いたもの）
    pub log: String,
}

impl StartupError {
    fn new(kind: StartupErrorKind, message: String) -> Self {
        Self {
            kind,
            log: message.clone(),
            message,
        }
    }
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for StartupError {}

/// 準備が済んだもの。`convert` に渡す。落とすと二重起動の印を手放す。
#[derive(Debug)]
pub struct Prepared {
    config: Config,
    config_path: Option<PathBuf>,
    backend: Box<dyn InputBackend + Send>,
    /// 起動の時点で利用者に知らせること（変換は続ける）
    notice: Option<String>,
    _instance: InstanceGuard,
}

impl Prepared {
    /// 起動の時点で利用者に知らせること。アイコン版は通知にする（ログには `prepare` が書いている）。
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// 入力の方式の名前（「バージョン情報」に出す）。
    pub fn backend_name(&self) -> &'static str {
        self.backend.name()
    }
}

/// 「バージョン情報」の文（アイコン版のメニュー）。版、入力の方式、管理者として動いているか、配布元と使用許諾を書く。
pub fn about_text(version: &str, backend: &str, admin: bool) -> String {
    let admin = if admin { "はい" } else { "いいえ" };
    format!(
        "Morote {version}\n\
         NICOLA 配列（親指シフト）のキー入力変換\n\n\
         入力の方式: {backend}\n\
         管理者として実行: {admin}\n\n\
         {repo}\n\
         MIT License",
        repo = env!("CARGO_PKG_REPOSITORY"),
    )
}

/// キーボードフックの方式で、管理者として動いていないときの案内（specs/004-keyboard-hook の FR-007）。
pub const NOT_ELEVATED_NOTICE: &str = "管理者として動いていないため、管理者として実行中のアプリには変換が効きません。\
     効かせるには、Morote を管理者として起動してください（導入手順の「管理者として起動する」）";

/// インストーラの停止の要求（`Global\Morote.Stop`）を待つ（specs/005-installer/research.md R-05）。
/// 待てなくても変換は続ける（インストーラは、止まらない Morote を強制的に終わらせる）。
pub fn listen_installer_stop(on_stop: impl FnOnce() + Send + 'static) -> Option<StopListener> {
    match instance::listen_stop(STOP_EVENT, on_stop) {
        Ok(listener) => Some(listener),
        Err(e) => {
            tracing::warn!(
                "インストーラの停止の要求を待てません（{e:?}）。インストーラで更新・削除するときは、Morote を終了してください"
            );
            None
        }
    }
}

/// 停止の要求（Ctrl+C、インストーラなど）。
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
///
/// レジストリ（導入したか）と、読み込まれているレイアウトの組で判断する。どちらかが食い違うのは、導入・削除の後にまだサインアウト（か再起動）していないとき。
fn check_layout() -> Result<(), String> {
    let registry = registry_points_to_us(&RegistryStore).map_err(|e| e.to_string())?;
    layout_guidance(registry, layout_is_loaded())
}

/// 導入の状態（レジストリ）と読み込みの状態から、案内を決める。
fn layout_guidance(registered: bool, loaded: bool) -> Result<(), String> {
    match (registered, loaded) {
        (true, true) => Ok(()),
        (true, false) => Err("独自レイアウトは導入済みですが、まだ読み込まれていません。サインアウトしてサインインし直すか、Windows を再起動してください".into()),
        (false, true) => Err("独自レイアウトは削除済みです。サインアウトしてサインインし直すか、Windows を再起動すると元のレイアウトに戻ります。使い続けるには、Morote を導入し直してください".into()),
        (false, false) => Err("独自レイアウトが導入されていません。Morote のインストーラで導入し直すか、管理者として morote layout install を実行してから、サインアウトしてサインインし直してください".into()),
    }
}

/// 既定の設定ファイルの場所（`%APPDATA%\Morote\config.toml`。contracts/config-file.md の「所在」）。
pub fn default_config_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("Morote").join("config.toml"))
}

/// 既定の内容で設定ファイルを作る（フォルダも作る）。作れなければログに書く。作れたら `true`。
pub fn create_default_config(path: &std::path::Path) -> bool {
    let created = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(path, DEFAULT_CONFIG_TOML));
    match created {
        Ok(()) => {
            tracing::info!(path = %path.display(), "既定の設定ファイルを作りました");
            true
        }
        Err(e) => {
            tracing::warn!(path = %path.display(), "既定の設定ファイルを作れません: {e}");
            false
        }
    }
}

/// 起動時に設定を読む。ファイルがなければフォルダと既定のファイルを作る（FR-019）。
/// 誤りがあれば、既定の設定で動く（FR-021）。
fn load_config(path: &std::path::Path) -> Config {
    if !path.exists() {
        create_default_config(path);
        return Config::default();
    }
    match watcher::load(path) {
        Ok(config) => {
            tracing::info!(path = %path.display(), "設定ファイルを読みました");
            config
        }
        Err(message) => {
            tracing::warn!("設定ファイルに誤りがあります。既定の設定で動きます: {message}");
            Config::default()
        }
    }
}

/// 起動を記録し、準備をする（CLI 版・アイコン版の共通）。ログは呼び出し側で始めておく。
///
/// 設定を読み、二重起動でないこと、入出力の方式を使えること（Interception の方式では DLL とドライバ）、
/// 独自レイアウトが有効であることを、この順に確かめる。
pub fn prepare(
    config_path: Option<PathBuf>,
    logs: Option<&std::path::Path>,
) -> Result<Prepared, StartupError> {
    let config_path = config_path.or_else(default_config_path);
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        config = %config_path.as_deref().map_or("（なし）".into(), |p| p.display().to_string()),
        logs = %logs.map_or("（なし）".into(), |p| p.display().to_string()),
        "起動しました"
    );
    let config = match &config_path {
        Some(path) => load_config(path),
        None => {
            tracing::warn!("設定ファイルの場所（%APPDATA%）が分かりません。既定の設定で動きます");
            Config::default()
        }
    };
    let instance = instance::acquire(CONVERTER_MUTEX).map_err(|e| match e {
        InstanceError::AlreadyRunning => {
            StartupError::new(StartupErrorKind::AlreadyRunning, e.to_string())
        }
        InstanceError::Os(_) => StartupError::new(StartupErrorKind::Unexpected, e.to_string()),
    })?;
    let backend: Box<dyn InputBackend + Send> = match config.input.method {
        InputMethod::Interception => {
            let Some(dll) = default_library_path() else {
                return Err(StartupError::new(
                    StartupErrorKind::Unexpected,
                    "実行ファイルの場所が分かりません".into(),
                ));
            };
            let backend = InterceptionBackend::open(&dll).map_err(|e| StartupError {
                kind: StartupErrorKind::NoInterception,
                message: e.to_string(),
                log: format!("入出力の方式を開けません（{}）", kind_of(&e)),
            })?;
            Box::new(backend)
        }
        // Interception の DLL とドライバは使わないので、確かめない（004 の FR-002）
        InputMethod::Hook => Box::new(HookBackend::new()),
    };
    check_layout()
        .map_err(|message| StartupError::new(StartupErrorKind::LayoutNotActive, message))?;
    let notice = (config.input.method == InputMethod::Hook && !is_admin()).then(|| {
        tracing::warn!("{NOT_ELEVATED_NOTICE}");
        NOT_ELEVATED_NOTICE.to_owned()
    });
    Ok(Prepared {
        config,
        config_path,
        backend,
        notice,
        _instance: instance,
    })
}

/// 変換を動かす（CLI 版・アイコン版の共通）。停止の印か緊急脱出、回復できないエラーで戻る。
///
/// 設定ファイルを監視し、`commands` の要求を処理し、状態が変わるたびに `observer` に知らせる。
/// 設定ファイルの誤りは、ログに書いてから `on_config_error` に渡す（監視のスレッドから呼ばれる）。
pub fn convert(
    prepared: Prepared,
    commands: &Receiver<Command>,
    observer: &dyn StateObserver,
    stop: &AtomicBool,
    on_config_error: watcher::ErrorHandler,
) -> ExitReason {
    let Prepared {
        config,
        config_path,
        mut backend,
        notice: _,
        _instance,
    } = prepared;
    let mut session = Session::new(&config, nicola(), Box::new(LogTrace::default()));
    // 設定ファイルの監視（FR-020）。監視できなくても変換は続ける
    let (config_sender, configs) = std::sync::mpsc::channel::<Config>();
    let _watcher = config_path.as_ref().and_then(|path| {
        watcher::watch(path.clone(), config.clone(), config_sender, on_config_error)
            .inspect_err(|e| {
                tracing::warn!(
                    "設定ファイルを監視できません。変更は再起動するまで反映されません: {e}"
                )
            })
            .ok()
    });
    tracing::info!(backend = backend.name(), "変換を始めます");
    let reason = backend.run(
        &mut session,
        RunContext {
            configs: &configs,
            commands,
            observer,
            stop,
        },
    );
    match &reason {
        ExitReason::EmergencyExit => tracing::info!("緊急脱出のキー操作で終わります"),
        ExitReason::Stopped => tracing::info!("停止の要求で終わります"),
        ExitReason::Failed(message) => {
            tracing::error!("回復できないエラーのため終わります: {message}")
        }
    }
    reason
}

/// 終わった理由の、CLI の終了コード。
pub fn exit_code_of(reason: &ExitReason) -> u8 {
    match reason {
        ExitReason::EmergencyExit | ExitReason::Stopped => exit::OK,
        ExitReason::Failed(_) => exit::UNEXPECTED,
    }
}

/// `morote run`（CLI 版）。
pub fn run(config_path: Option<PathBuf>) -> ExitCode {
    // 戻るときに落として、残りのログを書き出す
    let logging = logging::init_resident();
    let code = run_console(config_path, logging.dir.as_deref());
    tracing::info!(code, "終了しました");
    ExitCode::from(code)
}

/// CLI 版の準備と変換。終了コードを返す。
fn run_console(config_path: Option<PathBuf>, logs: Option<&std::path::Path>) -> u8 {
    let prepared = match prepare(config_path, logs) {
        Ok(p) => p,
        Err(e) => {
            // ログは標準エラー出力にも出る。ログに書く文が案内と違うときは、案内も出す
            tracing::error!("{}", e.log);
            if e.log != e.message {
                eprintln!("morote: {}", e.message);
            }
            return e.kind.exit_code();
        }
    };

    // SAFETY: 関数は static で、プロセスの終わりまで有効。
    if unsafe { SetConsoleCtrlHandler(Some(on_console_control), 1) } == 0 {
        tracing::warn!("Ctrl+C の処理を設定できませんでした");
    }
    let _installer_stop = listen_installer_stop(|| STOP.store(true, Ordering::SeqCst));
    let toggle = prepared
        .config
        .toggle
        .keys
        .iter()
        .map(|k| k.name().unwrap_or("?"))
        .collect::<Vec<_>>()
        .join(" + ");
    eprintln!("  切替（素通しと変換）: {toggle}");
    eprintln!("  緊急脱出: LeftCtrl + RightCtrl + Esc（このコンソールで Ctrl+C でも終了します）");
    // CLI には要求を送る画面がない
    let (_command_sender, commands) = std::sync::mpsc::channel::<Command>();
    // 設定の誤りはログ（標準エラー出力にも出る）だけで知らせる
    let reason = convert(prepared, &commands, &NoObserver, &STOP, Box::new(|_| {}));
    FINISHED.store(true, Ordering::SeqCst);
    exit_code_of(&reason)
}

/// ログ用の、開けなかった理由の種類（パスなどの細かな内容はログに出さない）。
fn kind_of(e: &OpenError) -> &'static str {
    match e {
        OpenError::LibraryNotFound { .. } => "DLL がない",
        OpenError::MissingFunction { .. } => "関数がない",
        OpenError::DriverNotLoaded => "ドライバが読み込まれていない",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    /// 「バージョン情報」には、版、入力の方式、管理者かどうか、配布元、使用許諾が並ぶ。
    fn about_text_lists_version_and_environment() {
        let text = about_text("0.1.0-alpha.7", "キーボードフック", true);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Morote 0.1.0-alpha.7");
        assert!(lines.contains(&"入力の方式: キーボードフック"));
        assert!(lines.contains(&"管理者として実行: はい"));
        assert!(lines.contains(&"https://github.com/h-uchiy/Morote"));
        assert!(lines.contains(&"MIT License"));
        let text = about_text("1.0.0", "Interception", false);
        assert!(text.contains("管理者として実行: いいえ"));
    }

    #[test]
    /// 起動の失敗の種類ごとの終了コード（specs/002-tray-resident/data-model.md §4）。
    fn startup_error_kinds_map_to_exit_codes() {
        assert_eq!(StartupErrorKind::AlreadyRunning.exit_code(), 6);
        assert_eq!(StartupErrorKind::NoInterception.exit_code(), 3);
        assert_eq!(StartupErrorKind::LayoutNotActive.exit_code(), 4);
        assert_eq!(StartupErrorKind::Unexpected.exit_code(), 1);
    }

    #[test]
    /// 終わった理由の終了コード（エラーのときだけ 1）。
    fn exit_reasons_map_to_exit_codes() {
        assert_eq!(exit_code_of(&ExitReason::EmergencyExit), 0);
        assert_eq!(exit_code_of(&ExitReason::Stopped), 0);
        assert_eq!(exit_code_of(&ExitReason::Failed("x".into())), 1);
    }

    #[test]
    /// 導入・削除の後にサインアウトしていなければ「サインアウトか再起動」を案内する（contracts/cli.md の終了コード 4）。
    fn layout_guidance_asks_for_restart_when_registry_and_loaded_differ() {
        assert!(layout_guidance(true, true).is_ok());
        // サインアウトで足りる（specs/005-installer の research.md R-07）。再起動でもよい
        for message in [
            layout_guidance(true, false).unwrap_err(),
            layout_guidance(false, true).unwrap_err(),
        ] {
            assert!(message.contains("サインアウト"), "{message}");
            assert!(message.contains("再起動"), "{message}");
        }
        assert!(
            layout_guidance(false, false)
                .unwrap_err()
                .contains("layout install")
        );
    }
}
