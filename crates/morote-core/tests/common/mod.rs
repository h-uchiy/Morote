//! 判定テストの補助（contracts/engine-api.md の「テストの形式」）。
//!
//! 判定のテストは「時刻・入力 → 期待する出力」の表として書く（憲章 原則 III）。書式:
//!
//! ```text
//! # 判定時間 T = 50ms, n = 1.86     ← `#` から行末まではコメント
//! #  時刻(ms)  入力              →  出力
//!    0        Press C01
//!   20        Press Muhenkan                         （全角の括弧の中はコメント）
//!   40        (期限)             →  Stroke(C01, left, Press)
//!   60        Release C01        →  Stroke(C01, left, Release)
//!   70        Press Esc          →  Pass(Esc, Press)
//!   80        Release Muhenkan   →  （なし）
//! ```
//!
//! - 入力は `Press <名前>`、`Release <名前>`、`(期限)`（`on_timer` を呼ぶ）のいずれか。名前は `key` モジュールの物理キー名。
//! - 出力は `Stroke(<位置コード>, <面の名前>, <Press|Release>)` と `Pass(<名前>, <Press|Release>)` を空白で区切って並べる。
//!   `→` がない行、または `→` の後に出力がない行は「出力なし」を期待する。
//! - 時刻はミリ秒で書き、マイクロ秒に変換する。小数（例: `20.5`）も書ける。

#![allow(dead_code)]

use morote_core::key::{KeyAction, KeyEvent, PhysicalKey, Timestamp};

/// 表の 1 行。
#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    /// 行番号（1 から。失敗の報告に使う）
    pub line: usize,
    pub time: Timestamp,
    pub input: Input,
    pub expected: Vec<Expected>,
}

/// 入力。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    /// キーイベント（`Judge::on_event` に渡す）
    Key(KeyEvent),
    /// 期限（`Judge::on_timer` に渡す）
    Timer,
}

/// 期待する出力。面は名前のまま持ち、テストの側で配列表の面に対応づける。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Expected {
    Stroke {
        key: PhysicalKey,
        face: String,
        action: KeyAction,
    },
    Pass {
        key: PhysicalKey,
        action: KeyAction,
    },
}

/// 表を読む。書式の誤りは行番号付きで panic する（テストの書き誤りなので）。
pub fn parse_script(script: &str) -> Vec<Step> {
    let mut steps = Vec::new();
    for (index, raw) in script.lines().enumerate() {
        let line = index + 1;
        let text = strip_comments(raw);
        if text.trim().is_empty() {
            continue;
        }
        let (left, right) = match text.split_once('→') {
            Some((l, r)) => (l, Some(r)),
            None => (text.as_str(), None),
        };
        let mut words = left.split_whitespace();
        let time = parse_time(words.next().unwrap(), line);
        let input = match (words.next(), words.next()) {
            (Some("(期限)"), None) => Input::Timer,
            (Some(action), Some(name)) => Input::Key(KeyEvent {
                key: parse_key(name, line),
                action: parse_action(action, line),
                time,
            }),
            _ => panic!("{line} 行目: 入力が読めない: {raw}"),
        };
        if words.next().is_some() {
            panic!("{line} 行目: 入力の後に余分な語がある: {raw}");
        }
        let expected = right.map(|r| parse_outputs(r, line)).unwrap_or_default();
        steps.push(Step {
            line,
            time,
            input,
            expected,
        });
    }
    steps
}

/// `#` から行末までと、全角の括弧（）の中を取り除く。
fn strip_comments(raw: &str) -> String {
    let without_hash = raw.split('#').next().unwrap_or("");
    let mut out = String::new();
    let mut depth = 0usize;
    for c in without_hash.chars() {
        match c {
            '（' => depth += 1,
            '）' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

fn parse_time(word: &str, line: usize) -> Timestamp {
    let ms: f64 = word
        .parse()
        .unwrap_or_else(|_| panic!("{line} 行目: 時刻が読めない: {word}"));
    assert!(ms >= 0.0, "{line} 行目: 時刻が負");
    (ms * 1000.0).round() as Timestamp
}

fn parse_key(name: &str, line: usize) -> PhysicalKey {
    PhysicalKey::from_name(name)
        .unwrap_or_else(|| panic!("{line} 行目: 知らない物理キー名: {name}"))
}

fn parse_action(word: &str, line: usize) -> KeyAction {
    match word {
        "Press" => KeyAction::Press,
        "Release" => KeyAction::Release,
        _ => panic!("{line} 行目: Press / Release ではない: {word}"),
    }
}

/// `Stroke(C01, left, Press) Pass(Esc, Press)` のような並びを読む。
fn parse_outputs(text: &str, line: usize) -> Vec<Expected> {
    let mut outputs = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let open = rest
            .find('(')
            .unwrap_or_else(|| panic!("{line} 行目: 出力が読めない: {rest}"));
        let close = rest
            .find(')')
            .unwrap_or_else(|| panic!("{line} 行目: 括弧が閉じていない: {rest}"));
        let kind = rest[..open].trim();
        let args: Vec<&str> = rest[open + 1..close].split(',').map(str::trim).collect();
        let output = match (kind, args.as_slice()) {
            ("Stroke", [key, face, action]) => Expected::Stroke {
                key: parse_key(key, line),
                face: (*face).to_string(),
                action: parse_action(action, line),
            },
            ("Pass", [key, action]) => Expected::Pass {
                key: parse_key(key, line),
                action: parse_action(action, line),
            },
            _ => panic!("{line} 行目: 出力の形が違う: {}", &rest[..=close]),
        };
        outputs.push(output);
        rest = rest[close + 1..].trim();
    }
    outputs
}
