//! セッションのテスト（tasks.md T025、contracts/engine-api.md の「セッション」）。
//!
//! 判定と符号化を通したストロークが返ること（T025）と、切替・緊急脱出・一括解放の状態（T043、data-model.md §8）を確かめる。

use morote_core::config::Config;
use morote_core::encoding::{
    DAKUTEN_KEY, MARK_MODIFIER, MARK_SHIFT, RIGHT_FACE_MODIFIER, RawStroke,
};
use morote_core::key::{KeyAction, KeyEvent, PhysicalKey};
use morote_core::layout::nicola;
use morote_core::session::{Control, Session, SessionState};
use morote_core::trace::NoTrace;

const MS: u64 = 1000;

fn key(name: &str) -> PhysicalKey {
    PhysicalKey::from_name(name).unwrap()
}

fn session() -> Session {
    Session::new(&Config::default(), nicola(), Box::new(NoTrace))
}

fn input(session: &mut Session, name: &str, action: KeyAction, time_ms: u64) -> Vec<RawStroke> {
    let mut out = Vec::new();
    let event = KeyEvent {
        key: key(name),
        action,
        time: time_ms * MS,
    };
    assert_eq!(session.on_input(event, &mut out), Control::Continue);
    out
}

#[test]
/// 単独打鍵は期限で確定し、文字キーの押下 1 つになる。解放は文字キーの解放。
fn single_press_confirms_at_deadline() {
    let mut s = session();
    assert!(input(&mut s, "C01", KeyAction::Press, 0).is_empty());
    assert_eq!(s.next_deadline(), Some(50 * MS));
    let mut out = Vec::new();
    s.on_timer(49 * MS, &mut out);
    assert!(out.is_empty(), "期限より前は何もしない");
    s.on_timer(50 * MS, &mut out);
    assert_eq!(out, [RawStroke::press(key("C01"))]);
    assert_eq!(s.next_deadline(), None);
    assert_eq!(
        input(&mut s, "C01", KeyAction::Release, 80),
        [RawStroke::release(key("C01"))]
    );
}

#[test]
/// 親指キー → 文字キーの同時打鍵は、面の仮想修飾キーと濁点キーを付けたストロークになる（C02 右 =「じ」）。
fn thumb_then_char_encodes_face_and_mark() {
    let mut s = session();
    assert!(input(&mut s, "Henkan", KeyAction::Press, 0).is_empty());
    assert!(input(&mut s, "C02", KeyAction::Press, 10).is_empty());
    // 親指キー → 文字キーの判定待ちの期限は tc + (tc − tm) = 20 ミリ秒
    assert_eq!(s.next_deadline(), Some(20 * MS));
    let mut out = Vec::new();
    s.on_timer(20 * MS, &mut out);
    let r = RIGHT_FACE_MODIFIER.key();
    let m = MARK_MODIFIER.key();
    let d = DAKUTEN_KEY.key();
    assert_eq!(
        out,
        [
            RawStroke::press(r),
            RawStroke::press(key("C02")),
            RawStroke::release(r),
            RawStroke::press(MARK_SHIFT),
            RawStroke::press(m),
            RawStroke::press(d),
            RawStroke::release(m),
            RawStroke::release(MARK_SHIFT),
            RawStroke::release(d),
        ]
    );
    assert_eq!(
        input(&mut s, "C02", KeyAction::Release, 60),
        [RawStroke::release(key("C02"))]
    );
    // 同時打鍵に使った親指キーの解放は送らない
    assert!(input(&mut s, "Henkan", KeyAction::Release, 70).is_empty());
}

#[test]
/// 変換の対象外のキーはそのまま送る。
fn other_keys_pass_through() {
    let mut s = session();
    assert_eq!(
        input(&mut s, "Esc", KeyAction::Press, 0),
        [RawStroke::press(key("Esc"))]
    );
    assert_eq!(
        input(&mut s, "Esc", KeyAction::Release, 10),
        [RawStroke::release(key("Esc"))]
    );
    assert_eq!(s.next_deadline(), None);
}

#[test]
/// `out` には追加するだけで、前の内容を消さない。
fn output_is_appended() {
    let mut s = session();
    let mut out = vec![RawStroke::press(key("Esc"))];
    let event = KeyEvent {
        key: key("Esc"),
        action: KeyAction::Release,
        time: 0,
    };
    s.on_input(event, &mut out);
    assert_eq!(
        out,
        [RawStroke::press(key("Esc")), RawStroke::release(key("Esc"))]
    );
}

/// キーイベントを 1 つ渡し、指示とストロークを返す。
fn step(
    session: &mut Session,
    name: &str,
    action: KeyAction,
    time_ms: u64,
) -> (Control, Vec<RawStroke>) {
    let mut out = Vec::new();
    let event = KeyEvent {
        key: key(name),
        action,
        time: time_ms * MS,
    };
    let control = session.on_input(event, &mut out);
    (control, out)
}

fn sorted(mut strokes: Vec<RawStroke>) -> Vec<RawStroke> {
    strokes.sort_by_key(|s| (s.key, s.action == KeyAction::Release));
    strokes
}

#[test]
/// 切替: 判定待ちのキーを確定してから素通しになり、送ったキー（Ctrl）を解放する。F12 は届けない。もう一度で変換に戻る。
fn toggle_flushes_pending_then_bypasses_and_back() {
    let mut s = session();
    assert!(
        input(&mut s, "C01", KeyAction::Press, 0).is_empty(),
        "判定待ち"
    );
    let lc = input(&mut s, "LeftCtrl", KeyAction::Press, 10);
    let rc = input(&mut s, "RightCtrl", KeyAction::Press, 11);
    assert!(lc.contains(&RawStroke::press(key("LeftCtrl"))), "{lc:?}");
    assert_eq!(rc, [RawStroke::press(key("RightCtrl"))]);
    let (control, out) = step(&mut s, "F12", KeyAction::Press, 12);
    assert_eq!(control, Control::Continue);
    assert_eq!(s.state(), SessionState::Bypassed);
    // C01 は Ctrl を押したときに確定済み（FR-008）か、ここで確定する。どちらでも、送ったキーはすべて解放される
    assert!(
        !out.contains(&RawStroke::press(key("F12"))),
        "F12 は届けない"
    );
    assert!(out.contains(&RawStroke::release(key("LeftCtrl"))));
    assert!(out.contains(&RawStroke::release(key("RightCtrl"))));
    assert!(out.contains(&RawStroke::release(key("C01"))));
    assert_eq!(s.next_deadline(), None);
    // F12 の解放も届けない。Ctrl の解放は素通し
    assert!(input(&mut s, "F12", KeyAction::Release, 20).is_empty());
    assert_eq!(
        input(&mut s, "RightCtrl", KeyAction::Release, 21),
        [RawStroke::release(key("RightCtrl"))]
    );
    assert_eq!(
        input(&mut s, "LeftCtrl", KeyAction::Release, 22),
        [RawStroke::release(key("LeftCtrl"))]
    );
    // 素通しでは、文字キーも親指キーもそのまま
    assert_eq!(
        input(&mut s, "Henkan", KeyAction::Press, 30),
        [RawStroke::press(key("Henkan"))]
    );
    assert_eq!(
        input(&mut s, "C02", KeyAction::Press, 31),
        [RawStroke::press(key("C02"))]
    );
    assert_eq!(s.next_deadline(), None);
    input(&mut s, "C02", KeyAction::Release, 40);
    input(&mut s, "Henkan", KeyAction::Release, 41);
    // もう一度で変換に戻る
    input(&mut s, "LeftCtrl", KeyAction::Press, 50);
    input(&mut s, "RightCtrl", KeyAction::Press, 51);
    let (_, out) = step(&mut s, "F12", KeyAction::Press, 52);
    assert_eq!(s.state(), SessionState::Active);
    assert!(out.is_empty(), "{out:?}");
    input(&mut s, "F12", KeyAction::Release, 53);
    input(&mut s, "RightCtrl", KeyAction::Release, 54);
    input(&mut s, "LeftCtrl", KeyAction::Release, 55);
    assert!(
        input(&mut s, "C01", KeyAction::Press, 100).is_empty(),
        "また判定待ちになる"
    );
    assert_eq!(s.next_deadline(), Some(150 * MS));
}

#[test]
/// 素通しに移るとき、判定待ちの文字キーは確定してから解放する（押下と解放が対になる）。
fn toggle_with_custom_keys_flushes_pending_char() {
    let mut config = Config::default();
    config.toggle.keys = vec![key("F11"), key("F12")];
    let mut s = Session::new(&config, nicola(), Box::new(NoTrace));
    assert!(
        input(&mut s, "C01", KeyAction::Press, 0).is_empty(),
        "判定待ち"
    );
    let f11 = input(&mut s, "F11", KeyAction::Press, 10);
    // F11 の押下で C01 が確定し、F11 が届く
    assert_eq!(
        f11,
        [RawStroke::press(key("C01")), RawStroke::press(key("F11"))]
    );
    let (_, out) = step(&mut s, "F12", KeyAction::Press, 11);
    assert_eq!(s.state(), SessionState::Bypassed);
    assert_eq!(
        sorted(out),
        sorted(vec![
            RawStroke::release(key("C01")),
            RawStroke::release(key("F11"))
        ])
    );
    // 離したときの C01 の解放は素通し（重ねて解放しても害はない）
    assert_eq!(
        input(&mut s, "C01", KeyAction::Release, 20),
        [RawStroke::release(key("C01"))]
    );
}

#[test]
/// 緊急脱出: 送ったまま解放していないキーをすべて解放して `Exit`。Esc は届けない。設定によらない。
fn emergency_releases_everything_and_exits() {
    let mut config = Config::default();
    config.toggle.keys = vec![key("F11"), key("F12")];
    let mut s = Session::new(&config, nicola(), Box::new(NoTrace));
    // 文字キーを押したまま（確定済み）
    input(&mut s, "C01", KeyAction::Press, 0);
    let mut out = Vec::new();
    s.on_timer(50 * MS, &mut out);
    assert_eq!(out, [RawStroke::press(key("C01"))]);
    input(&mut s, "LeftCtrl", KeyAction::Press, 60);
    input(&mut s, "RightCtrl", KeyAction::Press, 61);
    let (control, out) = step(&mut s, "Esc", KeyAction::Press, 62);
    assert_eq!(control, Control::Exit);
    assert!(!out.contains(&RawStroke::press(key("Esc"))));
    assert_eq!(
        sorted(out),
        sorted(vec![
            RawStroke::release(key("C01")),
            RawStroke::release(key("LeftCtrl")),
            RawStroke::release(key("RightCtrl")),
        ])
    );
}

#[test]
/// 緊急脱出は素通しの間も使える。
fn emergency_works_while_bypassed() {
    let mut s = session();
    input(&mut s, "LeftCtrl", KeyAction::Press, 0);
    input(&mut s, "RightCtrl", KeyAction::Press, 1);
    step(&mut s, "F12", KeyAction::Press, 2);
    assert_eq!(s.state(), SessionState::Bypassed);
    input(&mut s, "F12", KeyAction::Release, 3);
    let (control, out) = step(&mut s, "Esc", KeyAction::Press, 4);
    assert_eq!(control, Control::Exit);
    // 素通しで届けた Ctrl の押下も解放する（切替のときに一度解放したが、リピートなどで押下を送っていれば再び解放する）
    assert!(!out.contains(&RawStroke::press(key("Esc"))));
}

#[test]
/// 一括解放: 送ったキーをすべて解放して `Failsafe` になり、以後は素通し。切替では戻らないが、緊急脱出は使える。
fn release_all_enters_failsafe() {
    let mut s = session();
    input(&mut s, "LeftShift", KeyAction::Press, 0);
    let mut out = Vec::new();
    s.release_all(&mut out);
    assert_eq!(out, [RawStroke::release(key("LeftShift"))]);
    assert_eq!(s.state(), SessionState::Failsafe);
    assert_eq!(
        input(&mut s, "C01", KeyAction::Press, 10),
        [RawStroke::press(key("C01"))]
    );
    assert_eq!(s.next_deadline(), None);
    input(&mut s, "LeftCtrl", KeyAction::Press, 20);
    input(&mut s, "RightCtrl", KeyAction::Press, 21);
    let (control, out) = step(&mut s, "F12", KeyAction::Press, 22);
    assert_eq!(control, Control::Continue);
    assert_eq!(s.state(), SessionState::Failsafe);
    assert_eq!(
        out,
        [RawStroke::press(key("F12"))],
        "切替は働かず、F12 も届く"
    );
    let (control, _) = step(&mut s, "Esc", KeyAction::Press, 23);
    assert_eq!(control, Control::Exit);
}

#[test]
/// 設定の切替: 判定待ちのキーを先に確定してから、新しい判定時間・親指キーで判定する（FR-022。T055）。
fn apply_config_flushes_pending_then_uses_new_settings() {
    let mut s = session();
    assert!(
        input(&mut s, "C01", KeyAction::Press, 0).is_empty(),
        "判定待ち"
    );
    let mut config = Config::default();
    config.judge.time_ms = 100;
    config.thumb.left = key("Space");
    let mut out = Vec::new();
    s.apply_config(&config, &mut out);
    assert_eq!(
        out,
        [RawStroke::press(key("C01"))],
        "判定待ちは単独打鍵として確定する"
    );
    assert_eq!(s.next_deadline(), None);
    assert_eq!(
        input(&mut s, "C01", KeyAction::Release, 10),
        [RawStroke::release(key("C01"))]
    );
    // 新しい判定時間（100 ms）
    assert!(input(&mut s, "C06", KeyAction::Press, 200).is_empty());
    assert_eq!(s.next_deadline(), Some(300 * MS));
    let mut out = Vec::new();
    s.on_timer(300 * MS, &mut out);
    input(&mut s, "C06", KeyAction::Release, 310);
    // 新しい左親指キー（Space）: Space + C01 =「を」（左シフト面）
    assert!(input(&mut s, "Space", KeyAction::Press, 400).is_empty());
    assert!(input(&mut s, "C01", KeyAction::Press, 420).is_empty());
    let mut out = Vec::new();
    s.on_timer(440 * MS, &mut out);
    let l = morote_core::encoding::LEFT_FACE_MODIFIER.key();
    assert_eq!(
        out,
        [
            RawStroke::press(l),
            RawStroke::press(key("C01")),
            RawStroke::release(l)
        ]
    );
    // もとの左親指キー（無変換）は、もう親指キーではないのでそのまま届く
    input(&mut s, "C01", KeyAction::Release, 450);
    input(&mut s, "Space", KeyAction::Release, 460);
    assert_eq!(
        input(&mut s, "Muhenkan", KeyAction::Press, 500),
        [RawStroke::press(key("Muhenkan"))]
    );
}

#[test]
/// 設定の切替で、新しい切替のキー操作が効き、もとの操作は効かなくなる（T055）。
fn apply_config_changes_toggle_keys() {
    let mut s = session();
    let mut config = Config::default();
    config.toggle.keys = vec![key("LeftCtrl"), key("RightCtrl"), key("F11")];
    s.apply_config(&config, &mut Vec::new());
    input(&mut s, "LeftCtrl", KeyAction::Press, 0);
    input(&mut s, "RightCtrl", KeyAction::Press, 1);
    let (_, out) = step(&mut s, "F12", KeyAction::Press, 2);
    assert_eq!(out, [RawStroke::press(key("F12"))], "もとの操作は効かない");
    assert_eq!(s.state(), SessionState::Active);
    input(&mut s, "F12", KeyAction::Release, 3);
    step(&mut s, "F11", KeyAction::Press, 4);
    assert_eq!(s.state(), SessionState::Bypassed);
}

/// 詳細レベルの切替を集める `TraceSink`。
#[derive(Clone, Default)]
struct EnabledLog(std::sync::Arc<std::sync::Mutex<Vec<bool>>>);

impl morote_core::trace::TraceSink for EnabledLog {
    fn record(&mut self, _event: &morote_core::trace::TraceEvent) {}

    fn set_enabled(&mut self, enabled: bool) {
        self.0.lock().unwrap().push(enabled);
    }
}

#[test]
/// 起動時と設定の反映のたびに、`log.debug` を記録先に伝える（T063）。
fn log_debug_is_passed_to_trace_sink() {
    let sink = EnabledLog::default();
    let mut s = Session::new(&Config::default(), nicola(), Box::new(sink.clone()));
    let mut config = Config::default();
    config.log.debug = true;
    s.apply_config(&config, &mut Vec::new());
    assert_eq!(*sink.0.lock().unwrap(), [false, true]);
}

#[test]
/// `toggle`（メニューの操作。data-model.md §1）: 判定待ちのキーを確定し、送ったキーを解放して `Bypassed` になる。もう一度で `Active` に戻る。
fn toggle_from_active_flushes_pending_and_releases() {
    let mut s = session();
    // 期限で確定して押したままの C02 と、判定待ちの C01
    assert!(input(&mut s, "C02", KeyAction::Press, 0).is_empty());
    let mut out = Vec::new();
    s.on_timer(200 * MS, &mut out);
    assert_eq!(out, [RawStroke::press(key("C02"))]);
    assert!(
        input(&mut s, "C01", KeyAction::Press, 210).is_empty(),
        "判定待ち"
    );
    let mut out = Vec::new();
    s.toggle(&mut out);
    assert_eq!(s.state(), SessionState::Bypassed);
    assert_eq!(s.next_deadline(), None);
    // 判定待ちの C01 は確定して押下され、送ったキー（C01 と C02）はすべて解放される
    let presses: Vec<_> = out
        .iter()
        .filter(|r| r.action == KeyAction::Press)
        .collect();
    assert_eq!(presses, [&RawStroke::press(key("C01"))], "{out:?}");
    assert!(out.contains(&RawStroke::release(key("C01"))), "{out:?}");
    assert!(out.contains(&RawStroke::release(key("C02"))), "{out:?}");
    // 素通しでは文字キーがそのまま届く
    assert_eq!(
        input(&mut s, "C03", KeyAction::Press, 220),
        [RawStroke::press(key("C03"))]
    );
    for name in ["C01", "C02", "C03"] {
        input(&mut s, name, KeyAction::Release, 230);
    }
    let mut out = Vec::new();
    s.toggle(&mut out);
    assert_eq!(s.state(), SessionState::Active);
    assert!(out.is_empty(), "{out:?}");
    assert!(
        input(&mut s, "C01", KeyAction::Press, 300).is_empty(),
        "また判定待ちになる"
    );
}

#[test]
/// `toggle` は `Failsafe` では何もしない（切替のキー操作と同じ。data-model.md §1）。
fn toggle_does_nothing_in_failsafe() {
    let mut s = session();
    let mut out = Vec::new();
    s.release_all(&mut out);
    out.clear();
    s.toggle(&mut out);
    assert_eq!(s.state(), SessionState::Failsafe);
    assert!(out.is_empty(), "{out:?}");
}

#[test]
/// `toggle` は、切替のキー操作と同じストロークを出す（同じ処理を使う。research.md R-09）。
fn toggle_matches_toggle_chord() {
    // 切替のキー操作（F11 + F12）で切り替える
    let mut config = Config::default();
    config.toggle.keys = vec![key("F11"), key("F12")];
    let mut by_chord = Session::new(&config, nicola(), Box::new(NoTrace));
    input(&mut by_chord, "LeftShift", KeyAction::Press, 0);
    input(&mut by_chord, "C01", KeyAction::Press, 10);
    let mut chord_out = input(&mut by_chord, "F11", KeyAction::Press, 20);
    chord_out.extend(step(&mut by_chord, "F12", KeyAction::Press, 21).1);
    // 同じ入力の後、F11 を押してから toggle で切り替える
    let mut by_call = Session::new(&config, nicola(), Box::new(NoTrace));
    input(&mut by_call, "LeftShift", KeyAction::Press, 0);
    input(&mut by_call, "C01", KeyAction::Press, 10);
    let mut call_out = input(&mut by_call, "F11", KeyAction::Press, 20);
    by_call.toggle(&mut call_out);
    assert_eq!(by_chord.state(), SessionState::Bypassed);
    assert_eq!(by_call.state(), SessionState::Bypassed);
    assert_eq!(sorted(chord_out), sorted(call_out));
}

#[test]
/// 003 の Edge Cases: 動作中に単独打鍵の扱いとリピートの設定を切り替えても、届けた押下には解放が続き、届けていない押下の解放は届けない。
fn apply_config_switches_dedicated_thumb_and_repeat_keeping_pairs() {
    let mut s = session();
    // 既定の設定: 変換キーの単独打鍵は届く
    assert!(input(&mut s, "Henkan", KeyAction::Press, 0).is_empty());
    let mut out = Vec::new();
    s.on_timer(50 * MS, &mut out);
    assert_eq!(out, [RawStroke::press(key("Henkan"))]);

    // 変換キーを押したまま、単独打鍵を届けない・リピートさせない設定に切り替える
    let mut config = Config::default();
    config.thumb.single_stroke = false;
    config.judge.repeat = false;
    let mut out = Vec::new();
    s.apply_config(&config, &mut out);
    assert!(out.is_empty());
    assert_eq!(
        input(&mut s, "Henkan", KeyAction::Release, 100),
        [RawStroke::release(key("Henkan"))],
        "切り替える前に届けた押下には解放を届ける"
    );

    // 文字キーを押して 1 秒後に無変換キーを押すと、左シフト面（C01 左 =「を」）。リピートは届かない
    assert!(input(&mut s, "C01", KeyAction::Press, 200).is_empty());
    assert_eq!(s.next_deadline(), None);
    let l = morote_core::encoding::LEFT_FACE_MODIFIER.key();
    assert_eq!(
        input(&mut s, "Muhenkan", KeyAction::Press, 1200),
        [
            RawStroke::press(l),
            RawStroke::press(key("C01")),
            RawStroke::release(l)
        ]
    );
    assert!(input(&mut s, "C01", KeyAction::Press, 1700).is_empty());
    input(&mut s, "C01", KeyAction::Release, 1710);

    // 無変換キーを押したまま既定の設定に戻す: 届けていない押下の解放は届けない
    let mut out = Vec::new();
    s.apply_config(&Config::default(), &mut out);
    assert!(out.is_empty());
    assert!(input(&mut s, "Muhenkan", KeyAction::Release, 1800).is_empty());
}
