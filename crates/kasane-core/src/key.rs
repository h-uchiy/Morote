//! 物理キーとキーイベント（data-model.md §1、§2）。
//!
//! 物理キーはキーボード上の位置で識別し、スキャンコード（セット 1）と `E0` 拡張の有無の組で表す。
//! 名前とスキャンコードの対応は、この 1 か所にだけ定義する（憲章 原則 VII DRY）。

use std::fmt;

/// キーボード上の 1 つのキー（data-model.md §1 `PhysicalKey`）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PhysicalKey {
    /// スキャンコード（セット 1）
    pub code: u16,
    /// `E0` 拡張のキーか
    pub extended: bool,
}

impl PhysicalKey {
    /// 拡張でないキー。
    pub const fn new(code: u16) -> Self {
        Self {
            code,
            extended: false,
        }
    }

    /// `E0` 拡張のキー。
    pub const fn extended(code: u16) -> Self {
        Self {
            code,
            extended: true,
        }
    }

    /// 名前から物理キーを引く。対応表にない名前なら `None`。
    pub fn from_name(name: &str) -> Option<Self> {
        KEY_NAMES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, key)| *key)
    }

    /// 物理キーの名前。対応表にないキーなら `None`。
    pub fn name(self) -> Option<&'static str> {
        KEY_NAMES
            .iter()
            .find(|(_, key)| *key == self)
            .map(|(n, _)| *n)
    }

    /// 配列表の文字キー（位置コード `E01`〜`B11` の 48 キー）か。
    pub fn is_char_key(self) -> bool {
        CHAR_KEYS.iter().any(|(_, key)| *key == self)
    }

    /// 文字キーの番号（`CHAR_KEYS` の添字）。文字キーでなければ `None`。
    pub fn char_index(self) -> Option<usize> {
        CHAR_KEYS.iter().position(|(_, key)| *key == self)
    }

    /// 文字キーの位置コード（`E01` など）。文字キーでなければ `None`。
    pub fn position_code(self) -> Option<&'static str> {
        CHAR_KEYS
            .iter()
            .find(|(_, key)| *key == self)
            .map(|(n, _)| *n)
    }

    /// Shift・Ctrl・Alt・Windows キーのいずれかか（FR-008）。
    pub fn is_modifier(self) -> bool {
        MODIFIER_KEYS.contains(&self)
    }
}

impl fmt::Debug for PhysicalKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.name() {
            Some(name) => write!(f, "PhysicalKey({name})"),
            None if self.extended => write!(f, "PhysicalKey(E0 {:#04x})", self.code),
            None => write!(f, "PhysicalKey({:#04x})", self.code),
        }
    }
}

/// 押下か解放か（data-model.md §2 `KeyEvent.action`）。
///
/// 押したままのキーのリピートは、同じキーの `Press` が解放の前に続くことで表す。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum KeyAction {
    Press,
    Release,
}

/// 時刻（マイクロ秒）。常駐部がストロークを受け取った時刻で、単調に増加する
/// （data-model.md §2 `KeyEvent.time`）。エンジンは現在時刻を自分で取得しない（憲章 原則 II）。
pub type Timestamp = u64;

/// エンジンへの入力（data-model.md §2 `KeyEvent`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyEvent {
    pub key: PhysicalKey,
    pub action: KeyAction,
    pub time: Timestamp,
}

/// 文字キー（位置コードとスキャンコード）。JIS 配列（OADG 109A）の 48 キー。
/// 位置コードは NICOLA 規格書と同じ。
pub const CHAR_KEYS: [(&str, PhysicalKey); 48] = [
    ("E01", PhysicalKey::new(0x02)),
    ("E02", PhysicalKey::new(0x03)),
    ("E03", PhysicalKey::new(0x04)),
    ("E04", PhysicalKey::new(0x05)),
    ("E05", PhysicalKey::new(0x06)),
    ("E06", PhysicalKey::new(0x07)),
    ("E07", PhysicalKey::new(0x08)),
    ("E08", PhysicalKey::new(0x09)),
    ("E09", PhysicalKey::new(0x0A)),
    ("E10", PhysicalKey::new(0x0B)),
    ("E11", PhysicalKey::new(0x0C)),
    ("E12", PhysicalKey::new(0x0D)),
    ("E13", PhysicalKey::new(0x7D)),
    ("D01", PhysicalKey::new(0x10)),
    ("D02", PhysicalKey::new(0x11)),
    ("D03", PhysicalKey::new(0x12)),
    ("D04", PhysicalKey::new(0x13)),
    ("D05", PhysicalKey::new(0x14)),
    ("D06", PhysicalKey::new(0x15)),
    ("D07", PhysicalKey::new(0x16)),
    ("D08", PhysicalKey::new(0x17)),
    ("D09", PhysicalKey::new(0x18)),
    ("D10", PhysicalKey::new(0x19)),
    ("D11", PhysicalKey::new(0x1A)),
    ("D12", PhysicalKey::new(0x1B)),
    ("C01", PhysicalKey::new(0x1E)),
    ("C02", PhysicalKey::new(0x1F)),
    ("C03", PhysicalKey::new(0x20)),
    ("C04", PhysicalKey::new(0x21)),
    ("C05", PhysicalKey::new(0x22)),
    ("C06", PhysicalKey::new(0x23)),
    ("C07", PhysicalKey::new(0x24)),
    ("C08", PhysicalKey::new(0x25)),
    ("C09", PhysicalKey::new(0x26)),
    ("C10", PhysicalKey::new(0x27)),
    ("C11", PhysicalKey::new(0x28)),
    ("C12", PhysicalKey::new(0x2B)),
    ("B01", PhysicalKey::new(0x2C)),
    ("B02", PhysicalKey::new(0x2D)),
    ("B03", PhysicalKey::new(0x2E)),
    ("B04", PhysicalKey::new(0x2F)),
    ("B05", PhysicalKey::new(0x30)),
    ("B06", PhysicalKey::new(0x31)),
    ("B07", PhysicalKey::new(0x32)),
    ("B08", PhysicalKey::new(0x33)),
    ("B09", PhysicalKey::new(0x34)),
    ("B10", PhysicalKey::new(0x35)),
    ("B11", PhysicalKey::new(0x73)),
];

/// Shift・Ctrl・Alt・Windows キー（FR-008）。
const MODIFIER_KEYS: [PhysicalKey; 8] = [
    PhysicalKey::new(0x2A),      // LeftShift
    PhysicalKey::new(0x36),      // RightShift
    PhysicalKey::new(0x1D),      // LeftCtrl
    PhysicalKey::extended(0x1D), // RightCtrl
    PhysicalKey::new(0x38),      // LeftAlt
    PhysicalKey::extended(0x38), // RightAlt
    PhysicalKey::extended(0x5B), // LeftWin
    PhysicalKey::extended(0x5C), // RightWin
];

/// 文字キー以外の、名前で指定できるキー。設定ファイル（親指キー、切替のキー操作）で使う。
const OTHER_KEYS: [(&str, PhysicalKey); 51] = [
    ("Esc", PhysicalKey::new(0x01)),
    ("F1", PhysicalKey::new(0x3B)),
    ("F2", PhysicalKey::new(0x3C)),
    ("F3", PhysicalKey::new(0x3D)),
    ("F4", PhysicalKey::new(0x3E)),
    ("F5", PhysicalKey::new(0x3F)),
    ("F6", PhysicalKey::new(0x40)),
    ("F7", PhysicalKey::new(0x41)),
    ("F8", PhysicalKey::new(0x42)),
    ("F9", PhysicalKey::new(0x43)),
    ("F10", PhysicalKey::new(0x44)),
    ("F11", PhysicalKey::new(0x57)),
    ("F12", PhysicalKey::new(0x58)),
    ("HankakuZenkaku", PhysicalKey::new(0x29)),
    ("Backspace", PhysicalKey::new(0x0E)),
    ("Tab", PhysicalKey::new(0x0F)),
    ("Enter", PhysicalKey::new(0x1C)),
    ("CapsLock", PhysicalKey::new(0x3A)),
    ("LeftShift", PhysicalKey::new(0x2A)),
    ("RightShift", PhysicalKey::new(0x36)),
    ("LeftCtrl", PhysicalKey::new(0x1D)),
    ("RightCtrl", PhysicalKey::extended(0x1D)),
    ("LeftAlt", PhysicalKey::new(0x38)),
    ("RightAlt", PhysicalKey::extended(0x38)),
    ("LeftWin", PhysicalKey::extended(0x5B)),
    ("RightWin", PhysicalKey::extended(0x5C)),
    ("Apps", PhysicalKey::extended(0x5D)),
    ("Space", PhysicalKey::new(0x39)),
    ("Muhenkan", PhysicalKey::new(0x7B)),
    ("Henkan", PhysicalKey::new(0x79)),
    ("KatakanaHiragana", PhysicalKey::new(0x70)),
    ("Insert", PhysicalKey::extended(0x52)),
    ("Delete", PhysicalKey::extended(0x53)),
    ("Home", PhysicalKey::extended(0x47)),
    ("End", PhysicalKey::extended(0x4F)),
    ("PageUp", PhysicalKey::extended(0x49)),
    ("PageDown", PhysicalKey::extended(0x51)),
    ("Up", PhysicalKey::extended(0x48)),
    ("Down", PhysicalKey::extended(0x50)),
    ("Left", PhysicalKey::extended(0x4B)),
    ("Right", PhysicalKey::extended(0x4D)),
    ("PrintScreen", PhysicalKey::extended(0x37)),
    ("ScrollLock", PhysicalKey::new(0x46)),
    ("Pause", PhysicalKey::new(0x45)),
    ("NumLock", PhysicalKey::extended(0x45)),
    ("NumpadEnter", PhysicalKey::extended(0x1C)),
    ("NumpadDivide", PhysicalKey::extended(0x35)),
    ("NumpadMultiply", PhysicalKey::new(0x37)),
    ("NumpadSubtract", PhysicalKey::new(0x4A)),
    ("NumpadAdd", PhysicalKey::new(0x4E)),
    ("NumpadDecimal", PhysicalKey::new(0x53)),
];

/// 名前とキーの対応表（文字キーとそれ以外）。
static KEY_NAMES: std::sync::LazyLock<Vec<(&'static str, PhysicalKey)>> =
    std::sync::LazyLock::new(|| CHAR_KEYS.iter().chain(OTHER_KEYS.iter()).copied().collect());

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    /// 名前とキーが往復する。
    fn name_and_key_round_trip() {
        for (name, key) in KEY_NAMES.iter() {
            assert_eq!(PhysicalKey::from_name(name), Some(*key), "{name}");
            assert_eq!(key.name(), Some(*name), "{name}");
        }
    }

    #[test]
    /// 名前もキーも重複しない。
    fn names_and_keys_are_unique() {
        let names: HashSet<_> = KEY_NAMES.iter().map(|(n, _)| n).collect();
        let keys: HashSet<_> = KEY_NAMES.iter().map(|(_, k)| k).collect();
        assert_eq!(names.len(), KEY_NAMES.len());
        assert_eq!(keys.len(), KEY_NAMES.len());
    }

    #[test]
    /// 文字キーは 48 個で、どれも修飾キーではない。
    fn char_keys_are_48_and_not_modifiers() {
        assert_eq!(CHAR_KEYS.len(), 48);
        for (name, key) in CHAR_KEYS {
            assert!(key.is_char_key(), "{name}");
            assert!(!key.is_modifier(), "{name}");
            assert_eq!(key.position_code(), Some(name));
        }
    }

    #[test]
    /// Shift・Ctrl・Alt・Windows キーだけを修飾キーと判定する。
    fn modifier_detection() {
        for name in [
            "LeftShift",
            "RightShift",
            "LeftCtrl",
            "RightCtrl",
            "LeftAlt",
            "RightAlt",
            "LeftWin",
            "RightWin",
        ] {
            let key = PhysicalKey::from_name(name).unwrap();
            assert!(key.is_modifier(), "{name}");
            assert!(!key.is_char_key(), "{name}");
        }
        for name in ["Muhenkan", "Henkan", "Space", "Esc", "F12"] {
            assert!(
                !PhysicalKey::from_name(name).unwrap().is_modifier(),
                "{name}"
            );
        }
    }

    #[test]
    /// 知らない名前は見つからない（大文字・小文字も区別する）。
    fn unknown_name_is_not_found() {
        assert_eq!(PhysicalKey::from_name("Foo"), None);
        assert_eq!(PhysicalKey::from_name("e01"), None);
    }
}
