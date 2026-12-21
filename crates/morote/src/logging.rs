//! ログ（tasks.md T063、research.md R-10、data-model.md §9）。
//!
//! `%LOCALAPPDATA%\Morote\logs\` に日ごとのファイルを書き、7 日分を残す。CLI 版は標準エラー出力にも出す（コンソールから起動したときに見える）。
//! どちらも別スレッドで書く（`non_blocking`）。キー処理の経路でファイルやコンソールへの書き込みを待たないため（憲章 原則 V）。
//! コンソールで文字を選択している間は書き込みが止まるが、そのときもキー処理は止まらない（書けなかった分は捨てる）。
//!
//! 打鍵の内容（物理キー、文字）は、どのレベルでも記録しない（FR-026）。
//! 判定の状態遷移の記録（`TraceEvent`）は、設定の `log.debug` が真のときだけ DEBUG で書く。

use std::io::IsTerminal;
use std::path::PathBuf;

use morote_core::trace::{TraceEvent, TraceSink};
use tracing::Level;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// 判定の状態遷移の記録のターゲット。このターゲットだけ DEBUG を通す。
const TRACE_TARGET: &str = "morote::trace";
/// 残すログファイルの数（日数）。
const KEEP_DAYS: usize = 7;

/// ログの書き出しを続けるための値。落とすと、残りを書き出してから書き出しのスレッドを止める。
#[derive(Debug)]
pub struct Logging {
    _guards: Vec<WorkerGuard>,
    /// ログファイルのフォルダ。ファイルに書けないときは `None`
    pub dir: Option<PathBuf>,
}

/// ログファイルのフォルダ（`%LOCALAPPDATA%\Morote\logs`）。
pub fn log_dir() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(local).join("Morote").join("logs"))
}

/// 常駐部（CLI 版）のログを始める。ファイルに書けなくても、標準エラー出力には出す。
pub fn init_resident() -> Logging {
    init(true)
}

/// アイコン版のログを始める。標準エラー出力がないので、ファイルにだけ書く（specs/002-tray-resident/research.md R-12）。
pub fn init_tray() -> Logging {
    init(false)
}

/// ログを始める。`console` が真なら、標準エラー出力にも出す。
fn init(console: bool) -> Logging {
    let filter = Targets::new()
        .with_default(Level::INFO)
        .with_target(TRACE_TARGET, Level::DEBUG);
    let mut guards = Vec::new();

    let mut file_error = None;
    let file = log_dir().and_then(|dir| {
        let appender = RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .filename_prefix("morote")
            .filename_suffix("log")
            .max_log_files(KEEP_DAYS)
            .build(&dir)
            .inspect_err(|e| file_error = Some(e.to_string()))
            .ok()?;
        let (writer, guard) = tracing_appender::non_blocking(appender);
        guards.push(guard);
        Some((dir, writer))
    });
    let (dir, file_layer) = match file {
        Some((dir, writer)) => (
            Some(dir),
            Some(
                fmt::layer()
                    .with_writer(writer)
                    .with_ansi(false)
                    .with_target(false),
            ),
        ),
        None => (None, None),
    };

    // 標準エラー出力がない（コンソールなしで起動した）ときは、書き込みが失敗して捨てられるだけ
    let console_layer = console.then(|| {
        let ansi = std::io::stderr().is_terminal();
        let (writer, guard) = tracing_appender::non_blocking(std::io::stderr());
        guards.push(guard);
        fmt::layer()
            .with_writer(writer)
            .with_ansi(ansi)
            .with_target(false)
    });

    tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(console_layer)
        .init();
    if let Some(e) = file_error {
        tracing::warn!("ログファイルを作れません: {e}");
    }
    Logging {
        _guards: guards,
        dir,
    }
}

/// 常駐部以外のコマンド（`morote layout ...`）のログ。標準エラー出力にだけ出す。
pub fn init_command() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_target(false)
        .init();
}

/// 判定の状態遷移の記録を DEBUG で書く `TraceSink`。`log.debug` が偽のときは何もしない。
#[derive(Debug, Default)]
pub struct LogTrace {
    enabled: bool,
}

impl TraceSink for LogTrace {
    fn record(&mut self, event: &TraceEvent) {
        if self.enabled {
            // `TraceEvent` は物理キーも文字も持たない（data-model.md §10）
            tracing::debug!(target: TRACE_TARGET, "{event:?}");
        }
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}
