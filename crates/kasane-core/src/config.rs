//! 設定（data-model.md §7、contracts/config-file.md）。
//!
//! この段階では型と既定値だけを持つ。設定ファイルの解析と検証（`parse_config`）は tasks.md T056 で作る。

use crate::key::PhysicalKey;

/// 設定ファイルの形式の版（data-model.md §7 `Config.version`）。
pub const CONFIG_VERSION: u32 = 1;

/// 既定の設定ファイルの内容（contracts/config-file.md の「形式」）。設定ファイルがないときにこの内容で作る（FR-019）。
pub const DEFAULT_CONFIG_TOML: &str = r#"# Kasane 設定ファイル
version = 1

[judge]
# 同時打鍵の判定時間（ミリ秒）。50〜200。
time_ms = 50
# 逐次打鍵の判定の係数 n（NICOLA 規格書 本文 5.5.2）。1.0〜10.0。
# 文字キー → 親指キー → 文字キーの解放 の順のとき、t1 > t2 × n なら逐次打鍵とする。
sequential_factor = 1.86

[thumb]
# 親指キーに使う物理キー。文字キー以外の物理キー名。
left = "Muhenkan"
right = "Henkan"

[toggle]
# 変換の有効・無効を切り替えるキー操作。同時に押す物理キー名を 2〜4 個。
keys = ["LeftCtrl", "RightCtrl", "F12"]

[log]
# true にすると、判定エンジンの状態遷移を詳細レベルで記録する（誤判定や暴走の調査用）。
# どのキーが押されたかと入力した文字は記録しない。記録するのはキーの種類（文字キー、親指キーなど）だけである。
debug = false
"#;

/// 設定全体（data-model.md §7 `Config`）。
#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    /// data-model.md §7 `Config.version`
    pub version: u32,
    pub judge: JudgeSettings,
    pub thumb: ThumbSettings,
    pub toggle: ToggleSettings,
    pub log: LogSettings,
}

/// `[judge]` の表。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct JudgeSettings {
    /// 判定時間（ミリ秒）。data-model.md §7 `Config.judge.time_ms`
    pub time_ms: u32,
    /// 逐次打鍵の判定の係数 n。data-model.md §7 `Config.judge.sequential_factor`
    pub sequential_factor: f64,
}

/// `[thumb]` の表。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ThumbSettings {
    /// data-model.md §7 `Config.thumb.left`
    pub left: PhysicalKey,
    /// data-model.md §7 `Config.thumb.right`
    pub right: PhysicalKey,
}

/// `[toggle]` の表。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ToggleSettings {
    /// data-model.md §7 `Config.toggle.keys`
    pub keys: Vec<PhysicalKey>,
}

/// `[log]` の表。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LogSettings {
    /// data-model.md §7 `Config.log.debug`
    pub debug: bool,
}

/// 判定エンジンが使う設定（data-model.md §5 `Judge.config`）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct JudgeConfig {
    /// 判定時間 T（マイクロ秒）
    pub time_us: u64,
    /// 逐次打鍵の判定の係数 n
    pub sequential_factor: f64,
    /// 左の親指キー
    pub left_thumb: PhysicalKey,
    /// 右の親指キー
    pub right_thumb: PhysicalKey,
}

impl Config {
    /// 判定エンジンが使う部分を取り出す。
    pub fn judge_config(&self) -> JudgeConfig {
        JudgeConfig {
            time_us: u64::from(self.judge.time_ms) * 1000,
            sequential_factor: self.judge.sequential_factor,
            left_thumb: self.thumb.left,
            right_thumb: self.thumb.right,
        }
    }
}

impl Default for Config {
    /// 既定値（data-model.md §7 の「既定値」）。`DEFAULT_CONFIG_TOML` と一致することはテストで確かめる。
    fn default() -> Self {
        let key =
            |name| PhysicalKey::from_name(name).expect("既定の設定の物理キー名は対応表にある");
        Self {
            version: CONFIG_VERSION,
            judge: JudgeSettings {
                time_ms: 50,
                sequential_factor: 1.86,
            },
            thumb: ThumbSettings {
                left: key("Muhenkan"),
                right: key("Henkan"),
            },
            toggle: ToggleSettings {
                keys: vec![key("LeftCtrl"), key("RightCtrl"), key("F12")],
            },
            log: LogSettings { debug: false },
        }
    }
}

impl Default for JudgeConfig {
    fn default() -> Self {
        Config::default().judge_config()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    /// 既定の判定時間は 50 ミリ秒で、親指キーは無変換・変換である。
    fn default_judge_time_is_50ms() {
        let config = JudgeConfig::default();
        assert_eq!(config.time_us, 50_000);
        assert_eq!(
            config.left_thumb,
            PhysicalKey::from_name("Muhenkan").unwrap()
        );
        assert_eq!(
            config.right_thumb,
            PhysicalKey::from_name("Henkan").unwrap()
        );
    }
}
