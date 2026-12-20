//! セッションのテスト（tasks.md T025、contracts/engine-api.md の「セッション」）。
//!
//! この段階では状態は `Active` だけ。判定と符号化を通したストロークが返ることを確かめる。

use kasane_core::config::Config;
use kasane_core::encoding::{DAKUTEN_KEY, MARK_MODIFIER, RIGHT_FACE_MODIFIER, RawStroke};
use kasane_core::key::{KeyAction, KeyEvent, PhysicalKey};
use kasane_core::layout::nicola;
use kasane_core::session::{Control, Session};
use kasane_core::trace::NoTrace;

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
            RawStroke::press(m),
            RawStroke::press(d),
            RawStroke::release(m),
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
