//! 判定の表形式テスト（tasks.md T022、憲章 原則 III）。
//!
//! data-model.md §5 の遷移表の各行、US1 の受け入れシナリオ 1〜9、FR-001〜FR-010 を、
//! 「時刻・入力 → 期待する出力」の表で確かめる。`(期限)` の行では、その時刻が `next_deadline` と一致することも確かめる。
//! 既定の設定: 判定時間 T = 50ms、n = 1.86、左親指 = Muhenkan、右親指 = Henkan。
//! 位置と文字の例: C01 =「う / を / （なし）」、C06 =「は / ば / み」、D02 =「か / え / が」。

mod common;

use common::{Expected, Input, parse_script};
use morote_core::config::{JudgeConfig, Unlimited};
use morote_core::judge::{Judge, Output};
use morote_core::key::{KeyAction, KeyEvent, PhysicalKey};
use morote_core::layout::nicola;
use morote_core::trace::NoTrace;

/// 既定の設定で表を実行する。
fn check(script: &str) {
    check_with(JudgeConfig::default(), script);
}

/// 設定を指定して表を実行する。
fn check_with(config: JudgeConfig, script: &str) {
    let layout = nicola();
    let mut judge = Judge::new(&config, layout, Box::new(NoTrace));
    let mut out = Vec::new();
    for step in parse_script(script) {
        out.clear();
        match step.input {
            Input::Key(event) => judge.on_event(event, &mut out),
            Input::Timer => {
                assert_eq!(
                    judge.next_deadline(),
                    Some(step.time),
                    "{} 行目: 期限の時刻",
                    step.line
                );
                judge.on_timer(step.time, &mut out);
            }
        }
        let actual: Vec<Expected> = out.iter().map(to_expected).collect();
        assert_eq!(actual, step.expected, "{} 行目", step.line);
    }
}

fn to_expected(output: &Output) -> Expected {
    match *output {
        Output::Stroke { key, face, action } => Expected::Stroke {
            key,
            face: nicola().face_name(face).to_string(),
            action,
        },
        Output::Pass(event) => Expected::Pass {
            key: event.key,
            action: event.action,
        },
    }
}

// ---- 単独打鍵（FR-002、本文 5.3）------------------------------------------------------------

#[test]
/// US1-1: 文字キーの単独打鍵は、期限で通常面に確定する（C 待ち → 期限）。
fn char_alone_confirms_at_deadline() {
    check(
        "
        0    Press C01
        50   (期限)          → Stroke(C01, normal, Press)
        80   Release C01     → Stroke(C01, normal, Release)
        ",
    );
}

#[test]
/// 文字キーを期限より前に離すと、その時点で通常面に確定する（C 待ち → C を離す。本文 5.3 図 2）。
fn char_released_before_deadline_confirms_immediately() {
    check(
        "
        0    Press C01
        30   Release C01     → Stroke(C01, normal, Press) Stroke(C01, normal, Release)
        ",
    );
}

#[test]
/// US1-7: 別の文字キーを押すと、判定時間を待たずに先の文字キーが通常面に確定する（C 待ち → C2。本文 5.3 図 3）。
fn next_char_confirms_previous_char() {
    check(
        "
        0    Press C01
        20   Press C02       → Stroke(C01, normal, Press)
        30   Release C01     → Stroke(C01, normal, Release)
        70   (期限)          → Stroke(C02, normal, Press)
        90   Release C02     → Stroke(C02, normal, Release)
        ",
    );
}

// ---- 同時打鍵（FR-001、本文 5.2・5.4.1）-----------------------------------------------------

#[test]
/// US1-2: 文字キー → 親指キーの順の同時打鍵（C 待ち → C→M 待ち → 期限）。期限は M 押下 + t1。
fn char_then_thumb_is_simultaneous() {
    check(
        "
        0    Press C01
        20   Press Muhenkan                      （t1 = 20、期限 = 20 + 20）
        40   (期限)          → Stroke(C01, left, Press)
        60   Release C01     → Stroke(C01, left, Release)
        80   Release Muhenkan                    （同時打鍵に使った親指キーの解放は届けない）
        ",
    );
}

#[test]
/// US1-3: 親指キー → 文字キーの順でも同じ面になる（M 待ち → M→C 待ち → 期限）。期限は C 押下 + (C − M)。
fn thumb_then_char_is_simultaneous() {
    check(
        "
        0    Press Muhenkan
        10   Press C06                           （期限 = 10 + 10）
        20   (期限)          → Stroke(C06, left, Press)
        50   Release Muhenkan
        60   Release C06     → Stroke(C06, left, Release)
        ",
    );
}

#[test]
/// 右親指キーとの同時打鍵は右シフト面になる。
fn right_thumb_selects_right_face() {
    check(
        "
        0    Press Henkan
        5    Press D02
        10   (期限)          → Stroke(D02, right, Press)
        30   Release D02     → Stroke(D02, right, Release)
        40   Release Henkan
        ",
    );
}

#[test]
/// 判定時間ちょうど（t1 = T）は同時打鍵、それを超えれば単独打鍵（FR-001 の境界）。
fn judge_time_boundary() {
    check(
        "
        0    Press C01
        50   Press Muhenkan                      （t1 = 50 = T: 同時打鍵の候補）
        100  (期限)          → Stroke(C01, left, Press)
        110  Release C01     → Stroke(C01, left, Release)
        120  Release Muhenkan
        ",
    );
    check(
        "
        0    Press C01
        50.001 Press Muhenkan → Stroke(C01, normal, Press)   （期限を過ぎてから届いた: 先に C を確定する）
        60   Release C01     → Stroke(C01, normal, Release)
        100.001 (期限)       → Pass(Muhenkan, Press)
        110  Release Muhenkan → Pass(Muhenkan, Release)
        ",
    );
}

#[test]
/// US1-4: 押下間隔が判定時間を超えれば、それぞれ単独打鍵（文字キーは通常面、親指キーは本来のキー）。
fn keys_further_apart_than_judge_time_are_single() {
    check(
        "
        0    Press Muhenkan
        50   (期限)          → Pass(Muhenkan, Press)
        70   Press C01                           （FR-007: 押し続けている親指キーとは組まない）
        120  (期限)          → Stroke(C01, normal, Press)
        130  Release C01     → Stroke(C01, normal, Release)
        140  Release Muhenkan → Pass(Muhenkan, Release)
        ",
    );
}

// ---- 親指キーの単独打鍵（FR-002、FR-009、本文 5.5）------------------------------------------

#[test]
/// US1-5: 親指キーの単独打鍵は、本来のキー（無変換）として届く（M 待ち → M を離す）。
fn thumb_alone_released_passes_through() {
    check(
        "
        0    Press Muhenkan
        30   Release Muhenkan → Pass(Muhenkan, Press) Pass(Muhenkan, Release)
        ",
    );
}

#[test]
/// 親指キーの単独打鍵は、期限でも確定する（M 待ち → 期限）。
fn thumb_alone_confirms_at_deadline() {
    check(
        "
        0    Press Henkan
        50   (期限)          → Pass(Henkan, Press)
        90   Release Henkan  → Pass(Henkan, Release)
        ",
    );
}

#[test]
/// 別の親指キーを押すと、先の親指キーは単独打鍵（M 待ち → M2）。
fn next_thumb_confirms_previous_thumb() {
    check(
        "
        0    Press Muhenkan
        10   Press Henkan    → Pass(Muhenkan, Press)
        20   Release Muhenkan → Pass(Muhenkan, Release)
        60   (期限)          → Pass(Henkan, Press)
        70   Release Henkan  → Pass(Henkan, Release)
        ",
    );
}

// ---- 3 打鍵の振り分け（FR-004、本文 5.4.2）-------------------------------------------------

#[test]
/// US1-6: C → M → C2 で t1 ≦ t3 なら、親指キーは先の文字キーと組み、後の文字キーは C 待ちから始まる。
fn char_thumb_char_pairs_with_first_when_closer() {
    check(
        "
        0    Press C01
        10   Press Muhenkan                      （t1 = 10）
        20   Press C02       → Stroke(C01, left, Press)   （t3 = 10。差が等しいので先の文字キー）
        30   Release C01     → Stroke(C01, left, Release)
        70   (期限)          → Stroke(C02, normal, Press)
        80   Release C02     → Stroke(C02, normal, Release)
        90   Release Muhenkan
        ",
    );
}

#[test]
/// C → M → C2 で t1 > t3 なら、先の文字キーは通常面、後の文字キーが親指キーと組む。
fn char_thumb_char_pairs_with_second_when_closer() {
    check(
        "
        0    Press C01
        20   Press Muhenkan                      （t1 = 20）
        25   Press C02       → Stroke(C01, normal, Press) Stroke(C02, left, Press)   （t3 = 5）
        30   Release C01     → Stroke(C01, normal, Release)
        40   Release C02     → Stroke(C02, left, Release)
        50   Release Muhenkan
        ",
    );
}

#[test]
/// M → C → M2 で C − M ≦ M2 − C なら、文字キーは先の親指キーと組む（FR-004 の後半。差が等しい場合を含む）。
fn thumb_char_thumb_pairs_with_first_when_closer() {
    check(
        "
        0    Press Muhenkan
        10   Press C02                           （C − M = 10、期限 = 20）
        20   Press Henkan    → Stroke(C02, left, Press)   （M2 − C = 10）
        30   Release C02     → Stroke(C02, left, Release)
        40   Release Muhenkan
        70   (期限)          → Pass(Henkan, Press)
        80   Release Henkan  → Pass(Henkan, Release)
        ",
    );
}

#[test]
/// M → C → M2 で C − M > M2 − C なら、先の親指キーは単独打鍵、文字キーは後の親指キーと組む。
fn thumb_char_thumb_pairs_with_second_when_closer() {
    check(
        "
        0    Press Muhenkan
        30   Press D02                           （C − M = 30、期限 = 60）
        40   Press Henkan    → Pass(Muhenkan, Press) Stroke(D02, right, Press)   （M2 − C = 10）
        50   Release Muhenkan → Pass(Muhenkan, Release)
        60   Release D02     → Stroke(D02, right, Release)
        70   Release Henkan
        ",
    );
}

#[test]
/// C→M 待ちで別の親指キーを押すと、文字キーは先の親指キーと組み、新しい親指キーの判定に移る。
fn char_thumb_then_other_thumb() {
    check(
        "
        0    Press C01
        10   Press Muhenkan
        15   Press Henkan    → Stroke(C01, left, Press)
        20   Release Henkan  → Pass(Henkan, Press) Pass(Henkan, Release)
        30   Release C01     → Stroke(C01, left, Release)
        40   Release Muhenkan
        ",
    );
}

#[test]
/// M→C 待ちで別の文字キーを押すと、先の文字キーは親指キーと組み、後の文字キーは C 待ちから始まる。
fn thumb_char_then_other_char() {
    check(
        "
        0    Press Muhenkan
        20   Press C02                           （期限 = 40）
        30   Press C03       → Stroke(C02, left, Press)
        35   Release C02     → Stroke(C02, left, Release)
        80   (期限)          → Stroke(C03, normal, Press)
        90   Release C03     → Stroke(C03, normal, Release)
        95   Release Muhenkan
        ",
    );
}

// ---- 逐次打鍵の識別（FR-005、本文 5.5.2）---------------------------------------------------

#[test]
/// US1-8: C → M → C を離す で t1 > t2 × n なら逐次打鍵。親指キーはその後の判定に回る（期限は M 押下 + T）。
fn short_overlap_is_sequential() {
    check(
        "
        0    Press C01
        30   Press Muhenkan                      （t1 = 30）
        40   Release C01     → Stroke(C01, normal, Press) Stroke(C01, normal, Release)   （t2 = 10、10 × 1.86 = 18.6 < 30）
        80   (期限)          → Pass(Muhenkan, Press)
        90   Release Muhenkan → Pass(Muhenkan, Release)
        ",
    );
}

#[test]
/// 逐次打鍵と判定した後の親指キーは、続く文字キーと同時打鍵になれる。
fn sequential_thumb_can_pair_with_next_char() {
    check(
        "
        0    Press C01
        30   Press Muhenkan
        40   Release C01     → Stroke(C01, normal, Press) Stroke(C01, normal, Release)
        45   Press C02                           （M → C = 15、期限 = 60）
        60   (期限)          → Stroke(C02, left, Press)
        70   Release C02     → Stroke(C02, left, Release)
        80   Release Muhenkan
        ",
    );
}

#[test]
/// t1 = t2 × n ちょうどは同時打鍵、それを超えれば逐次打鍵（FR-005 の境界）。
fn overlap_factor_boundary() {
    check(
        "
        0      Press C01
        18.6   Press Muhenkan                    （t1 = 18.6）
        28.6   Release C01   → Stroke(C01, left, Press) Stroke(C01, left, Release)   （t2 = 10: 18.6 = 10 × 1.86）
        40     Release Muhenkan
        ",
    );
    check(
        "
        0      Press C01
        18.601 Press Muhenkan                    （t1 = 18.601 > 18.6）
        28.601 Release C01   → Stroke(C01, normal, Press) Stroke(C01, normal, Release)
        40     Release Muhenkan → Pass(Muhenkan, Press) Pass(Muhenkan, Release)
        ",
    );
}

#[test]
/// 係数 n は設定で変えられる（n = 1.0 なら t1 > t2 で逐次打鍵）。
fn overlap_factor_is_configurable() {
    let config = JudgeConfig {
        sequential_factor: 1.0,
        ..JudgeConfig::default()
    };
    check_with(
        config,
        "
        0    Press C01
        15   Press Muhenkan                      （t1 = 15）
        25   Release C01     → Stroke(C01, normal, Press) Stroke(C01, normal, Release)   （t2 = 10）
        30   Release Muhenkan → Pass(Muhenkan, Press) Pass(Muhenkan, Release)
        ",
    );
}

#[test]
/// C→M 待ちで親指キーを先に離すと、同時打鍵として確定する。
fn thumb_released_first_in_char_thumb_is_simultaneous() {
    check(
        "
        0    Press C01
        10   Press Muhenkan
        15   Release Muhenkan → Stroke(C01, left, Press)
        30   Release C01     → Stroke(C01, left, Release)
        ",
    );
}

#[test]
/// M→C 待ちで、親指キー・文字キーのどちらを離しても同時打鍵として確定する。
fn release_in_thumb_char_is_simultaneous() {
    check(
        "
        0    Press Muhenkan
        30   Press C02
        35   Release Muhenkan → Stroke(C02, left, Press)
        40   Release C02     → Stroke(C02, left, Release)
        ",
    );
    check(
        "
        0    Press Muhenkan
        30   Press C02
        35   Release C02     → Stroke(C02, left, Press) Stroke(C02, left, Release)
        40   Release Muhenkan
        ",
    );
}

// ---- 連続シフトなし（FR-007）----------------------------------------------------------------

#[test]
/// 親指キーを押し続けても、同時打鍵の判定を終えた後に押した文字キーは通常面になる。
fn no_continuous_shift() {
    check(
        "
        0    Press Muhenkan
        10   Press C01
        20   (期限)          → Stroke(C01, left, Press)
        30   Release C01     → Stroke(C01, left, Release)
        100  Press C02
        150  (期限)          → Stroke(C02, normal, Press)
        160  Release C02     → Stroke(C02, normal, Release)
        170  Release Muhenkan
        ",
    );
}

// ---- 修飾キー・変換対象外のキー（FR-008）---------------------------------------------------

#[test]
/// US1-9: 修飾キーを押すと判定待ちを確定し、押している間はすべて素通しになる。
fn modifier_confirms_pending_and_passes_everything() {
    check(
        "
        0    Press C01
        10   Press LeftCtrl  → Stroke(C01, normal, Press) Pass(LeftCtrl, Press)
        20   Press C02       → Pass(C02, Press)
        25   Press Muhenkan  → Pass(Muhenkan, Press)
        30   Release C02     → Pass(C02, Release)
        35   Release Muhenkan → Pass(Muhenkan, Release)
        40   Release C01     → Stroke(C01, normal, Release)
        50   Release LeftCtrl → Pass(LeftCtrl, Release)
        60   Press C03
        110  (期限)          → Stroke(C03, normal, Press)
        120  Release C03     → Stroke(C03, normal, Release)
        ",
    );
}

#[test]
/// Shift を押しているときも変換しない（FR-008）。同時打鍵の候補は期限と同じ規則で確定する。
fn shift_confirms_char_thumb_as_simultaneous() {
    check(
        "
        0    Press C01
        10   Press Muhenkan
        15   Press LeftShift → Stroke(C01, left, Press) Pass(LeftShift, Press)
        20   Press C02       → Pass(C02, Press)
        25   Release C02     → Pass(C02, Release)
        30   Release LeftShift → Pass(LeftShift, Release)
        40   Release C01     → Stroke(C01, left, Release)
        50   Release Muhenkan
        ",
    );
}

#[test]
/// 変換対象外のキーは、判定待ちを先に確定してから順序を保って素通しにする。
fn other_key_confirms_pending_first() {
    check(
        "
        0    Press Muhenkan
        10   Press Enter     → Pass(Muhenkan, Press) Pass(Enter, Press)
        20   Release Enter   → Pass(Enter, Release)
        30   Release Muhenkan → Pass(Muhenkan, Release)
        ",
    );
    check(
        "
        0    Press Henkan
        5    Press C01
        8    Press Backspace → Stroke(C01, right, Press) Pass(Backspace, Press)
        ",
    );
}

#[test]
/// 押下を受け取っていないキーの解放は、そのまま出力する（data-model.md §5）。
fn unseen_release_passes_through() {
    check(
        "
        0    Release C01     → Pass(C01, Release)
        10   Release Muhenkan → Pass(Muhenkan, Release)
        ",
    );
}

// ---- リピート（FR-010、参考 7）-------------------------------------------------------------

#[test]
/// 判定待ちのキーのリピートは無視し、確定後のリピートは確定した面で繰り返す。
fn repeat_is_ignored_while_pending_and_repeats_face_after() {
    check(
        "
        0    Press C01
        30   Press C01                           （判定待ちのリピートは無視する）
        50   (期限)          → Stroke(C01, normal, Press)
        80   Press C01       → Stroke(C01, normal, Press)
        110  Press C01       → Stroke(C01, normal, Press)
        120  Release C01     → Stroke(C01, normal, Release)
        ",
    );
}

#[test]
/// 同時打鍵のリピートは同じ面で繰り返し、親指キーを離した時点で止める。
fn simultaneous_repeat_stops_when_thumb_released() {
    check(
        "
        0    Press C01
        10   Press Muhenkan
        20   (期限)          → Stroke(C01, left, Press)
        40   Press Muhenkan                      （同時打鍵に使った親指キーのリピートは届けない）
        50   Press C01       → Stroke(C01, left, Press)
        60   Release Muhenkan
        70   Press C01                           （リピートの終了）
        80   Release C01     → Stroke(C01, left, Release)
        ",
    );
}

#[test]
/// 単独打鍵の親指キーのリピートは、本来のキーのリピートとして届く。
fn single_thumb_repeat_passes_through() {
    check(
        "
        0    Press Henkan
        50   (期限)          → Pass(Henkan, Press)
        80   Press Henkan    → Pass(Henkan, Press)
        90   Release Henkan  → Pass(Henkan, Release)
        ",
    );
}

// ---- flush・期限 ---------------------------------------------------------------------------

#[test]
/// `flush` は判定待ちを期限と同じ規則で確定する。
fn flush_confirms_pending() {
    let layout = nicola();
    let mut judge = Judge::new(&JudgeConfig::default(), layout, Box::new(NoTrace));
    let mut out = Vec::new();
    let key = |name| PhysicalKey::from_name(name).unwrap();
    let press = |name, time| KeyEvent {
        key: key(name),
        action: KeyAction::Press,
        time,
    };
    judge.on_event(press("C01", 0), &mut out);
    judge.on_event(press("Muhenkan", 10_000), &mut out);
    assert!(out.is_empty());
    judge.flush(&mut out);
    assert_eq!(
        out,
        vec![Output::Stroke {
            key: key("C01"),
            face: layout.face_by_id("left").unwrap(),
            action: KeyAction::Press
        }]
    );
    assert_eq!(judge.next_deadline(), None);
}

#[test]
/// `on_timer` は期限より前なら何もしない。判定待ちがなければ期限はない。
fn timer_before_deadline_does_nothing() {
    let mut judge = Judge::new(&JudgeConfig::default(), nicola(), Box::new(NoTrace));
    let mut out = Vec::new();
    assert_eq!(judge.next_deadline(), None);
    let c01 = PhysicalKey::from_name("C01").unwrap();
    judge.on_event(
        KeyEvent {
            key: c01,
            action: KeyAction::Press,
            time: 1_000,
        },
        &mut out,
    );
    assert_eq!(judge.next_deadline(), Some(51_000));
    judge.on_timer(50_999, &mut out);
    assert!(out.is_empty());
    judge.on_timer(51_000, &mut out);
    assert_eq!(out.len(), 1);
}

// ---- 押下と解放の対（憲章 原則 I）---------------------------------------------------------

#[test]
/// どんな打鍵の列でも、出力した押下には必ず解放が続き、押していないキーの解放は届けない。
/// 003 の設定（単独打鍵を届けない、無限の方式）でも同じ（003 の SC-005）。
fn every_output_press_is_released() {
    for config in [
        JudgeConfig::default(),
        dedicated(Unlimited::Off),
        dedicated(Unlimited::ThumbFirst),
        dedicated(Unlimited::CharFirst),
        dedicated(Unlimited::Both),
        char_first_with_single_stroke(),
    ] {
        check_press_release_pairs(config);
    }
}

fn check_press_release_pairs(config: JudgeConfig) {
    let names = [
        "C01",
        "C02",
        "D02",
        "Muhenkan",
        "Henkan",
        "LeftShift",
        "Enter",
    ];
    let keys: Vec<PhysicalKey> = names
        .iter()
        .map(|n| PhysicalKey::from_name(n).unwrap())
        .collect();
    // 再現できる擬似乱数（線形合同法）
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move |n: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    for _ in 0..500 {
        let mut judge = Judge::new(&config, nicola(), Box::new(NoTrace));
        let mut out = Vec::new();
        let mut time = 0;
        let mut down: Vec<PhysicalKey> = Vec::new();
        for _ in 0..30 {
            time += next(40_000);
            if let Some(deadline) = judge.next_deadline()
                && next(2) == 0
                && deadline <= time
            {
                judge.on_timer(deadline, &mut out);
            }
            let key = keys[next(keys.len() as u64) as usize];
            let action = if down.contains(&key) && next(3) != 0 {
                down.retain(|k| *k != key);
                KeyAction::Release
            } else {
                // 押下中のキーの押下はリピート
                if !down.contains(&key) {
                    down.push(key);
                }
                KeyAction::Press
            };
            judge.on_event(KeyEvent { key, action, time }, &mut out);
        }
        for key in down.drain(..) {
            time += 1;
            judge.on_event(
                KeyEvent {
                    key,
                    action: KeyAction::Release,
                    time,
                },
                &mut out,
            );
        }
        assert_eq!(judge.next_deadline(), None);
        // 出力の押下と解放の対を確かめる
        let mut output_down: Vec<PhysicalKey> = Vec::new();
        for output in &out {
            let (key, action) = match *output {
                Output::Stroke { key, action, .. } => (key, action),
                Output::Pass(event) => (event.key, event.action),
            };
            match action {
                KeyAction::Press => {
                    if !output_down.contains(&key) {
                        output_down.push(key);
                    }
                }
                KeyAction::Release => {
                    assert!(
                        output_down.contains(&key),
                        "押していないキーの解放: {key:?}\n{config:?}\n{out:?}"
                    );
                    output_down.retain(|k| *k != key);
                }
            }
        }
        assert!(
            output_down.is_empty(),
            "解放されていない: {output_down:?}\n{config:?}\n{out:?}"
        );
    }
}

// ---- 入力モードによらない判定（FR-011。T050）-------------------------------------------------

#[test]
/// 判定は入力モードを知らない（`Judge` の API は入力モードを受け取らない）。
/// 同じ入力列は、新しい判定器でも、続けて流した判定器でも、常に同じ出力になる。
fn same_input_always_gives_same_output() {
    let names = ["C01", "C06", "D02", "Muhenkan", "Henkan", "LeftShift"];
    let keys: Vec<PhysicalKey> = names
        .iter()
        .map(|n| PhysicalKey::from_name(n).unwrap())
        .collect();
    // 再現できる擬似乱数（線形合同法）で入力列を作る。最後にすべてのキーを離す
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move |n: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    let mut events = Vec::new();
    let mut time = 0;
    let mut down: Vec<PhysicalKey> = Vec::new();
    for _ in 0..400 {
        time += next(60_000);
        let key = keys[next(keys.len() as u64) as usize];
        let action = if down.contains(&key) {
            down.retain(|k| *k != key);
            KeyAction::Release
        } else {
            down.push(key);
            KeyAction::Press
        };
        events.push(KeyEvent { key, action, time });
    }
    for key in down {
        time += 100_000;
        events.push(KeyEvent {
            key,
            action: KeyAction::Release,
            time,
        });
    }
    let run = |judge: &mut Judge, offset: u64| {
        let mut out = Vec::new();
        for event in &events {
            let event = KeyEvent {
                time: event.time + offset,
                ..*event
            };
            judge.on_event(event, &mut out);
        }
        judge.on_timer(u64::MAX, &mut out);
        // 素通しの出力が持つ時刻は入力の時刻なので、比べるときは除く
        out.iter().map(to_expected).collect::<Vec<_>>()
    };
    let fresh = || Judge::new(&JudgeConfig::default(), nicola(), Box::new(NoTrace));
    let first = run(&mut fresh(), 0);
    assert!(!first.is_empty());
    assert_eq!(run(&mut fresh(), 0), first, "新しい判定器");
    // 続けて流す（すべて離した後なので、前の入力の影響は残らない）
    let mut judge = fresh();
    run(&mut judge, 0);
    assert_eq!(
        run(&mut judge, time + 1_000_000),
        first,
        "続けて流した判定器"
    );
}

// ---- 親指キーをシフト専用にする（specs/003-dedicated-thumb-shift）---------------------------

/// 親指キーの単独打鍵を届けない設定。`unlimited` は無限の方式。
fn dedicated(unlimited: Unlimited) -> JudgeConfig {
    JudgeConfig {
        thumb_single_stroke: false,
        unlimited,
        ..JudgeConfig::default()
    }
}

#[test]
/// 003 US1-1・2: 単独打鍵を届けない設定では、親指キーの単独打鍵は、すぐ離しても、期限が来ても、リピートしても何も届けない（SC-001）。
fn dedicated_thumb_alone_sends_nothing() {
    let config = dedicated(Unlimited::Off);
    check_with(
        config,
        "
        0    Press Muhenkan
        30   Release Muhenkan
        ",
    );
    check_with(
        config,
        "
        0    Press Henkan
        50   (期限)
        80   Press Henkan                        （リピート）
        90   Press Henkan
        100  Release Henkan
        ",
    );
}

#[test]
/// 003 FR-002: 別の親指キーの押下・3 打鍵の振り分け・修飾キーで単独打鍵と判定した親指キーも、何も届けない。
fn dedicated_thumb_decided_single_by_other_rules_sends_nothing() {
    let config = dedicated(Unlimited::Off);
    check_with(
        config,
        "
        0    Press Muhenkan
        10   Press Henkan                        （先の親指キーは単独打鍵: 届けない）
        20   Release Muhenkan
        60   (期限)
        70   Release Henkan
        ",
    );
    check_with(
        config,
        "
        0    Press Muhenkan
        30   Press C01
        40   Press Henkan    → Stroke(C01, right, Press)   （先の親指キーは単独打鍵: 届けない）
        50   Release C01     → Stroke(C01, right, Release)
        60   Release Muhenkan
        70   Release Henkan
        ",
    );
    check_with(
        config,
        "
        0    Press Muhenkan
        10   Press LeftShift → Pass(LeftShift, Press)
        20   Release Muhenkan
        30   Release LeftShift → Pass(LeftShift, Release)
        ",
    );
}

#[test]
/// 003 US1-3・4: 同時打鍵は変わらない。無限にしない設定では、期限の後の文字キーは通常面（連続シフトなし）。
fn dedicated_thumb_keeps_simultaneous_and_no_continuous_shift() {
    check_with(
        dedicated(Unlimited::Off),
        "
        0    Press C01
        20   Press Muhenkan
        40   (期限)          → Stroke(C01, left, Press)
        60   Release C01     → Stroke(C01, left, Release)
        80   Release Muhenkan
        100  Press Muhenkan
        150  (期限)
        170  Press C01
        220  (期限)          → Stroke(C01, normal, Press)
        230  Release C01     → Stroke(C01, normal, Release)
        240  Release Muhenkan
        ",
    );
}

#[test]
/// 003 US1-5: 修飾キーを押しながら押した親指キーは、001 のとおり素通しで届く。
fn dedicated_thumb_with_modifier_passes_through() {
    check_with(
        dedicated(Unlimited::Off),
        "
        0    Press LeftCtrl  → Pass(LeftCtrl, Press)
        10   Press Henkan    → Pass(Henkan, Press)
        20   Release Henkan  → Pass(Henkan, Release)
        30   Release LeftCtrl → Pass(LeftCtrl, Release)
        ",
    );
}

#[test]
/// 003 US2-1・2: 親指キーが先のとき無限: 押し続けている親指キーは、10 秒後に押した文字キーとも、続けて押した文字キーとも組む。
/// 期限の後の文字キーは押した時点で確定する（SC-002）。親指キーを離した後は通常の判定に戻る。
fn thumb_first_unlimited_shifts_every_char_while_held() {
    check_with(
        dedicated(Unlimited::ThumbFirst),
        "
        0      Press Muhenkan
        50     (期限)                               （何も届けない）
        10000  Press C01     → Stroke(C01, left, Press)
        10050  Release C01   → Stroke(C01, left, Release)
        10100  Press C02     → Stroke(C02, left, Press)
        10120  Press C03     → Stroke(C03, left, Press)
        10130  Release C02   → Stroke(C02, left, Release)
        10140  Release C03   → Stroke(C03, left, Release)
        10200  Release Muhenkan
        10300  Press C01
        10350  (期限)        → Stroke(C01, normal, Press)
        10360  Release C01   → Stroke(C01, normal, Release)
        ",
    );
}

#[test]
/// 003 US2-3: 連続シフトの文字キーはリピートし、親指キーを離した時点でリピートが止まる（001 の FR-010）。
fn thumb_first_unlimited_repeat_stops_when_thumb_released() {
    check_with(
        dedicated(Unlimited::ThumbFirst),
        "
        0    Press Muhenkan
        50   (期限)
        100  Press C01       → Stroke(C01, left, Press)
        600  Press C01       → Stroke(C01, left, Press)    （リピート）
        650  Release Muhenkan
        700  Press C01                                    （リピートの終了）
        710  Release C01     → Stroke(C01, left, Release)
        ",
    );
}

#[test]
/// 003 US2-4: 左右の親指キーを両方押しているときは、後から押したほうの面。後から押したほうを離すと、残ったほうの面。
fn thumb_first_unlimited_uses_latest_held_thumb() {
    check_with(
        dedicated(Unlimited::ThumbFirst),
        "
        0    Press Muhenkan
        50   (期限)
        100  Press Henkan
        150  (期限)
        500  Press C08       → Stroke(C08, right, Press)
        510  Release C08     → Stroke(C08, right, Release)
        520  Release Henkan
        600  Press C08       → Stroke(C08, left, Press)
        610  Release C08     → Stroke(C08, left, Release)
        620  Release Muhenkan
        ",
    );
}

#[test]
/// 003 FR-005: 判定時間のうちは 001 の規則で組む相手を決め、その後も押している親指キーは後の文字キーとも組む。
fn thumb_first_unlimited_keeps_nicola_rules_within_judge_time() {
    let config = dedicated(Unlimited::ThumbFirst);
    // C1 → M → C2 で t1 ≦ t3: M は C1 と組み、M をまだ押しているので C2 もその面になる
    check_with(
        config,
        "
        0    Press C01
        10   Press Muhenkan
        30   Press C02       → Stroke(C01, left, Press) Stroke(C02, left, Press)
        40   Release C01     → Stroke(C01, left, Release)
        50   Release C02     → Stroke(C02, left, Release)
        60   Release Muhenkan
        ",
    );
    // M → C は 001 と同じ期限で確定し、その後の文字キーも M の面
    check_with(
        config,
        "
        0    Press Muhenkan
        10   Press C06
        20   (期限)          → Stroke(C06, left, Press)
        30   Release C06     → Stroke(C06, left, Release)
        40   Press C07       → Stroke(C07, left, Press)
        50   Release C07     → Stroke(C07, left, Release)
        60   Release Muhenkan
        ",
    );
}

#[test]
/// 003 US2-5: 親指キーが先のとき無限でも、文字キーが先で判定時間を過ぎたら 001 のとおり通常面で確定する。
fn thumb_first_unlimited_char_first_uses_judge_time() {
    check_with(
        dedicated(Unlimited::ThumbFirst),
        "
        0    Press C01
        50   (期限)          → Stroke(C01, normal, Press)
        100  Press Muhenkan
        150  (期限)
        160  Release C01     → Stroke(C01, normal, Release)
        170  Press C02       → Stroke(C02, left, Press)
        180  Release C02     → Stroke(C02, left, Release)
        190  Release Muhenkan
        ",
    );
}

#[test]
/// 003 の Edge Cases: 親指キーを押したままの変換対象外のキー・修飾キーは素通し。修飾キーを離した後はまた連続シフトになる。
fn thumb_first_unlimited_other_keys_pass_and_shift_resumes() {
    check_with(
        dedicated(Unlimited::ThumbFirst),
        "
        0    Press Muhenkan
        50   (期限)
        100  Press Enter     → Pass(Enter, Press)
        110  Release Enter   → Pass(Enter, Release)
        120  Press LeftShift → Pass(LeftShift, Press)
        130  Press C01       → Pass(C01, Press)
        140  Release C01     → Pass(C01, Release)
        150  Release LeftShift → Pass(LeftShift, Release)
        160  Press C01       → Stroke(C01, left, Press)
        170  Release C01     → Stroke(C01, left, Release)
        180  Release Muhenkan
        ",
    );
}

#[test]
/// 003 US3-1: どちらが先でも無限: 文字キーの判定待ちに期限はなく、10 秒後に押した親指キーと組む（SC-003）。
fn both_unlimited_char_waits_for_thumb_without_deadline() {
    let mut judge = Judge::new(&dedicated(Unlimited::Both), nicola(), Box::new(NoTrace));
    let mut out = Vec::new();
    let c01 = PhysicalKey::from_name("C01").unwrap();
    judge.on_event(
        KeyEvent {
            key: c01,
            action: KeyAction::Press,
            time: 0,
        },
        &mut out,
    );
    assert_eq!(judge.next_deadline(), None);
    judge.on_timer(u64::MAX, &mut out);
    assert!(out.is_empty());

    check_with(
        dedicated(Unlimited::Both),
        "
        0      Press C01
        10000  Press Muhenkan → Stroke(C01, left, Press)
        10010  Release C01   → Stroke(C01, left, Release)
        10020  Press C02     → Stroke(C02, left, Press)   （親指キーを押したまま: 連続シフト）
        10030  Release C02   → Stroke(C02, left, Release)
        10040  Release Muhenkan
        ",
    );
}

#[test]
/// 003 US3-2〜4: 単独打鍵の文字は、離したとき、または次の文字キーを押したときに確定し、リピートしない。
fn both_unlimited_single_char_confirms_on_release_or_next_key() {
    let config = dedicated(Unlimited::Both);
    check_with(
        config,
        "
        0     Press C01
        500   Press C01                           （判定待ちのリピートは届けない）
        1000  Press C01
        1500  Release C01    → Stroke(C01, normal, Press) Stroke(C01, normal, Release)
        ",
    );
    check_with(
        config,
        "
        0    Press C01
        500  Press C02       → Stroke(C01, normal, Press)
        510  Release C01     → Stroke(C01, normal, Release)
        520  Release C02     → Stroke(C02, normal, Press) Stroke(C02, normal, Release)
        ",
    );
}

#[test]
/// 003 US3-5: どちらが先でも無限でも、判定時間のうちは 001 の規則（逐次打鍵の判定）で決める。
fn both_unlimited_keeps_overlap_rule_within_judge_time() {
    check_with(
        dedicated(Unlimited::Both),
        "
        0    Press C01
        40   Press Muhenkan                      （t1 = 40）
        45   Release C01     → Stroke(C01, normal, Press) Stroke(C01, normal, Release)   （t2 = 5: 逐次打鍵）
        90   (期限)                              （親指キーは単独打鍵: 届けない）
        100  Press C02       → Stroke(C02, left, Press)
        110  Release C02     → Stroke(C02, left, Release)
        120  Release Muhenkan
        ",
    );
}

#[test]
/// 003 Edge Cases: どちらが先でも無限の判定待ちの文字キーは、`flush`（切替・終了・設定の反映）で通常面に確定する。
fn both_unlimited_flush_confirms_pending_char() {
    let layout = nicola();
    let mut judge = Judge::new(&dedicated(Unlimited::Both), layout, Box::new(NoTrace));
    let mut out = Vec::new();
    let c01 = PhysicalKey::from_name("C01").unwrap();
    judge.on_event(
        KeyEvent {
            key: c01,
            action: KeyAction::Press,
            time: 0,
        },
        &mut out,
    );
    judge.flush(&mut out);
    assert_eq!(
        out,
        vec![Output::Stroke {
            key: c01,
            face: layout.normal_face(),
            action: KeyAction::Press
        }]
    );
}

/// 文字キーが先のときだけ無限にし、親指キーの単独打鍵は届ける設定。
fn char_first_with_single_stroke() -> JudgeConfig {
    JudgeConfig {
        unlimited: Unlimited::CharFirst,
        ..JudgeConfig::default()
    }
}

#[test]
/// 003 US3-7: 文字キーが先のとき無限: 単独打鍵を届ける設定でも、文字キーの判定待ちに期限はなく、10 秒後の親指キーと組む。
/// 同時打鍵に使った親指キーは、変換・無変換を届けない。
fn char_first_unlimited_pairs_late_thumb_even_with_single_stroke() {
    let config = char_first_with_single_stroke();
    let mut judge = Judge::new(&config, nicola(), Box::new(NoTrace));
    let mut out = Vec::new();
    judge.on_event(
        KeyEvent {
            key: PhysicalKey::from_name("C01").unwrap(),
            action: KeyAction::Press,
            time: 0,
        },
        &mut out,
    );
    assert_eq!(judge.next_deadline(), None);

    check_with(
        config,
        "
        0      Press C01
        500    Press C01                          （判定待ちのリピートは届けない）
        10000  Press Muhenkan → Stroke(C01, left, Press)
        10010  Release C01   → Stroke(C01, left, Release)
        10020  Release Muhenkan
        ",
    );
}

#[test]
/// 003 US3-8・9: 文字キーが先のとき無限でも、親指キーが先のときは 001 のまま: 単独打鍵は変換・無変換を届け、連続シフトはない。
/// 期限の後の文字キーは、離したときに通常面で確定する。
fn char_first_unlimited_keeps_thumb_first_as_mvp() {
    check_with(
        char_first_with_single_stroke(),
        "
        0    Press Henkan
        30   Release Henkan  → Pass(Henkan, Press) Pass(Henkan, Release)
        100  Press Muhenkan
        150  (期限)          → Pass(Muhenkan, Press)
        170  Press C01                            （連続シフトなし: 文字キーの判定待ち。期限なし）
        900  Release C01     → Stroke(C01, normal, Press) Stroke(C01, normal, Release)
        950  Release Muhenkan → Pass(Muhenkan, Release)
        ",
    );
    // 親指キー → 文字キーを判定時間のうちに押せば、001 と同じく同時打鍵
    check_with(
        char_first_with_single_stroke(),
        "
        0    Press Muhenkan
        10   Press C06
        20   (期限)          → Stroke(C06, left, Press)
        30   Release C06     → Stroke(C06, left, Release)
        40   Release Muhenkan
        ",
    );
}
