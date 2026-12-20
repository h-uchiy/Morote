//! 判定の記録の検査（tasks.md T061、SC-011、FR-026）。
//!
//! NICOLA 配列表の全文字キーを、単独打鍵・左右の同時打鍵・リピートで打鍵し、
//! 記録（`TraceEvent` の `Debug` 文字列）から打鍵の内容がわからないことを確かめる。
//!
//! - 位置コード・キー名・スキャンコード（16 進）・配列表の文字（ASCII 以外）が記録に現れない。
//! - 記録はどの文字キーを打っても同じになる。そのため、10 進のスキャンコードや ASCII の文字が
//!   時刻などの数値・記号と偶然一致しても、記録からキーを知ることはできない。

use std::sync::{Arc, Mutex};

use morote_core::config::Config;
use morote_core::encoding::RawStroke;
use morote_core::key::{CHAR_KEYS, KeyAction, KeyEvent, PhysicalKey, Timestamp};
use morote_core::layout::nicola;
use morote_core::session::Session;
use morote_core::trace::{TraceEvent, TraceSink};

const MS: u64 = 1000;

/// 記録を集める `TraceSink`。
#[derive(Clone, Default)]
struct Collect(Arc<Mutex<Vec<TraceEvent>>>);

impl TraceSink for Collect {
    fn record(&mut self, event: &TraceEvent) {
        self.0.lock().unwrap().push(*event);
    }
}

/// 期限を過ぎた分の `on_timer` を呼んでから、入力を渡す。
fn input(session: &mut Session, key: PhysicalKey, action: KeyAction, time_ms: u64) {
    let time: Timestamp = time_ms * MS;
    advance(session, time);
    let mut out: Vec<RawStroke> = Vec::new();
    session.on_input(KeyEvent { key, action, time }, &mut out);
}

/// `time` までに来る期限をすべて処理する。
fn advance(session: &mut Session, time: Timestamp) {
    while let Some(deadline) = session.next_deadline() {
        if deadline > time {
            break;
        }
        let mut out = Vec::new();
        session.on_timer(deadline, &mut out);
    }
}

/// 文字キー 1 つを、単独打鍵・左右の同時打鍵・リピートで打鍵したときの記録。
fn trace_of(key: PhysicalKey) -> Vec<TraceEvent> {
    use KeyAction::{Press, Release};
    let config = Config::default();
    let (left, right) = (config.thumb.left, config.thumb.right);
    let sink = Collect::default();
    let mut s = Session::new(&config, nicola(), Box::new(sink.clone()));

    // 単独打鍵
    input(&mut s, key, Press, 0);
    input(&mut s, key, Release, 80);
    // 文字キーが先の左の同時打鍵
    input(&mut s, key, Press, 100);
    input(&mut s, left, Press, 120);
    input(&mut s, key, Release, 150);
    input(&mut s, left, Release, 160);
    // 親指キーが先の右の同時打鍵
    input(&mut s, right, Press, 200);
    input(&mut s, key, Press, 210);
    input(&mut s, key, Release, 240);
    input(&mut s, right, Release, 250);
    // 単独打鍵のリピート
    input(&mut s, key, Press, 300);
    input(&mut s, key, Press, 400);
    input(&mut s, key, Press, 430);
    input(&mut s, key, Release, 460);
    // 同時打鍵のリピートと、親指キーを離した後のリピートの停止
    input(&mut s, key, Press, 500);
    input(&mut s, left, Press, 510);
    input(&mut s, key, Press, 600);
    input(&mut s, left, Release, 620);
    input(&mut s, key, Press, 650);
    input(&mut s, key, Release, 680);
    advance(&mut s, 1000 * MS);

    sink.0.lock().unwrap().clone()
}

/// 記録に現れてはならない文字列。打鍵したキーと、その配列表の文字。
fn forbidden_words(key: PhysicalKey) -> Vec<String> {
    let mut words = Vec::new();
    words.extend(key.position_code().map(str::to_string));
    words.extend(key.name().map(str::to_string));
    words.push(format!("{:#04x}", key.code));
    words.push(format!("{:#x}", key.code));
    let layout = nicola();
    if let Some(Some(entry)) = key.char_index().map(|i| &layout.entries[i]) {
        for output in entry.outputs.iter().flatten() {
            if !output.text.is_ascii() {
                words.push(output.text.clone());
            }
            if !output.base.is_ascii() {
                words.push(output.base.to_string());
            }
        }
    }
    words
}

#[test]
/// 全文字キーの記録に、位置コード・キー名・スキャンコード・配列表の文字が現れない。記録は空でない。
fn trace_reveals_no_keys_or_characters() {
    let config = Config::default();
    let thumbs = [config.thumb.left, config.thumb.right];
    for (_, key) in CHAR_KEYS {
        let events = trace_of(key);
        assert!(!events.is_empty(), "記録が空です");
        let has = |f: fn(&TraceEvent) -> bool| events.iter().any(f);
        assert!(
            has(|e| matches!(e, TraceEvent::Input { .. })),
            "入力の記録がない"
        );
        assert!(
            has(|e| matches!(e, TraceEvent::Transition { .. })),
            "遷移の記録がない"
        );
        assert!(
            has(|e| matches!(e, TraceEvent::Decision { .. })),
            "判定の記録がない"
        );
        assert!(
            has(|e| matches!(e, TraceEvent::Emit { .. })),
            "出力の記録がない"
        );
        assert!(
            has(|e| matches!(e, TraceEvent::RepeatStopped { .. })),
            "リピートの停止の記録がない"
        );
        assert!(
            has(|e| matches!(e, TraceEvent::Injected { .. })),
            "未解放の数の記録がない"
        );
        let text = format!("{events:?}");
        let mut words = forbidden_words(key);
        for thumb in thumbs {
            words.extend(forbidden_words(thumb));
        }
        for word in words {
            assert!(
                !text.contains(&word),
                "記録に「{word}」が現れました（{key:?} の打鍵）"
            );
        }
    }
}

#[test]
/// どの文字キーを打っても、同じ打ち方なら記録は同じになる（記録からキーを知ることはできない）。
fn trace_is_same_for_every_char_key() {
    let first = trace_of(CHAR_KEYS[0].1);
    for (_, key) in CHAR_KEYS.iter().skip(1) {
        assert_eq!(trace_of(*key), first, "{key:?} の記録が他のキーと違います");
    }
}
