//! 設定ファイルの監視（tasks.md T058、research.md R-09、FR-020、FR-021）。
//!
//! フォルダを監視し（エディタは保存のときにファイルを置き換えることがある）、通知が 100 ms 来なくなってから読む。
//! 解析できなければ 200 ms 後に読み直し、2 回とも失敗したら誤りをログに記録する。有効な設定だけをチャネルで送る。
//! メインループは、次に起きたとき（キーイベント、期限、待ち時間の上限 200 ms）に反映する。

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use morote_core::config::{Config, parse_config};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};

/// 通知が来なくなってから読むまでの時間。
const QUIET: Duration = Duration::from_millis(100);
/// 解析できなかったときに読み直すまでの時間。
const RETRY: Duration = Duration::from_millis(200);

/// 監視を続けている間、持っておく（落とすと監視が止まる）。
#[derive(Debug)]
pub struct ConfigWatcher {
    _watcher: RecommendedWatcher,
}

/// 設定ファイルを読んで解析する。誤りは利用者向けの説明にする。
pub fn load(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("{} を読めません: {e}", path.display()))?;
    parse_config(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// 設定ファイルの誤りを受け取る関数（監視のスレッドから呼ぶ）。誤りの説明には、ファイルの場所を含めない。
pub type ErrorHandler = Box<dyn Fn(&str) + Send>;

/// `path` の設定ファイルの監視を始める。新しい有効な設定は `sender` に送る。`last` は今使っている設定。
/// 誤りがあれば、ログに書いてから `on_error` を呼ぶ（アイコン版は通知にする。CLI 版は何もしない）。
pub fn watch(
    path: PathBuf,
    last: Config,
    sender: Sender<Config>,
    on_error: ErrorHandler,
) -> notify::Result<ConfigWatcher> {
    let (events, received) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(events)?;
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    watcher.watch(&dir, RecursiveMode::NonRecursive)?;
    std::thread::Builder::new()
        .name("config-watcher".into())
        .spawn(move || run(&path, last, &received, &sender, &on_error))
        .map_err(|e| notify::Error::generic(&e.to_string()))?;
    Ok(ConfigWatcher { _watcher: watcher })
}

fn run(
    path: &Path,
    mut last: Config,
    received: &Receiver<notify::Result<notify::Event>>,
    sender: &Sender<Config>,
    on_error: &ErrorHandler,
) {
    // 動いている入出力の方式。動いている間は変えない（specs/004-keyboard-hook の FR-008）
    let running = last.input;
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase());
    let concerns = |event: &notify::Event| {
        event
            .paths
            .iter()
            .any(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()) == name)
    };
    loop {
        // 設定ファイルに関わる通知を待つ
        match received.recv() {
            Ok(Ok(event)) if concerns(&event) => {}
            Ok(Ok(_)) => continue,
            Ok(Err(e)) => {
                tracing::warn!("設定ファイルの監視でエラーが起きました: {e}");
                continue;
            }
            Err(_) => return,
        }
        // 通知が来なくなるまで待つ（書き込みの途中で読まない）
        loop {
            match received.recv_timeout(QUIET) {
                Ok(_) => continue,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        let result = load(path).or_else(|_| {
            std::thread::sleep(RETRY);
            load(path)
        });
        match result {
            Ok(config) if config == last => {}
            Ok(config) => {
                if config.input != last.input && config.input != running {
                    tracing::info!(
                        "入出力の方式（input.method）の変更は、Morote を起動し直すと反映されます"
                    );
                }
                tracing::info!("設定を反映しました");
                last = config.clone();
                if sender.send(config).is_err() {
                    return;
                }
            }
            Err(message) => {
                tracing::warn!("設定ファイルに誤りがあります。直前の設定のまま動きます: {message}");
                let prefix = format!("{}: ", path.display());
                on_error(message.strip_prefix(&prefix).unwrap_or(&message));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("morote-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    /// 保存すると、1 秒以内に新しい設定が届く。誤りのある内容は届かない（SC-003、FR-021）。
    fn sends_valid_configs_only() {
        let dir = temp_dir("watch");
        let path = dir.join("config.toml");
        std::fs::write(&path, morote_core::config::DEFAULT_CONFIG_TOML).unwrap();
        let (sender, configs) = std::sync::mpsc::channel();
        let _watcher = watch(
            path.clone(),
            Config::default(),
            sender,
            Box::new(|_: &str| {}),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(100));

        std::fs::write(&path, "version = 1\n[judge]\ntime_ms = 999\n").unwrap();
        assert!(
            configs.recv_timeout(Duration::from_millis(800)).is_err(),
            "誤りのある設定は送らない"
        );

        std::fs::write(&path, "version = 1\n[judge]\ntime_ms = 120\n").unwrap();
        let config = configs
            .recv_timeout(Duration::from_secs(1))
            .expect("1 秒以内に届く");
        assert_eq!(config.judge.time_ms, 120);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    /// 誤りのときだけ、誤りの説明（ファイルの場所を除いたもの）が呼び出し側に届く
    /// （specs/002-tray-resident/tasks.md T023。アイコン版はこれを通知にする）。
    fn reports_errors_to_caller() {
        let dir = temp_dir("errors");
        let path = dir.join("config.toml");
        std::fs::write(&path, morote_core::config::DEFAULT_CONFIG_TOML).unwrap();
        let (sender, configs) = std::sync::mpsc::channel();
        let (error_sender, errors) = std::sync::mpsc::channel::<String>();
        let _watcher = watch(
            path.clone(),
            Config::default(),
            sender,
            Box::new(move |message: &str| {
                let _ = error_sender.send(message.to_owned());
            }),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(100));

        std::fs::write(&path, "version = 1\n[judge]\ntime_ms = 120\n").unwrap();
        configs
            .recv_timeout(Duration::from_secs(1))
            .expect("有効な設定が届く");
        assert!(
            errors.recv_timeout(Duration::from_millis(300)).is_err(),
            "有効な設定では呼ばれない"
        );

        std::fs::write(&path, "version = 1\n[judge]\ntime_ms = 999\n").unwrap();
        let message = errors
            .recv_timeout(Duration::from_secs(2))
            .expect("誤りが届く");
        assert!(message.contains("3 行"), "{message}");
        assert!(
            !message.contains("config.toml"),
            "場所は含めない: {message}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    /// 誤りの説明には、ファイルの場所と行番号が付く。
    fn load_reports_position() {
        let dir = temp_dir("load");
        let path = dir.join("config.toml");
        std::fs::write(&path, "version = 1\n[judge]\ntime_ms = 10\n").unwrap();
        let message = load(&path).unwrap_err();
        assert!(message.contains("3 行"), "{message}");
        assert!(message.contains("config.toml"), "{message}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
