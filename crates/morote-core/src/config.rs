//! 設定（data-model.md §7、contracts/config-file.md）。
//!
//! 設定の型と既定値、設定ファイルの解析と検証（`parse_config`、tasks.md T056）。
//! ファイルの読み込みは呼び出し側が行う（憲章 原則 II）。

use std::fmt;
use std::ops::Range;

use serde::Deserialize;
use toml::Spanned;

use crate::chord::EMERGENCY_KEYS;
use crate::key::PhysicalKey;

/// 設定ファイルの形式の版（data-model.md §7 `Config.version`）。
pub const CONFIG_VERSION: u32 = 1;

/// 既定の設定ファイルの内容（contracts/config-file.md の「形式」）。設定ファイルがないときにこの内容で作る（FR-019）。
pub const DEFAULT_CONFIG_TOML: &str = r#"# Morote 設定ファイル
version = 1

[judge]
# 同時打鍵の判定時間（ミリ秒）。50〜200。
time_ms = 50
# 逐次打鍵の判定の係数 n（NICOLA 規格書 本文 5.5.2）。1.0〜10.0。
# 文字キー → 親指キー → 文字キーの解放 の順のとき、t1 > t2 × n なら逐次打鍵とする。
sequential_factor = 1.86
# 判定時間を過ぎても同時打鍵とみなす方式。
#   "off"         : NICOLA 規格書どおり。
#   "thumb_first" : 親指キーを押している間は、後から押した文字キーをすべてシフト面にする。
#                   thumb.single_stroke = false のときだけ使える。
#   "char_first"  : 文字キーを押している間に押した親指キーと、何秒たっていても組む。
#                   単独打鍵の文字は、文字キーを離すか次のキーを押したときに入力され、リピートしない。
#   "both"        : "thumb_first" と "char_first" の両方。thumb.single_stroke = false のときだけ使える。
unlimited = "off"

[thumb]
# 親指キーに使う物理キー。文字キー以外の物理キー名。
left = "Muhenkan"
right = "Henkan"
# false にすると、親指キーを単独で打鍵しても何も届けない（親指キーをシフト専用にする）。
# 変換・無変換は、IME の設定でスペースキーなどに割り当てて使う。
single_stroke = true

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
    /// 判定時間を過ぎても同時打鍵とみなす方式（specs/003-dedicated-thumb-shift の FR-003）
    pub unlimited: Unlimited,
}

/// 判定時間を過ぎても同時打鍵とみなす方式（specs/003-dedicated-thumb-shift の FR-003、plan.md「設計」）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Unlimited {
    /// NICOLA 規格書どおり（連続シフトなし）
    #[default]
    Off,
    /// 親指キーが先のとき無限: 押し続けている親指キーを、後から押した文字キーとも組ませる（連続シフト）
    ThumbFirst,
    /// 文字キーが先のとき無限: 文字キーの判定待ちに期限を設けない
    CharFirst,
    /// どちらが先でも無限: `ThumbFirst` と `CharFirst` の両方
    Both,
}

impl Unlimited {
    /// 設定ファイルに書く名前から。
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "off" => Some(Self::Off),
            "thumb_first" => Some(Self::ThumbFirst),
            "char_first" => Some(Self::CharFirst),
            "both" => Some(Self::Both),
            _ => None,
        }
    }

    /// 親指キーが先のとき無限か（連続シフトを使うか）。
    pub fn thumb_first(self) -> bool {
        matches!(self, Self::ThumbFirst | Self::Both)
    }

    /// 文字キーが先のとき無限か（文字キーの判定待ちに期限を設けないか）。
    pub fn char_first(self) -> bool {
        matches!(self, Self::CharFirst | Self::Both)
    }
}

/// `[thumb]` の表。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ThumbSettings {
    /// data-model.md §7 `Config.thumb.left`
    pub left: PhysicalKey,
    /// data-model.md §7 `Config.thumb.right`
    pub right: PhysicalKey,
    /// 親指キーの単独打鍵を届けるか（specs/003-dedicated-thumb-shift の FR-001）
    pub single_stroke: bool,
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
    /// 親指キーの単独打鍵を届けるか（`false` なら、単独打鍵と判定した親指キーは何も届けない）
    pub thumb_single_stroke: bool,
    /// 判定時間を過ぎても同時打鍵とみなす方式
    pub unlimited: Unlimited,
}

impl Config {
    /// 判定エンジンが使う部分を取り出す。
    pub fn judge_config(&self) -> JudgeConfig {
        JudgeConfig {
            time_us: u64::from(self.judge.time_ms) * 1000,
            sequential_factor: self.judge.sequential_factor,
            left_thumb: self.thumb.left,
            right_thumb: self.thumb.right,
            thumb_single_stroke: self.thumb.single_stroke,
            unlimited: self.judge.unlimited,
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
                unlimited: Unlimited::Off,
            },
            thumb: ThumbSettings {
                left: key("Muhenkan"),
                right: key("Henkan"),
                single_stroke: true,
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

/// 設定ファイルの誤り（FR-021）。行番号・列番号（1 から数える）と、利用者向けの日本語の説明を持つ。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ConfigError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} 行 {} 列: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for ConfigError {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    version: Option<Spanned<i64>>,
    judge: Option<RawJudge>,
    thumb: Option<RawThumb>,
    toggle: Option<RawToggle>,
    log: Option<RawLog>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawJudge {
    time_ms: Option<Spanned<i64>>,
    sequential_factor: Option<Spanned<f64>>,
    unlimited: Option<Spanned<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawThumb {
    left: Option<Spanned<String>>,
    right: Option<Spanned<String>>,
    single_stroke: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawToggle {
    keys: Option<Spanned<Vec<Spanned<String>>>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLog {
    debug: Option<bool>,
}

/// 設定ファイルの文字列を解析・検証する（contracts/config-file.md の「規則」、data-model.md §7）。
/// 誤りがあれば、最初の誤りを返す（設定全体を採用しない）。
pub fn parse_config(text: &str) -> Result<Config, ConfigError> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let at = |span: Range<usize>, message: String| error_at(text, span.start, message);
    let raw: RawConfig = toml::from_str(text).map_err(|e| {
        let start = e.span().map_or(0, |s| s.start);
        error_at(
            text,
            start,
            format!(
                "設定ファイルの書き方に誤りがあります（{}）",
                e.message().trim()
            ),
        )
    })?;
    let mut config = Config::default();

    let Some(version) = raw.version else {
        return Err(at(
            0..0,
            "version がありません。先頭に version = 1 と書いてください".into(),
        ));
    };
    if *version.get_ref() != i64::from(CONFIG_VERSION) {
        return Err(at(
            version.span(),
            format!("知らない版です（version = {CONFIG_VERSION} にしてください）"),
        ));
    }

    let mut unlimited_span = 0..0;
    if let Some(judge) = raw.judge {
        if let Some(time) = judge.time_ms {
            let value = *time.get_ref();
            if !(50..=200).contains(&value) {
                return Err(at(
                    time.span(),
                    "judge.time_ms は 50〜200 にしてください".into(),
                ));
            }
            config.judge.time_ms = value as u32;
        }
        if let Some(factor) = judge.sequential_factor {
            let value = *factor.get_ref();
            if !(1.0..=10.0).contains(&value) {
                return Err(at(
                    factor.span(),
                    "judge.sequential_factor は 1.0〜10.0 にしてください".into(),
                ));
            }
            config.judge.sequential_factor = value;
        }
        if let Some(unlimited) = judge.unlimited {
            let Some(value) = Unlimited::from_name(unlimited.get_ref()) else {
                return Err(at(
                    unlimited.span(),
                    format!(
                        "judge.unlimited の「{}」は知らない値です（\"off\"、\"thumb_first\"、\"char_first\"、\"both\" のどれかにしてください）",
                        unlimited.get_ref()
                    ),
                ));
            };
            unlimited_span = unlimited.span();
            config.judge.unlimited = value;
        }
    }

    if let Some(thumb) = raw.thumb {
        if let Some(single_stroke) = thumb.single_stroke {
            config.thumb.single_stroke = single_stroke;
        }
        let mut right_span = None;
        for (field, slot, name) in [
            (thumb.left, &mut config.thumb.left, "thumb.left"),
            (thumb.right, &mut config.thumb.right, "thumb.right"),
        ] {
            let Some(field) = field else { continue };
            let key = physical_key(text, &field)?;
            if key.is_char_key() {
                return Err(at(
                    field.span(),
                    format!("{name} に文字キーは使えません（「{}」）", field.get_ref()),
                ));
            }
            if name == "thumb.right" {
                right_span = Some(field.span());
            }
            *slot = key;
        }
        if config.thumb.left == config.thumb.right {
            return Err(at(
                right_span.unwrap_or(0..0),
                "thumb.left と thumb.right は別のキーにしてください".into(),
            ));
        }
    }

    // FR-004: 親指キーが先のときを無限にする方式は、単独打鍵を届けない設定のときだけ使える
    // （単独打鍵を届けると、変換・無変換をいつ届けるかが決まらないため）。
    if config.judge.unlimited.thumb_first() && config.thumb.single_stroke {
        return Err(at(
            unlimited_span,
            "judge.unlimited を \"thumb_first\" か \"both\" にするには、thumb.single_stroke = false にしてください".into(),
        ));
    }

    if let Some(toggle) = raw.toggle
        && let Some(keys) = toggle.keys
    {
        let span = keys.span();
        let names = keys.into_inner();
        if !(2..=4).contains(&names.len()) {
            return Err(at(
                span,
                "toggle.keys には 2〜4 個のキーを書いてください".into(),
            ));
        }
        let mut parsed = Vec::with_capacity(names.len());
        for name in &names {
            let key = physical_key(text, name)?;
            if parsed.contains(&key) {
                return Err(at(
                    name.span(),
                    format!(
                        "toggle.keys に同じキーが 2 回あります（「{}」）",
                        name.get_ref()
                    ),
                ));
            }
            parsed.push(key);
        }
        let all_emergency = EMERGENCY_KEYS.iter().all(|k| parsed.contains(k));
        let only_emergency = parsed.iter().all(|k| EMERGENCY_KEYS.contains(k));
        if all_emergency || only_emergency {
            return Err(at(
                span,
                "toggle.keys が緊急脱出のキー操作（LeftCtrl + RightCtrl + Esc）と重なっています。\
                 緊急脱出のキーをすべて含めることも、その一部だけにすることもできません"
                    .into(),
            ));
        }
        config.toggle.keys = parsed;
    }

    if let Some(log) = raw.log
        && let Some(debug) = log.debug
    {
        config.log.debug = debug;
    }
    Ok(config)
}

fn physical_key(text: &str, name: &Spanned<String>) -> Result<PhysicalKey, ConfigError> {
    PhysicalKey::from_name(name.get_ref()).ok_or_else(|| {
        error_at(
            text,
            name.span().start,
            format!("物理キー名「{}」は知らない名前です", name.get_ref()),
        )
    })
}

/// バイト位置から行番号・列番号（どちらも 1 から。列は文字で数える）を求める。
fn error_at(text: &str, offset: usize, message: String) -> ConfigError {
    let offset = offset.min(text.len());
    let before = &text[..text.floor_char_boundary(offset)];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    ConfigError {
        line,
        column,
        message,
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
