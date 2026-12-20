//! 送るキーイベントへの符号化（contracts/kbd-encoding.md、research.md R-02・R-03）。
//!
//! 判定の出力（`Output`）を、常駐部が送るストローク（`RawStroke`）の列にする。
//! 仮想修飾キー・濁点キーのスキャンコードと VK は、この 1 か所にだけ定義する（憲章 原則 VII DRY）。
//! レイアウト DLL の表の生成（`cargo xtask gen-kbd`）も、ここの値を使う。
//!
//! 符号化は入力モードを知らない（FR-011）。英数入力でも、かなで濁音になる (キー, 面) なら濁点キーを送る。
//! レイアウト DLL が、英数では濁点キーに何も出さない（FR-012）。

use crate::judge::Output;
use crate::key::CHAR_KEYS;
use crate::key::{KeyAction, PhysicalKey};
use crate::layout::{InputMode, Layout, Mark, Role, char_of};

/// 仮想修飾キーなど、本ソフトが送る特別なキー 1 つ分の値（contracts/kbd-encoding.md）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VirtualKey {
    /// 送るスキャンコード（`E0` 拡張なし）
    pub scan: u16,
    /// レイアウト DLL がこのスキャンコードに割り当てる VK
    pub vk: u8,
}

impl VirtualKey {
    /// 送るときの物理キー。
    pub const fn key(self) -> PhysicalKey {
        PhysicalKey::new(self.scan)
    }
}

/// 左シフト面の仮想修飾キー L。VK は決定、スキャンコードは暫定（T016 で選び直す）。
pub const LEFT_FACE_MODIFIER: VirtualKey = VirtualKey {
    scan: 0x6B,
    vk: 0xC1,
};
/// 右シフト面の仮想修飾キー R。VK は決定、スキャンコードは暫定（T016 で選び直す）。
pub const RIGHT_FACE_MODIFIER: VirtualKey = VirtualKey {
    scan: 0x6C,
    vk: 0xC2,
};
/// 濁点用の仮想修飾キー M（R-03 の候補 1）。値は暫定。
pub const MARK_MODIFIER: VirtualKey = VirtualKey {
    scan: 0x6D,
    vk: 0xDF,
};
/// 濁点キー。VK は JIS の「@ ゛」キー（`VK_OEM_3`）と同じ。スキャンコードは暫定。
pub const DAKUTEN_KEY: VirtualKey = VirtualKey {
    scan: 0x6F,
    vk: 0xC0,
};
/// 半濁点キー。VK は JIS の「[ ゜」キー（`VK_OEM_4`）と同じ。スキャンコードは暫定。
pub const HANDAKUTEN_KEY: VirtualKey = VirtualKey {
    scan: 0x74,
    vk: 0xDB,
};

/// 役割に対応する面の仮想修飾キー。
pub const fn face_modifier(role: Role) -> VirtualKey {
    match role {
        Role::LeftThumb => LEFT_FACE_MODIFIER,
        Role::RightThumb => RIGHT_FACE_MODIFIER,
    }
}

/// 濁点・半濁点に対応する濁点キー。
pub const fn mark_key(mark: Mark) -> VirtualKey {
    match mark {
        Mark::Dakuten => DAKUTEN_KEY,
        Mark::Handakuten => HANDAKUTEN_KEY,
    }
}

/// 送るストローク 1 つ（contracts/engine-api.md `RawStroke`）。Interception の型には依存しない。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RawStroke {
    /// スキャンコードと `E0` 拡張の有無
    pub key: PhysicalKey,
    pub action: KeyAction,
}

impl RawStroke {
    pub const fn press(key: PhysicalKey) -> Self {
        Self {
            key,
            action: KeyAction::Press,
        }
    }

    pub const fn release(key: PhysicalKey) -> Self {
        Self {
            key,
            action: KeyAction::Release,
        }
    }
}

/// 判定の出力を送るストロークにする。表は作るときに配列表から引いておき、キー処理の経路では引くだけにする（憲章 原則 V）。
#[derive(Clone, Debug)]
pub struct Encoder {
    /// 面ごとの仮想修飾キー（面の番号の順）。通常面は空
    face_modifiers: Vec<Vec<PhysicalKey>>,
    /// 文字キー × 面 → 続けて送る濁点・半濁点（`CHAR_KEYS` の順、その中は面の順）
    marks: Vec<Option<Mark>>,
    face_count: usize,
}

impl Encoder {
    pub fn new(layout: &Layout) -> Self {
        let face_modifiers = layout
            .faces
            .iter()
            .map(|face| face.with.iter().map(|&r| face_modifier(r).key()).collect())
            .collect();
        let face_count = layout.faces.len();
        let mut marks = Vec::with_capacity(CHAR_KEYS.len() * face_count);
        for (_, key) in CHAR_KEYS {
            for face in 0..face_count {
                let face = crate::layout::FaceId(face as u8);
                marks.push(char_of(layout, key, face, InputMode::Kana).and_then(|o| o.mark));
            }
        }
        Self {
            face_modifiers,
            marks,
            face_count,
        }
    }

    /// 出力を、送るストロークの列にして `out` に追加する（contracts/kbd-encoding.md の「文字キー 1 打鍵のストローク列」）。
    ///
    /// - `Stroke` の押下（リピートも同じ）: 面の仮想修飾キーの押下 → 文字キーの押下 → 仮想修飾キーの解放 →
    ///   （かなで濁音・半濁音なら）M の押下 → 濁点キーの押下 → M の解放 → 濁点キーの解放。
    /// - `Stroke` の解放: 文字キーの解放だけ。
    /// - `Pass`: そのまま。
    pub fn encode(&self, output: &Output, out: &mut Vec<RawStroke>) {
        match *output {
            Output::Pass(event) => out.push(RawStroke {
                key: event.key,
                action: event.action,
            }),
            Output::Stroke {
                key,
                action: KeyAction::Release,
                ..
            } => out.push(RawStroke::release(key)),
            Output::Stroke {
                key,
                face,
                action: KeyAction::Press,
            } => {
                let face = usize::from(face.0);
                let modifiers = self.face_modifiers.get(face).map_or(&[][..], Vec::as_slice);
                out.extend(modifiers.iter().map(|&m| RawStroke::press(m)));
                out.push(RawStroke::press(key));
                out.extend(modifiers.iter().rev().map(|&m| RawStroke::release(m)));
                let mark = key
                    .char_index()
                    .filter(|_| face < self.face_count)
                    .and_then(|i| self.marks[i * self.face_count + face]);
                if let Some(mark) = mark {
                    let mark = mark_key(mark).key();
                    out.extend([
                        RawStroke::press(MARK_MODIFIER.key()),
                        RawStroke::press(mark),
                        RawStroke::release(MARK_MODIFIER.key()),
                        RawStroke::release(mark),
                    ]);
                }
            }
        }
    }
}

/// 本ソフトが送る特別なキーのすべて（重なりの検査と、レイアウト DLL の生成に使う）。
pub const VIRTUAL_KEYS: [VirtualKey; 5] = [
    LEFT_FACE_MODIFIER,
    RIGHT_FACE_MODIFIER,
    MARK_MODIFIER,
    DAKUTEN_KEY,
    HANDAKUTEN_KEY,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    /// 特別なキーのスキャンコードは、互いにも、配列表の文字キー・名前のある物理キーとも重ならない。
    fn virtual_keys_do_not_collide() {
        for (i, a) in VIRTUAL_KEYS.iter().enumerate() {
            for b in &VIRTUAL_KEYS[i + 1..] {
                assert_ne!(a.scan, b.scan);
            }
            assert!(!a.key().is_char_key(), "{:#04x}", a.scan);
            assert!(a.key().name().is_none(), "{:#04x}", a.scan);
        }
        // 修飾キーの VK は互いに異なる（濁点キーは JIS のキーと同じ VK を共有する）
        let modifiers = [LEFT_FACE_MODIFIER, RIGHT_FACE_MODIFIER, MARK_MODIFIER];
        for (i, a) in modifiers.iter().enumerate() {
            for b in &modifiers[i + 1..] {
                assert_ne!(a.vk, b.vk);
            }
        }
    }
}
