//! 日本語 106/109 キーボードの、文字キー以外の表（research.md R-04、tasks.md T031）。
//!
//! レイアウト DLL のうち、配列表（layouts/nicola.toml）・JIS 配列の英数（`morote_core::jis`）・
//! 符号化（`morote_core::encoding`）から作れない部分を、本ソフトのデータとして書いたものである。
//! スキャンコードと VK の対応、キーの名前、日本語用のキーの動作（NLS）は、Windows 標準の日本語キーボード
//! （`kbd106.dll`）と同じ入力になるように書いている。同じかどうかは、ビルドした DLL を
//! その PC の `kbd106.dll` と照らし合わせる結合テスト（crates/morote/tests/kbd_dll.rs、T026）で確かめる。

/// `ausVK` のフラグ（kbd.h）。
pub const KBDEXT: u16 = 0x100;
pub const KBDMULTIVK: u16 = 0x200;
pub const KBDSPECIAL: u16 = 0x400;
pub const KBDNUMPAD: u16 = 0x800;

/// スキャンコード（`E0` なし）→ VK（フラグ付き）。ここにないスキャンコードは割り当てなし（`0xFF`）。
/// 文字キー（`morote_core::key::CHAR_KEYS`）の VK もここで決める。
pub const SCAN_TO_VK: &[(u8, u16)] = &[
    (0x01, 0x1B),                          // Esc
    (0x02, 0x31),                          // 1（E01）
    (0x03, 0x32),                          // 2
    (0x04, 0x33),                          // 3
    (0x05, 0x34),                          // 4
    (0x06, 0x35),                          // 5
    (0x07, 0x36),                          // 6
    (0x08, 0x37),                          // 7
    (0x09, 0x38),                          // 8
    (0x0A, 0x39),                          // 9
    (0x0B, 0x30),                          // 0
    (0x0C, 0xBD),                          // -（VK_OEM_MINUS）
    (0x0D, 0xDE),                          // ^（VK_OEM_7）
    (0x0E, 0x08),                          // Backspace
    (0x0F, 0x09),                          // Tab
    (0x10, 0x51),                          // Q（D01）
    (0x11, 0x57),                          // W
    (0x12, 0x45),                          // E
    (0x13, 0x52),                          // R
    (0x14, 0x54),                          // T
    (0x15, 0x59),                          // Y
    (0x16, 0x55),                          // U
    (0x17, 0x49),                          // I
    (0x18, 0x4F),                          // O
    (0x19, 0x50),                          // P
    (0x1A, 0xC0),                          // @（VK_OEM_3）
    (0x1B, 0xDB),                          // [（VK_OEM_4）
    (0x1C, 0x0D),                          // Enter
    (0x1D, 0xA2),                          // 左 Ctrl
    (0x1E, 0x41),                          // A（C01）
    (0x1F, 0x53),                          // S
    (0x20, 0x44),                          // D
    (0x21, 0x46),                          // F
    (0x22, 0x47),                          // G
    (0x23, 0x48),                          // H
    (0x24, 0x4A),                          // J
    (0x25, 0x4B),                          // K
    (0x26, 0x4C),                          // L
    (0x27, 0xBB),                          // ;（VK_OEM_PLUS）
    (0x28, 0xBA),                          // :（VK_OEM_1）
    (0x29, KBDSPECIAL | 0xF3),             // 半角/全角（VK_DBE_SBCSCHAR）
    (0x2A, 0xA0),                          // 左 Shift
    (0x2B, 0xDD),                          // ]（VK_OEM_6）
    (0x2C, 0x5A),                          // Z（B01）
    (0x2D, 0x58),                          // X
    (0x2E, 0x43),                          // C
    (0x2F, 0x56),                          // V
    (0x30, 0x42),                          // B
    (0x31, 0x4E),                          // N
    (0x32, 0x4D),                          // M
    (0x33, 0xBC),                          // ,（VK_OEM_COMMA）
    (0x34, 0xBE),                          // .（VK_OEM_PERIOD）
    (0x35, 0xBF),                          // /（VK_OEM_2）
    (0x36, KBDEXT | 0xA1),                 // 右 Shift
    (0x37, KBDMULTIVK | 0x6A),             // テンキーの *
    (0x38, 0xA4),                          // 左 Alt
    (0x39, 0x20),                          // Space
    (0x3A, KBDSPECIAL | 0xF0),             // 英数（VK_DBE_ALPHANUMERIC）
    (0x3B, 0x70),                          // F1
    (0x3C, 0x71),                          // F2
    (0x3D, 0x72),                          // F3
    (0x3E, 0x73),                          // F4
    (0x3F, 0x74),                          // F5
    (0x40, 0x75),                          // F6
    (0x41, 0x76),                          // F7
    (0x42, 0x77),                          // F8
    (0x43, 0x78),                          // F9
    (0x44, 0x79),                          // F10
    (0x45, KBDEXT | KBDMULTIVK | 0x90),    // Num Lock
    (0x46, KBDMULTIVK | 0x91),             // Scroll Lock
    (0x47, KBDSPECIAL | KBDNUMPAD | 0x24), // テンキーの 7（Home）
    (0x48, KBDSPECIAL | KBDNUMPAD | 0x26), // テンキーの 8（↑）
    (0x49, KBDSPECIAL | KBDNUMPAD | 0x21), // テンキーの 9（Page Up）
    (0x4A, 0x6D),                          // テンキーの -
    (0x4B, KBDSPECIAL | KBDNUMPAD | 0x25), // テンキーの 4（←）
    (0x4C, KBDSPECIAL | KBDNUMPAD | 0x0C), // テンキーの 5（Clear）
    (0x4D, KBDSPECIAL | KBDNUMPAD | 0x27), // テンキーの 6（→）
    (0x4E, 0x6B),                          // テンキーの +
    (0x4F, KBDSPECIAL | KBDNUMPAD | 0x23), // テンキーの 1（End）
    (0x50, KBDSPECIAL | KBDNUMPAD | 0x28), // テンキーの 2（↓）
    (0x51, KBDSPECIAL | KBDNUMPAD | 0x22), // テンキーの 3（Page Down）
    (0x52, KBDSPECIAL | KBDNUMPAD | 0x2D), // テンキーの 0（Insert）
    (0x53, KBDSPECIAL | KBDNUMPAD | 0x2E), // テンキーの .（Delete）
    (0x54, 0x2C),                          // Sys Req（Alt + Print Screen）
    (0x57, 0x7A),                          // F11
    (0x58, 0x7B),                          // F12
    (0x59, 0x0C),                          // テンキーの =（VK_CLEAR）
    (0x5A, 0xFC),                          // VK_NONAME
    (0x5B, 0xFC),                          // VK_NONAME
    (0x5C, 0xFC),                          // VK_NONAME
    (0x5D, 0xF9),                          // VK_EREOF
    (0x5F, 0xFC),                          // VK_NONAME
    (0x64, 0x7C),                          // F13
    (0x65, 0x7D),                          // F14
    (0x66, 0x7E),                          // F15
    (0x67, 0x7F),                          // F16
    (0x68, 0x80),                          // F17
    (0x69, 0x81),                          // F18
    (0x6A, 0x82),                          // F19
    (0x6B, 0x83),                          // F20
    (0x6C, 0x84),                          // F21
    (0x6D, 0x85),                          // F22
    (0x6E, 0x86),                          // F23
    (0x70, KBDSPECIAL | 0xF2),             // ひらがな（VK_DBE_HIRAGANA）
    (0x73, 0xE2),                          // ろ（VK_OEM_102。B11）
    (0x76, 0x87),                          // F24
    (0x79, KBDSPECIAL | 0x1C),             // 変換（VK_CONVERT）
    (0x7B, KBDSPECIAL | 0x1D),             // 無変換（VK_NONCONVERT）
    (0x7C, 0x09),                          // Tab（F13 の位置。ブラジルなどのキーボード）
    (0x7D, 0xDC),                          // ¥（VK_OEM_5。E13）
    (0x7E, 0xC2),                          // テンキーの ,（ブラジル）
    (0x7F, 0xEC),                          // OEM 固有
];

/// `E0` 付きのスキャンコード → VK（フラグ付き）。
pub const E0_SCAN_TO_VK: &[(u8, u16)] = &[
    (0x10, KBDEXT | 0xB1),              // 前のトラック
    (0x19, KBDEXT | 0xB0),              // 次のトラック
    (0x1C, KBDEXT | 0x0D),              // テンキーの Enter
    (0x1D, KBDEXT | 0xA3),              // 右 Ctrl
    (0x20, KBDEXT | 0xAD),              // ミュート
    (0x21, KBDEXT | 0xB7),              // 電卓
    (0x22, KBDEXT | 0xB3),              // 再生/一時停止
    (0x24, KBDEXT | 0xB2),              // 停止
    (0x2E, KBDEXT | 0xAE),              // 音量を下げる
    (0x30, KBDEXT | 0xAF),              // 音量を上げる
    (0x32, KBDEXT | 0xAC),              // ブラウザーのホーム
    (0x35, KBDEXT | 0x6F),              // テンキーの /
    (0x37, KBDEXT | 0x2C),              // Print Screen
    (0x38, KBDEXT | 0xA5),              // 右 Alt
    (0x46, KBDEXT | 0x03),              // Break
    (0x47, KBDEXT | 0x24),              // Home
    (0x48, KBDEXT | 0x26),              // ↑
    (0x49, KBDEXT | 0x21),              // Page Up
    (0x4B, KBDEXT | 0x25),              // ←
    (0x4D, KBDEXT | 0x27),              // →
    (0x4F, KBDEXT | 0x23),              // End
    (0x50, KBDEXT | 0x28),              // ↓
    (0x51, KBDEXT | 0x22),              // Page Down
    (0x52, KBDEXT | 0x2D),              // Insert
    (0x53, KBDEXT | 0x2E),              // Delete
    (0x5B, KBDEXT | 0x5B),              // 左 Windows
    (0x5C, KBDEXT | 0x5C),              // 右 Windows
    (0x5D, KBDEXT | 0x5D),              // アプリケーション
    (0x5F, KBDEXT | 0x5F),              // スリープ
    (0x65, KBDEXT | 0xAA),              // ブラウザーの検索
    (0x66, KBDEXT | 0xAB),              // ブラウザーのお気に入り
    (0x67, KBDEXT | 0xA8),              // ブラウザーの更新
    (0x68, KBDEXT | 0xA9),              // ブラウザーの中止
    (0x69, KBDEXT | 0xA7),              // ブラウザーの進む
    (0x6A, KBDEXT | 0xA6),              // ブラウザーの戻る
    (0x6B, KBDEXT | 0xB6),              // アプリケーション 1 の起動
    (0x6C, KBDEXT | 0xB4),              // メールの起動
    (0x6D, KBDEXT | 0xB5),              // メディアの選択
    (0xF1, KBDSPECIAL | KBDEXT | 0x1A), // IME オフ（VK_IME_OFF）
    (0xF2, KBDSPECIAL | KBDEXT | 0x16), // IME オン（VK_IME_ON）
];

/// `E1` 付きのスキャンコード → VK。
pub const E1_SCAN_TO_VK: &[(u8, u16)] = &[(0x1D, 0x13)]; // Pause

/// Shift・Ctrl・Alt・かなの修飾キー（`aVkToBits`）。本ソフトの仮想修飾キーは生成時に足す。
pub const KBDSHIFT: u8 = 0x01;
pub const KBDCTRL: u8 = 0x02;
pub const KBDALT: u8 = 0x04;
pub const KBDKANA: u8 = 0x08;
pub const STANDARD_MODIFIERS: &[(u8, u8)] = &[
    (0x10, KBDSHIFT), // VK_SHIFT
    (0x11, KBDCTRL),  // VK_CONTROL
    (0x12, KBDALT),   // VK_MENU
    (0x15, KBDKANA),  // VK_KANA
];

/// 文字を出さない。
pub const NONE: u16 = 0xF000;

/// 文字キー以外のキーの文字。列は [修飾なし, Shift, かな, かな + Shift, Ctrl, かな + Ctrl]。
pub const CONTROL_ROWS: &[(u8, [u16; 6])] = &[
    (0x08, [0x08, 0x08, 0x08, 0x08, 0x7F, 0x7F]), // Backspace（Ctrl で DEL）
    (0x03, [0x03, 0x03, 0x03, 0x03, 0x03, 0x03]), // Cancel（Ctrl + Break）
    (0x1B, [0x1B, 0x1B, 0x1B, 0x1B, 0x1B, 0x1B]), // Esc
    (0x0D, [0x0D, 0x0D, 0x0D, 0x0D, 0x0A, 0x0A]), // Enter（Ctrl で LF）
    (0x20, [0x20, 0x20, 0x20, 0x20, 0x20, 0x20]), // Space
];

/// 修飾なし・Shift・かなで同じ文字を出すキー。列は [修飾なし, Shift, かな, かな + Shift]。
pub const PLAIN_ROWS: &[(u8, [u16; 4])] = &[
    (0x09, [0x09, 0x09, 0x09, 0x09]), // Tab
    (0x6B, [0x2B, 0x2B, 0x2B, 0x2B]), // テンキーの +
    (0x6E, [0x2E, 0x2E, 0x2E, 0x2E]), // テンキーの .
    (0x6F, [0x2F, 0x2F, 0x2F, 0x2F]), // テンキーの /
    (0x6A, [0x2A, 0x2A, 0x2A, 0x2A]), // テンキーの *
    (0x6D, [0x2D, 0x2D, 0x2D, 0x2D]), // テンキーの -
    (0xDF, [NONE, NONE, NONE, NONE]), // VK_OEM_8（何も出さない）
];

/// テンキーの数字（Num Lock のときの VK_NUMPAD0〜9）。列は [修飾なし, Shift, かな, かな + Shift]。
/// この表は `aVkToWcharTable` の最後に置く（kbd.h の約束）。
pub const NUMPAD_ROWS: &[(u8, [u16; 4])] = &[
    (0x60, [0x30, NONE, 0x30, NONE]),
    (0x61, [0x31, NONE, 0x31, NONE]),
    (0x62, [0x32, NONE, 0x32, NONE]),
    (0x63, [0x33, NONE, 0x33, NONE]),
    (0x64, [0x34, NONE, 0x34, NONE]),
    (0x65, [0x35, NONE, 0x35, NONE]),
    (0x66, [0x36, NONE, 0x36, NONE]),
    (0x67, [0x37, NONE, 0x37, NONE]),
    (0x68, [0x38, NONE, 0x38, NONE]),
    (0x69, [0x39, NONE, 0x39, NONE]),
];

/// 文字キーの Ctrl の列（制御文字）。VK → [Ctrl, かな + Ctrl, Shift + Ctrl, かな + Shift + Ctrl]。
/// ここにない文字キーは、Ctrl の列で何も出さない。
pub const CHAR_KEY_CTRL: &[(u8, [u16; 4])] = &[
    (0xDB, [0x1B, 0x1B, NONE, NONE]), // [ → ESC
    (0xDC, [0x1C, 0x1C, NONE, NONE]), // ¥ → FS
    (0xE2, [0x1C, 0x1C, NONE, NONE]), // ろ → FS
    (0xDD, [0x1D, 0x1D, NONE, NONE]), // ] → GS
    (0x32, [NONE, NONE, 0x00, 0x00]), // Shift + Ctrl + 2 → NUL
    (0x36, [NONE, NONE, 0x1E, 0x1E]), // Shift + Ctrl + 6 → RS
    (0xBD, [NONE, NONE, 0x1F, 0x1F]), // Shift + Ctrl + - → US
];

/// キーの名前（`E0` なし）。
pub const KEY_NAMES: &[(u8, &str)] = &[
    (0x01, "Esc"),
    (0x0E, "Backspace"),
    (0x0F, "Tab"),
    (0x1C, "Enter"),
    (0x1D, "Ctrl"),
    (0x29, "半角/全角"),
    (0x2A, "Shift"),
    (0x36, "Right Shift"),
    (0x37, "Num *"),
    (0x38, "Alt"),
    (0x39, "Space"),
    (0x3A, "Caps Lock"),
    (0x3B, "F1"),
    (0x3C, "F2"),
    (0x3D, "F3"),
    (0x3E, "F4"),
    (0x3F, "F5"),
    (0x40, "F6"),
    (0x41, "F7"),
    (0x42, "F8"),
    (0x43, "F9"),
    (0x44, "F10"),
    (0x45, "Pause"),
    (0x46, "Scroll Lock"),
    (0x47, "Num 7"),
    (0x48, "Num 8"),
    (0x49, "Num 9"),
    (0x4A, "Num -"),
    (0x4B, "Num 4"),
    (0x4C, "Num 5"),
    (0x4D, "Num 6"),
    (0x4E, "Num +"),
    (0x4F, "Num 1"),
    (0x50, "Num 2"),
    (0x51, "Num 3"),
    (0x52, "Num 0"),
    (0x53, "Num Del"),
    (0x54, "Sys Req"),
    (0x57, "F11"),
    (0x58, "F12"),
    (0x70, "ひらがな"),
    (0x79, "変換"),
    (0x7B, "無変換"),
    (0x7C, "F13"),
    (0xF1, "ImeOff"),
    (0xF2, "ImeOn"),
];

/// キーの名前（`E0` 付き）。
pub const KEY_NAMES_EXT: &[(u8, &str)] = &[
    (0x1C, "Num Enter"),
    (0x1D, "Right Control"),
    (0x35, "Num /"),
    (0x37, "Prnt Scrn"),
    (0x38, "Right Alt"),
    (0x45, "Num Lock"),
    (0x46, "Break"),
    (0x47, "Home"),
    (0x48, "Up"),
    (0x49, "Page Up"),
    (0x4B, "Left"),
    (0x4D, "Right"),
    (0x4F, "End"),
    (0x50, "Down"),
    (0x51, "Page Down"),
    (0x52, "Insert"),
    (0x53, "Delete"),
    (0x5B, "Left Windows"),
    (0x5C, "Right Windows"),
    (0x5D, "Application"),
];

/// NLS の処理の番号（kbd.h の `KBDNLS_*`）。
pub const KBDNLS_NULL: u8 = 0;
pub const KBDNLS_NOEVENT: u8 = 1;
pub const KBDNLS_SEND_BASE_VK: u8 = 2;
pub const KBDNLS_SEND_PARAM_VK: u8 = 3;
pub const KBDNLS_ALPHANUM: u8 = 5;
pub const KBDNLS_HIRAGANA: u8 = 6;
pub const KBDNLS_KATAKANA: u8 = 7;
pub const KBDNLS_SBCSDBCS: u8 = 8;
pub const KBDNLS_ROMAN: u8 = 9;
pub const KBDNLS_CODEINPUT: u8 = 10;
/// `NLSFEProcType`
pub const KBDNLS_TYPE_NORMAL: u8 = 1;
pub const KBDNLS_TYPE_TOGGLE: u8 = 2;
/// `NLSFEProcCurrent`
pub const KBDNLS_INDEX_NORMAL: u8 = 1;

/// 日本語用のキーの動作（`aVkToF`）の 1 件。`proc`・`proc_alt` は (処理の番号, 引数) の 8 個で、
/// 添字は「なし、Shift、Ctrl、Shift + Ctrl、Alt、Shift + Alt、Ctrl + Alt、Shift + Ctrl + Alt」の順。
#[derive(Clone, Copy, Debug)]
pub struct VkFunction {
    pub vk: u8,
    pub proc_type: u8,
    pub proc_current: u8,
    /// トグルのとき、どの修飾の組で別の表（`proc_alt`）に切り替えるか（ビット）
    pub proc_switch: u8,
    pub proc: [(u8, u32); 8],
    pub proc_alt: [(u8, u32); 8],
}

const N: (u8, u32) = (KBDNLS_NOEVENT, 0);
const Z: (u8, u32) = (KBDNLS_NULL, 0);

pub const VK_FUNCTIONS: &[VkFunction] = &[
    // 英数（VK_DBE_ALPHANUMERIC）: 押すと英数。Shift で CapsLock（VK_CAPITAL）。Alt との組で漢字コードの入力
    VkFunction {
        vk: 0xF0,
        proc_type: KBDNLS_TYPE_TOGGLE,
        proc_current: KBDNLS_INDEX_NORMAL,
        proc_switch: 0x02,
        proc: [
            (KBDNLS_ALPHANUM, 0),
            (KBDNLS_SEND_PARAM_VK, 0x14),
            (KBDNLS_ALPHANUM, 0),
            (KBDNLS_ALPHANUM, 0),
            (KBDNLS_ALPHANUM, 0),
            (KBDNLS_ALPHANUM, 0),
            (KBDNLS_CODEINPUT, 0),
            (KBDNLS_CODEINPUT, 0),
        ],
        proc_alt: [
            (KBDNLS_SEND_PARAM_VK, 0x14),
            (KBDNLS_SEND_PARAM_VK, 0x14),
            N,
            N,
            N,
            N,
            N,
            N,
        ],
    },
    // ひらがな（VK_DBE_HIRAGANA）: 押すとひらがな。Shift でカタカナ。Ctrl + Shift で VK_KANA。Alt との組でローマ字入力の切替
    VkFunction {
        vk: 0xF2,
        proc_type: KBDNLS_TYPE_TOGGLE,
        proc_current: KBDNLS_INDEX_NORMAL,
        proc_switch: 0x08,
        proc: [
            (KBDNLS_HIRAGANA, 0),
            (KBDNLS_KATAKANA, 0),
            (KBDNLS_HIRAGANA, 0),
            (KBDNLS_SEND_PARAM_VK, 0x15),
            (KBDNLS_ROMAN, 0),
            (KBDNLS_ROMAN, 0),
            (KBDNLS_ROMAN, 0),
            N,
        ],
        proc_alt: [
            (KBDNLS_SEND_PARAM_VK, 0x15),
            (KBDNLS_SEND_PARAM_VK, 0x15),
            (KBDNLS_SEND_PARAM_VK, 0x15),
            (KBDNLS_SEND_PARAM_VK, 0x15),
            N,
            N,
            N,
            N,
        ],
    },
    // 半角/全角（VK_DBE_SBCSCHAR）: 半角と全角の切替。Alt で漢字（VK_KANJI）。Ctrl + Alt で VK_DBE_ENTERDLGCONVERSIONMODE
    VkFunction {
        vk: 0xF3,
        proc_type: KBDNLS_TYPE_NORMAL,
        proc_current: KBDNLS_INDEX_NORMAL,
        proc_switch: 0x00,
        proc: [
            (KBDNLS_SBCSDBCS, 0),
            (KBDNLS_SBCSDBCS, 0),
            (KBDNLS_SBCSDBCS, 0),
            (KBDNLS_SBCSDBCS, 0),
            (KBDNLS_SEND_PARAM_VK, 0x19),
            (KBDNLS_SBCSDBCS, 0),
            (KBDNLS_SEND_PARAM_VK, 0xF8),
            (KBDNLS_SEND_PARAM_VK, 0xF8),
        ],
        proc_alt: [Z, Z, Z, Z, Z, Z, Z, Z],
    },
    // 無変換（VK_NONCONVERT）: そのまま。Ctrl + Alt で VK_DBE_ENTERIMECONFIGMODE
    VkFunction {
        vk: 0x1D,
        proc_type: KBDNLS_TYPE_NORMAL,
        proc_current: KBDNLS_INDEX_NORMAL,
        proc_switch: 0x00,
        proc: [
            (KBDNLS_SEND_BASE_VK, 0),
            (KBDNLS_SEND_BASE_VK, 0),
            (KBDNLS_SEND_BASE_VK, 0),
            (KBDNLS_SEND_BASE_VK, 0),
            (KBDNLS_SEND_BASE_VK, 0),
            (KBDNLS_SEND_BASE_VK, 0),
            (KBDNLS_SEND_PARAM_VK, 0xF7),
            (KBDNLS_SEND_PARAM_VK, 0xF7),
        ],
        proc_alt: [Z, Z, Z, Z, Z, Z, Z, Z],
    },
];
