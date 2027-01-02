//! 符号化のテスト（tasks.md T024、contracts/kbd-encoding.md の「文字キー 1 打鍵のストローク列」）。

use morote_core::encoding::{
    DAKUTEN_KEY, Encoder, HANDAKUTEN_KEY, LEFT_FACE_MODIFIER, MARK_MODIFIER, MARK_SHIFT,
    RIGHT_FACE_MODIFIER, RawStroke,
};
use morote_core::judge::Output;
use morote_core::key::{CHAR_KEYS, KeyAction, KeyEvent, PhysicalKey};
use morote_core::layout::{FaceId, InputMode, Mark, Role, char_of, nicola};

fn key(name: &str) -> PhysicalKey {
    PhysicalKey::from_name(name).unwrap()
}

fn press(key: PhysicalKey) -> RawStroke {
    RawStroke::press(key)
}

fn release(key: PhysicalKey) -> RawStroke {
    RawStroke::release(key)
}

fn encode(output: Output) -> Vec<RawStroke> {
    let mut out = Vec::new();
    Encoder::new(nicola()).encode(&output, &mut out);
    out
}

fn stroke(key: PhysicalKey, face: FaceId, action: KeyAction) -> Output {
    Output::Stroke { key, face, action }
}

#[test]
/// 通常面の押下は文字キーの押下 1 つだけ（仮想修飾キーを付けない。R-02）。
fn normal_face_press_is_single_stroke() {
    let layout = nicola();
    let out = encode(stroke(key("C01"), layout.normal_face(), KeyAction::Press));
    assert_eq!(out, [press(key("C01"))]);
}

#[test]
/// 左・右シフト面の押下は、面の仮想修飾キーの押下 → 文字キーの押下 → 仮想修飾キーの解放。
fn shifted_face_press_wraps_with_face_modifier() {
    let layout = nicola();
    let left = layout.face_for(Role::LeftThumb).unwrap();
    let right = layout.face_for(Role::RightThumb).unwrap();
    let l = LEFT_FACE_MODIFIER.key();
    let r = RIGHT_FACE_MODIFIER.key();
    // C01 左 =「を」、C10 右 =「っ」（清音）
    assert_eq!(
        encode(stroke(key("C01"), left, KeyAction::Press)),
        [press(l), press(key("C01")), release(l)]
    );
    assert_eq!(
        encode(stroke(key("C10"), right, KeyAction::Press)),
        [press(r), press(key("C10")), release(r)]
    );
}

#[test]
/// 濁音・半濁音の後に、Shift の押下 → M の押下 → 濁点キーの押下 → M の解放 → Shift の解放 → 濁点キーの解放 を送る
/// （R-03 の候補 1。Shift は Google 日本語入力のため。contracts/kbd-encoding.md）。
fn voiced_kana_appends_mark_key() {
    let layout = nicola();
    let left = layout.face_for(Role::LeftThumb).unwrap();
    let right = layout.face_for(Role::RightThumb).unwrap();
    let m = MARK_MODIFIER.key();
    let r = RIGHT_FACE_MODIFIER.key();
    let l = LEFT_FACE_MODIFIER.key();
    let d = DAKUTEN_KEY.key();
    let h = HANDAKUTEN_KEY.key();
    let shift = PhysicalKey::from_name("LeftShift").unwrap();
    assert_eq!(MARK_SHIFT, shift);
    // C02 右 =「じ」
    assert_eq!(
        encode(stroke(key("C02"), right, KeyAction::Press)),
        [
            press(r),
            press(key("C02")),
            release(r),
            press(shift),
            press(m),
            press(d),
            release(m),
            release(shift),
            release(d)
        ]
    );
    // C01 右 =「ゔ」（ｳ と濁点）
    assert_eq!(
        encode(stroke(key("C01"), right, KeyAction::Press)),
        [
            press(r),
            press(key("C01")),
            release(r),
            press(shift),
            press(m),
            press(d),
            release(m),
            release(shift),
            release(d)
        ]
    );
    // B06 左 =「ぷ」
    assert_eq!(
        encode(stroke(key("B06"), left, KeyAction::Press)),
        [
            press(l),
            press(key("B06")),
            release(l),
            press(shift),
            press(m),
            press(h),
            release(m),
            release(shift),
            release(h)
        ]
    );
}

#[test]
/// 全文字キー × 全面で、ストローク列が contracts/kbd-encoding.md の規則どおりになる。
fn every_key_and_face_follows_contract() {
    let layout = nicola();
    let encoder = Encoder::new(layout);
    for (position, key) in CHAR_KEYS {
        for (index, face) in layout.faces.iter().enumerate() {
            let face_id = FaceId(index as u8);
            let mut expected = Vec::new();
            let modifiers: Vec<PhysicalKey> = face
                .with
                .iter()
                .map(|role| match role {
                    Role::LeftThumb => LEFT_FACE_MODIFIER.key(),
                    Role::RightThumb => RIGHT_FACE_MODIFIER.key(),
                })
                .collect();
            expected.extend(modifiers.iter().map(|&m| press(m)));
            expected.push(press(key));
            expected.extend(modifiers.iter().rev().map(|&m| release(m)));
            match char_of(layout, key, face_id, InputMode::Kana).and_then(|o| o.mark) {
                Some(Mark::Dakuten) => expected.extend([
                    press(MARK_SHIFT),
                    press(MARK_MODIFIER.key()),
                    press(DAKUTEN_KEY.key()),
                    release(MARK_MODIFIER.key()),
                    release(MARK_SHIFT),
                    release(DAKUTEN_KEY.key()),
                ]),
                Some(Mark::Handakuten) => expected.extend([
                    press(MARK_SHIFT),
                    press(MARK_MODIFIER.key()),
                    press(HANDAKUTEN_KEY.key()),
                    release(MARK_MODIFIER.key()),
                    release(MARK_SHIFT),
                    release(HANDAKUTEN_KEY.key()),
                ]),
                None => {}
            }
            let mut out = Vec::new();
            encoder.encode(&stroke(key, face_id, KeyAction::Press), &mut out);
            assert_eq!(out, expected, "{position} {}", face.id);
            // 解放は文字キーの解放だけ
            out.clear();
            encoder.encode(&stroke(key, face_id, KeyAction::Release), &mut out);
            assert_eq!(out, [release(key)], "{position} {}", face.id);
        }
    }
}

#[test]
/// 通常面の文字は濁音・半濁音でないので、通常面では濁点キーを送らない。
fn normal_face_never_sends_mark() {
    let layout = nicola();
    for (position, key) in CHAR_KEYS {
        let out = encode(stroke(key, layout.normal_face(), KeyAction::Press));
        assert_eq!(out, [press(key)], "{position}");
    }
}

#[test]
/// リピート（押下の繰り返し）は、同じ列をもう一度送る。
fn repeat_sends_same_sequence_again() {
    let layout = nicola();
    let right = layout.face_for(Role::RightThumb).unwrap();
    let encoder = Encoder::new(layout);
    let mut first = Vec::new();
    encoder.encode(&stroke(key("C02"), right, KeyAction::Press), &mut first);
    let mut both = Vec::new();
    encoder.encode(&stroke(key("C02"), right, KeyAction::Press), &mut both);
    encoder.encode(&stroke(key("C02"), right, KeyAction::Press), &mut both);
    assert_eq!(both.len(), first.len() * 2);
    assert_eq!(&both[..first.len()], &first[..]);
    assert_eq!(&both[first.len()..], &first[..]);
}

#[test]
/// `Pass` はそのまま送る（`E0` 拡張の有無も保つ）。
fn pass_is_sent_unchanged() {
    for name in ["Esc", "Muhenkan", "RightCtrl", "C01"] {
        for action in [KeyAction::Press, KeyAction::Release] {
            let event = KeyEvent {
                key: key(name),
                action,
                time: 0,
            };
            assert_eq!(
                encode(Output::Pass(event)),
                [RawStroke {
                    key: key(name),
                    action
                }],
                "{name}"
            );
        }
    }
}

#[test]
/// 送った押下には必ず解放が対になる（押下の列の中で、仮想修飾キーと濁点キーは閉じている）。
fn press_sequence_releases_all_virtual_keys() {
    let layout = nicola();
    let encoder = Encoder::new(layout);
    for (position, key) in CHAR_KEYS {
        for index in 0..layout.faces.len() {
            let mut out = Vec::new();
            encoder.encode(
                &stroke(key, FaceId(index as u8), KeyAction::Press),
                &mut out,
            );
            let mut down = Vec::new();
            for s in &out {
                match s.action {
                    KeyAction::Press => down.push(s.key),
                    KeyAction::Release => {
                        let i = down.iter().position(|k| *k == s.key).unwrap();
                        down.remove(i);
                    }
                }
            }
            // 押したままなのは文字キーだけ（利用者が離したときに解放を送る）
            assert_eq!(down, [key], "{position} {index}");
        }
    }
}
