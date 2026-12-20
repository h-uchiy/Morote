//! 入出力の方式のトレイト（tasks.md T035、research.md R-14）。
//!
//! キー入力を受け取って送り返す方式（MVP は Interception 版だけ）を、常駐部の中で差し替えられるようにする。
//! 方式は自分のイベントループを持ち、受け取ったキーを `Session` に渡し、返ってきた `RawStroke` を送る。
//! ループの形は方式ごとに違う（Interception 版は「期限まで待って受け取る」、将来のキーフック型は「OS から呼ばれる」）ので、
//! トレイトは受信の 1 回ごとではなく、ループ全体（`run`）を単位にする。
//! 方式の型（Interception のデバイス番号やストロークなど）は、このトレイトの外に出さない。

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;

use kasane_core::config::Config;
use kasane_core::session::Session;

/// 方式を開けなかった理由（FR-027）。利用者に、どうすればよいかを案内する。
#[derive(Debug)]
pub enum OpenError {
    /// 方式の DLL が見つからない、または読み込めない
    LibraryNotFound { path: PathBuf, code: u32 },
    /// DLL に必要な関数がない（版が違う、または別の DLL）
    MissingFunction { path: PathBuf, name: &'static str },
    /// ドライバが導入されていない、または読み込まれていない
    DriverNotLoaded,
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LibraryNotFound { path, code } => write!(
                f,
                "{} を読み込めません（エラー {code}）。Interception の配布物の library\\x64\\interception.dll を、kasane.exe と同じフォルダに置いてください",
                path.display()
            ),
            Self::MissingFunction { path, name } => write!(
                f,
                "{} に関数 {name} がありません。Interception の配布物の library\\x64\\interception.dll を置き直してください",
                path.display()
            ),
            Self::DriverNotLoaded => write!(
                f,
                "Interception のドライバが読み込まれていません。Interception の install-interception.exe /install を管理者として実行し、Windows を再起動してください。\
                 導入したのに読み込まれない場合は、Windows のドライバの署名の方針により使えない可能性があります"
            ),
        }
    }
}

impl std::error::Error for OpenError {}

/// ループが終わった理由。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ExitReason {
    /// 緊急脱出のキー操作（FR-024）
    EmergencyExit,
    /// 停止の要求（Ctrl+C、サービスの停止など。`RunContext::stop`）
    Stopped,
    /// 回復できないエラー。送ったまま解放していないキーの解放は、方式の側で送り終えている（憲章 原則 I）
    Failed(String),
}

/// ループに渡すもの。
#[derive(Debug)]
pub struct RunContext<'a> {
    /// 新しい設定（設定ファイルの再読み込み。FR-022）
    #[allow(dead_code)] // 設定の切替（tasks.md T057）で読む
    pub configs: &'a Receiver<Config>,
    /// `true` になったら、送ったまま解放していないキーの解放を送ってから `ExitReason::Stopped` で戻る
    pub stop: &'a AtomicBool,
}

/// 入出力の方式。
pub trait InputBackend {
    /// 方式の名前（ログ用）。
    fn name(&self) -> &'static str;

    /// ループを動かす。戻るときは、フィルタやフックを外し、キー入力が OS に通常どおり届く状態に戻しておく。
    fn run(&mut self, session: &mut Session, context: RunContext<'_>) -> ExitReason;
}
