//! 切替・緊急脱出のキー操作の検出と、操作に使ったキーの握りつぶし（research.md R-11、data-model.md §8、FR-023、FR-024）。
//!
//! 判定より前の段で、押下中のキーの集合を見る。キー操作のキーがすべて押下中になった時点で成立し、
//! 成立させた最後のキーの押下と、その後の解放（とリピート）を握りつぶす。それより前に押したキーは通常どおり届ける。
//! 押下中のキーの集合は固定の大きさで持ち、キー処理の経路でメモリを確保しない（憲章 原則 V）。

use crate::key::{KeyAction, KeyEvent, PhysicalKey};

/// 緊急脱出のキー操作（`LeftCtrl + RightCtrl + Esc`。設定によらず固定。FR-024）。
pub const EMERGENCY_KEYS: [PhysicalKey; 3] = [
    PhysicalKey::new(0x1D),      // LeftCtrl
    PhysicalKey::extended(0x1D), // RightCtrl
    PhysicalKey::new(0x01),      // Esc
];

/// 覚えておく押下中のキーの最大数。これを超えて押されたキーは数えない（キー操作の検出に使えないだけで、入力は届く）。
const HELD_CAPACITY: usize = 16;
/// 切替のキー操作のキーの最大数（data-model.md §7 `Config.toggle.keys` は 2〜4 個）。
pub const TOGGLE_CAPACITY: usize = 4;

/// 成立したキー操作。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chord {
    /// 変換の有効・無効の切替（FR-023）
    Toggle,
    /// 緊急脱出（FR-024）
    Emergency,
}

/// キーイベント 1 つの扱い。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    /// 通常どおり後ろの段に渡す
    Forward,
    /// 握りつぶす（キー操作に使った最後のキーの押下・リピート・解放）
    Swallow,
    /// キー操作が成立した。このイベント（最後のキーの押下）は握りつぶす
    Fired(Chord),
}

/// キー操作の検出の状態（data-model.md §8 の「キー操作の検出の状態」）。
#[derive(Clone)]
pub struct ChordDetector {
    toggle: [PhysicalKey; TOGGLE_CAPACITY],
    toggle_len: usize,
    held: [Option<PhysicalKey>; HELD_CAPACITY],
    /// 握りつぶしている押下中のキー
    swallowed: [Option<PhysicalKey>; HELD_CAPACITY],
}

/// どのキーが押されているかを出さない（FR-026）。
impl std::fmt::Debug for ChordDetector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChordDetector")
            .field("held", &self.held.iter().flatten().count())
            .field("swallowed", &self.swallowed.iter().flatten().count())
            .finish_non_exhaustive()
    }
}

impl ChordDetector {
    /// 切替のキー操作のキーから作る。`TOGGLE_CAPACITY` を超えた分は使わない（設定の検証で 2〜4 個にしている）。
    pub fn new(toggle: &[PhysicalKey]) -> Self {
        let mut keys = [PhysicalKey::new(0); TOGGLE_CAPACITY];
        let toggle_len = toggle.len().min(TOGGLE_CAPACITY);
        keys[..toggle_len].copy_from_slice(&toggle[..toggle_len]);
        Self {
            toggle: keys,
            toggle_len,
            held: [None; HELD_CAPACITY],
            swallowed: [None; HELD_CAPACITY],
        }
    }

    /// 切替のキー操作を変える（設定の反映。押下中のキーの状態は保つ）。
    pub fn set_toggle(&mut self, toggle: &[PhysicalKey]) {
        let held = self.held;
        let swallowed = self.swallowed;
        *self = Self::new(toggle);
        self.held = held;
        self.swallowed = swallowed;
    }

    /// キーイベントを 1 つ見る。`toggle_enabled` が偽なら、切替のキー操作は成立させない（`Failsafe` のとき）。
    pub fn on_event(&mut self, event: &KeyEvent, toggle_enabled: bool) -> Filter {
        let key = event.key;
        match event.action {
            KeyAction::Press => {
                if contains(&self.held, key) {
                    // リピート。キー操作は二重に成立させない
                    return if contains(&self.swallowed, key) {
                        Filter::Swallow
                    } else {
                        Filter::Forward
                    };
                }
                insert(&mut self.held, key);
                let chord = if self.completes(&EMERGENCY_KEYS, key) {
                    Some(Chord::Emergency)
                } else if toggle_enabled
                    && self.toggle_len > 0
                    && self.completes(&self.toggle[..self.toggle_len], key)
                {
                    Some(Chord::Toggle)
                } else {
                    None
                };
                match chord {
                    Some(chord) => {
                        insert(&mut self.swallowed, key);
                        Filter::Fired(chord)
                    }
                    None => Filter::Forward,
                }
            }
            KeyAction::Release => {
                remove(&mut self.held, key);
                if remove(&mut self.swallowed, key) {
                    Filter::Swallow
                } else {
                    Filter::Forward
                }
            }
        }
    }

    /// `key` がキー操作のキーで、押下中のキーにキー操作のキーがすべてそろったか（ほかのキーが混じっていてもよい）。
    /// 押下中のキーの集合があふれて `key` を覚えられなかったときも成立させる（緊急脱出を常に使えるように）。
    fn completes(&self, chord: &[PhysicalKey], key: PhysicalKey) -> bool {
        chord.contains(&key) && chord.iter().all(|k| *k == key || contains(&self.held, *k))
    }
}

fn contains(set: &[Option<PhysicalKey>], key: PhysicalKey) -> bool {
    set.contains(&Some(key))
}

fn insert(set: &mut [Option<PhysicalKey>], key: PhysicalKey) {
    if contains(set, key) {
        return;
    }
    if let Some(slot) = set.iter_mut().find(|s| s.is_none()) {
        *slot = Some(key);
    }
}

/// 取り除いたら `true`。
fn remove(set: &mut [Option<PhysicalKey>], key: PhysicalKey) -> bool {
    match set.iter_mut().find(|s| **s == Some(key)) {
        Some(slot) => {
            *slot = None;
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> PhysicalKey {
        PhysicalKey::from_name(name).unwrap()
    }

    fn detector() -> ChordDetector {
        ChordDetector::new(&[key("LeftCtrl"), key("RightCtrl"), key("F12")])
    }

    fn press(d: &mut ChordDetector, name: &str) -> Filter {
        d.on_event(
            &KeyEvent {
                key: key(name),
                action: KeyAction::Press,
                time: 0,
            },
            true,
        )
    }

    fn release(d: &mut ChordDetector, name: &str) -> Filter {
        d.on_event(
            &KeyEvent {
                key: key(name),
                action: KeyAction::Release,
                time: 0,
            },
            true,
        )
    }

    #[test]
    /// 緊急脱出の定数は、キーの名前の対応表と同じキー。
    fn emergency_keys_match_names() {
        assert_eq!(
            EMERGENCY_KEYS,
            [key("LeftCtrl"), key("RightCtrl"), key("Esc")]
        );
    }

    #[test]
    /// 切替は、最後のキーで成立する。最後のキーの押下・リピート・解放は握りつぶし、前に押したキーは届ける。
    fn toggle_fires_on_last_key_and_swallows_only_it() {
        let mut d = detector();
        assert_eq!(press(&mut d, "LeftCtrl"), Filter::Forward);
        assert_eq!(press(&mut d, "RightCtrl"), Filter::Forward);
        assert_eq!(press(&mut d, "F12"), Filter::Fired(Chord::Toggle));
        assert_eq!(
            press(&mut d, "F12"),
            Filter::Swallow,
            "リピートで二重に成立しない"
        );
        assert_eq!(
            press(&mut d, "LeftCtrl"),
            Filter::Forward,
            "Ctrl のリピートは届ける"
        );
        assert_eq!(release(&mut d, "F12"), Filter::Swallow);
        assert_eq!(release(&mut d, "RightCtrl"), Filter::Forward);
        assert_eq!(release(&mut d, "LeftCtrl"), Filter::Forward);
        // 握りつぶしは 1 回の押下と解放の分だけ
        assert_eq!(press(&mut d, "F12"), Filter::Forward);
        assert_eq!(release(&mut d, "F12"), Filter::Forward);
    }

    #[test]
    /// 押す順序によらない。成立させたキー（ここでは RightCtrl）が握りつぶされる。
    fn order_does_not_matter() {
        let mut d = detector();
        assert_eq!(press(&mut d, "F12"), Filter::Forward);
        assert_eq!(press(&mut d, "LeftCtrl"), Filter::Forward);
        assert_eq!(press(&mut d, "RightCtrl"), Filter::Fired(Chord::Toggle));
        assert_eq!(release(&mut d, "F12"), Filter::Forward);
        assert_eq!(release(&mut d, "RightCtrl"), Filter::Swallow);
    }

    #[test]
    /// ほかのキーが混じっていても成立する（Shift を押したまま、など）。
    fn extra_keys_do_not_prevent_chords() {
        let mut d = detector();
        press(&mut d, "LeftShift");
        press(&mut d, "LeftCtrl");
        press(&mut d, "RightCtrl");
        assert_eq!(press(&mut d, "Esc"), Filter::Fired(Chord::Emergency));
    }

    #[test]
    /// キー操作のキーを離してから押し直せば、もう一度成立する。
    fn chord_fires_again_after_release() {
        let mut d = detector();
        press(&mut d, "LeftCtrl");
        press(&mut d, "RightCtrl");
        assert_eq!(press(&mut d, "F12"), Filter::Fired(Chord::Toggle));
        release(&mut d, "F12");
        assert_eq!(press(&mut d, "F12"), Filter::Fired(Chord::Toggle));
    }

    #[test]
    /// キーが足りなければ成立しない。片方の Ctrl だけでは何も起きない。
    fn incomplete_chord_does_not_fire() {
        let mut d = detector();
        assert_eq!(press(&mut d, "LeftCtrl"), Filter::Forward);
        assert_eq!(press(&mut d, "F12"), Filter::Forward);
        assert_eq!(press(&mut d, "Esc"), Filter::Forward);
    }

    #[test]
    /// 切替が無効（`Failsafe`）でも、緊急脱出は成立する。切替のキーは届ける。
    fn emergency_works_when_toggle_disabled() {
        let mut d = detector();
        let ev = |name: &str| KeyEvent {
            key: key(name),
            action: KeyAction::Press,
            time: 0,
        };
        assert_eq!(d.on_event(&ev("LeftCtrl"), false), Filter::Forward);
        assert_eq!(d.on_event(&ev("RightCtrl"), false), Filter::Forward);
        assert_eq!(d.on_event(&ev("F12"), false), Filter::Forward);
        assert_eq!(
            d.on_event(&ev("Esc"), false),
            Filter::Fired(Chord::Emergency)
        );
    }

    #[test]
    /// 切替のキー操作を変えても、押下中のキーの状態は保つ。
    fn set_toggle_keeps_held_keys() {
        let mut d = detector();
        press(&mut d, "LeftCtrl");
        press(&mut d, "RightCtrl");
        d.set_toggle(&[key("LeftCtrl"), key("RightCtrl"), key("F11")]);
        assert_eq!(press(&mut d, "F12"), Filter::Forward);
        assert_eq!(press(&mut d, "F11"), Filter::Fired(Chord::Toggle));
    }

    #[test]
    /// 押下中のキーが多すぎても、あふれた分を数えないだけで、すべて届ける。そのときも緊急脱出は成立する。
    fn overflow_is_forwarded_and_emergency_still_works() {
        let mut d = detector();
        press(&mut d, "LeftCtrl");
        press(&mut d, "RightCtrl");
        for (name, _) in crate::key::CHAR_KEYS.iter().take(HELD_CAPACITY + 4) {
            assert_eq!(press(&mut d, name), Filter::Forward);
        }
        assert_eq!(press(&mut d, "Esc"), Filter::Fired(Chord::Emergency));
    }
}
