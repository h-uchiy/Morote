//! レイアウト DLL の結合テスト（tasks.md T026。Windows のみ）。
//!
//! `cargo xtask build-kbd` でビルドした target/kbd/kbdmorote.dll の表を読み、次を確かめる。
//! - 文字キーの文字が、配列表（`char_of`）と JIS 配列の英数（`jis`）のとおりである（FR-008、FR-012、FR-013）。
//! - 文字キー以外のキーと Ctrl の列が、その PC の kbd106.dll と同じである（SC-009）。
//! - 仮想修飾キー・濁点キーが、`encoding` の値のとおりに割り当てられている（contracts/kbd-encoding.md）。
//!
//! DLL を読み込むだけで、OS に導入しないので、キーボードの設定は変わらない。
#![cfg(all(windows, target_arch = "x86_64"))]

use std::ffi::c_void;
use std::path::PathBuf;

use morote_core::encoding::{
    DAKUTEN_KEY, HANDAKUTEN_KEY, LEFT_FACE_BIT, LEFT_FACE_MODIFIER, MARK_BIT, MARK_MODIFIER,
    RIGHT_FACE_BIT, RIGHT_FACE_MODIFIER, VIRTUAL_KEYS,
};
use morote_core::jis::JIS_KEYS;
use morote_core::key::CHAR_KEYS;
use morote_core::layout::{InputMode, Role, char_of, kana_shift_is_jis, nicola};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

const SHIFT: u8 = 0x01;
const CTRL: u8 = 0x02;
const KANA: u8 = 0x08;
const WCH_NONE: u16 = 0xF000;

// kbd.h の構造体（x64）。

#[repr(C)]
struct VkToBit {
    vk: u8,
    mod_bits: u8,
}

#[repr(C)]
struct Modifiers {
    vk_to_bit: *const VkToBit,
    max_mod_bits: u16,
    mod_number: [u8; 0],
}

#[repr(C)]
struct VkToWcharTable {
    vk_to_wchars: *const u8,
    n_modifications: u8,
    cb_size: u8,
}

#[repr(C)]
struct VscVk {
    vsc: u8,
    vk: u16,
}

#[repr(C)]
struct VscLpwstr {
    vsc: u8,
    name: *const u16,
}

#[repr(C)]
struct KbdTables {
    char_modifiers: *const Modifiers,
    vk_to_wchar_table: *const VkToWcharTable,
    dead_key: *const c_void,
    key_names: *const VscLpwstr,
    key_names_ext: *const VscLpwstr,
    key_names_dead: *const c_void,
    vsc_to_vk: *const u16,
    max_vsc_to_vk: u8,
    vsc_to_vk_e0: *const VscVk,
    vsc_to_vk_e1: *const VscVk,
    locale_flags: u32,
    lg_max: u8,
    cb_lg_entry: u8,
    ligature: *const u8,
    kbd_type: u32,
    kbd_sub_type: u32,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct VkFParam {
    index: u8,
    param: u32,
}

#[repr(C)]
struct VkF {
    vk: u8,
    proc_type: u8,
    proc_current: u8,
    proc_switch: u8,
    proc: [VkFParam; 8],
    proc_alt: [VkFParam; 8],
}

#[repr(C)]
struct KbdNlsTables {
    oem_identifier: u16,
    layout_information: u16,
    num_of_vk_to_f: u32,
    vk_to_f: *const VkF,
    num_of_mouse_vkey: i32,
    mouse_vkey: *const u16,
}

/// 日本語用のキーの動作 1 件: (VK, 種類, 現在, 切替, 表, 別の表)
type NlsEntry = (u8, u8, u8, u8, [VkFParam; 8], [VkFParam; 8]);

/// DLL から読んだ表。比べやすい形に写しておく。
#[derive(Debug)]
struct Tables {
    kbd_type: (u32, u32),
    vk_to_bits: Vec<(u8, u8)>,
    mod_number: Vec<u8>,
    scan_to_vk: Vec<u16>,
    e0: Vec<(u8, u16)>,
    e1: Vec<(u8, u16)>,
    /// (VK, 属性, 文字の列)
    rows: Vec<(u8, u8, Vec<u16>)>,
    names: Vec<(u8, String)>,
    names_ext: Vec<(u8, String)>,
    nls: Vec<NlsEntry>,
}

impl Tables {
    /// 修飾ビットの組での、VK の文字。何も出さなければ `None`。
    fn char(&self, vk: u8, bits: u8) -> Option<u16> {
        let col = *self.mod_number.get(usize::from(bits))?;
        if col == 0x0F {
            return None;
        }
        let (_, _, cells) = self.rows.iter().find(|(v, _, _)| *v == vk)?;
        let w = *cells.get(usize::from(col))?;
        (w != WCH_NONE).then_some(w)
    }

    fn vk_of(&self, scan: u16) -> u16 {
        self.scan_to_vk[usize::from(scan)]
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// # Safety
/// `p` は NULL か、NUL で終わる UTF-16 の文字列を指すこと。
unsafe fn read_wstr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0;
    // SAFETY: 呼び出し側の約束により、NUL までは読める。
    while unsafe { *p.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: 直前で長さを数えた範囲を読む。
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, len) })
}

/// # Safety
/// `p` は、`vsc` = 0 の要素で終わる列を指すこと。
unsafe fn read_vsc_vk(mut p: *const VscVk) -> Vec<(u8, u16)> {
    let mut out = Vec::new();
    // SAFETY: 呼び出し側の約束による。
    unsafe {
        while !p.is_null() && (*p).vsc != 0 {
            out.push(((*p).vsc, (*p).vk));
            p = p.add(1);
        }
    }
    out
}

/// # Safety
/// `p` は、`vsc` = 0 の要素で終わる列を指すこと。
unsafe fn read_names(mut p: *const VscLpwstr) -> Vec<(u8, String)> {
    let mut out = Vec::new();
    // SAFETY: 呼び出し側の約束による。
    unsafe {
        while !p.is_null() && (*p).vsc != 0 {
            out.push(((*p).vsc, read_wstr((*p).name)));
            p = p.add(1);
        }
    }
    out
}

/// レイアウト DLL を読み込み、表を写す。DLL は解放しない（テストの間だけなので）。
fn load(path: &str) -> Tables {
    // SAFETY: 引数は NUL 終端の UTF-16。レイアウト DLL はデータだけを持ち、DllMain で何もしない。
    let module = unsafe { LoadLibraryW(wide(path).as_ptr()) };
    assert!(!module.is_null(), "DLL を読み込めません: {path}");
    // SAFETY: 関数名は NUL 終端の ASCII。
    let layer = unsafe { GetProcAddress(module, c"KbdLayerDescriptor".as_ptr().cast()) }
        .expect("KbdLayerDescriptor がない");
    // SAFETY: kbd.h の宣言どおり、引数なしで PKBDTABLES を返す関数である。
    let layer: extern "system" fn() -> *const KbdTables = unsafe { std::mem::transmute(layer) };
    // SAFETY: 返された表は DLL の静的データで、DLL を解放しないかぎり有効。以下、kbd.h の構造に従って読むだけである。
    let t = unsafe { &*layer() };
    // SAFETY: 同上。
    let m = unsafe { &*t.char_modifiers };
    let mut vk_to_bits = Vec::new();
    let mut p = m.vk_to_bit;
    // SAFETY: VkToBit の列は vk = 0 で終わる。
    unsafe {
        while (*p).vk != 0 {
            vk_to_bits.push(((*p).vk, (*p).mod_bits));
            p = p.add(1);
        }
    }
    let mod_number = (0..=usize::from(m.max_mod_bits))
        // SAFETY: ModNumber は wMaxModBits + 1 個ある。
        .map(|i| unsafe { *m.mod_number.as_ptr().add(i) })
        .collect();
    let scan_to_vk = (0..usize::from(t.max_vsc_to_vk))
        // SAFETY: ausVK は bMaxVSCtoVK 個ある。
        .map(|i| unsafe { *t.vsc_to_vk.add(i) })
        .collect();
    let mut rows = Vec::new();
    let mut table = t.vk_to_wchar_table;
    // SAFETY: VK_TO_WCHAR_TABLE の列は pVkToWchars = NULL で終わり、各表は VirtualKey = 0 の行で終わる。
    // 各行は VK（1 バイト）、属性（1 バイト）、文字（2 バイト × nModifications）で、大きさは cbSize。
    unsafe {
        while !(*table).vk_to_wchars.is_null() {
            let n = usize::from((*table).n_modifications);
            let size = usize::from((*table).cb_size);
            let mut row = (*table).vk_to_wchars;
            while *row != 0 {
                let cells = (0..n)
                    .map(|i| row.add(2 + 2 * i).cast::<u16>().read_unaligned())
                    .collect();
                rows.push((*row, *row.add(1), cells));
                row = row.add(size);
            }
            table = table.add(1);
        }
    }
    // SAFETY: 同上（各列は vsc = 0 で終わる）。
    let (e0, e1, names, names_ext) = unsafe {
        (
            read_vsc_vk(t.vsc_to_vk_e0),
            read_vsc_vk(t.vsc_to_vk_e1),
            read_names(t.key_names),
            read_names(t.key_names_ext),
        )
    };
    let mut nls = Vec::new();
    // SAFETY: 関数名は NUL 終端の ASCII。
    if let Some(f) = unsafe { GetProcAddress(module, c"KbdNlsLayerDescriptor".as_ptr().cast()) } {
        // SAFETY: kbd.h の宣言どおり、引数なしで PKBDNLSTABLES を返す関数である。
        let f: extern "system" fn() -> *const KbdNlsTables = unsafe { std::mem::transmute(f) };
        let n = f();
        if !n.is_null() {
            // SAFETY: NumOfVkToF 個の VK_F がある。
            unsafe {
                for i in 0..(*n).num_of_vk_to_f as usize {
                    let e = &*(*n).vk_to_f.add(i);
                    nls.push((
                        e.vk,
                        e.proc_type,
                        e.proc_current,
                        e.proc_switch,
                        e.proc,
                        e.proc_alt,
                    ));
                }
            }
        }
    }
    Tables {
        kbd_type: (t.kbd_type, t.kbd_sub_type),
        vk_to_bits,
        mod_number,
        scan_to_vk,
        e0,
        e1,
        rows,
        names,
        names_ext,
        nls,
    }
}

fn morote() -> Tables {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(r"..\..\target\kbd\kbdmorote.dll");
    assert!(
        path.exists(),
        "{} がありません。先に cargo xtask build-kbd を実行してください",
        path.display()
    );
    load(path.to_str().unwrap())
}

fn kbd106() -> Tables {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    load(&format!(r"{root}\System32\kbd106.dll"))
}

fn ch(s: &str) -> u16 {
    let mut it = s.encode_utf16();
    let c = it.next().unwrap();
    assert!(it.next().is_none());
    c
}

#[test]
/// 仮想修飾キー・濁点キーのスキャンコードは、encoding の VK に割り当てられ、修飾キーには修飾ビットがある。
fn virtual_keys_follow_encoding() {
    let t = morote();
    for key in VIRTUAL_KEYS {
        assert_eq!(t.vk_of(key.scan), u16::from(key.vk), "{:#04x}", key.scan);
    }
    for (key, bit) in [
        (LEFT_FACE_MODIFIER, LEFT_FACE_BIT),
        (RIGHT_FACE_MODIFIER, RIGHT_FACE_BIT),
        (MARK_MODIFIER, MARK_BIT),
    ] {
        assert!(t.vk_to_bits.contains(&(key.vk, bit)), "{:#04x}", key.vk);
    }
}

#[test]
/// 文字キー以外の表（スキャンコード → VK、E0・E1、キーの名前、NLS、キーボードの種類）は kbd106.dll と同じ（SC-009）。
fn non_char_tables_match_kbd106() {
    let ours = morote();
    let base = kbd106();
    assert_eq!(ours.kbd_type, base.kbd_type);
    assert_eq!(ours.scan_to_vk.len(), base.scan_to_vk.len());
    for scan in 0..ours.scan_to_vk.len() as u16 {
        if VIRTUAL_KEYS.iter().any(|k| k.scan == scan) {
            assert_eq!(
                base.vk_of(scan) & 0xFF,
                0xFF,
                "kbd106 で {scan:#04x} が使われている"
            );
            continue;
        }
        assert_eq!(
            ours.vk_of(scan),
            base.vk_of(scan),
            "スキャンコード {scan:#04x}"
        );
    }
    assert_eq!(ours.e0, base.e0);
    assert_eq!(ours.e1, base.e1);
    assert_eq!(ours.names, base.names);
    assert_eq!(ours.names_ext, base.names_ext);
    assert_eq!(ours.nls, base.nls);
    for entry in &base.vk_to_bits {
        assert!(ours.vk_to_bits.contains(entry), "{entry:?}");
    }
}

#[test]
/// 文字キー以外のキーの文字は、修飾なし・Shift・Ctrl・かなのすべての組で kbd106.dll と同じ。
fn non_char_keys_produce_same_chars_as_kbd106() {
    let ours = morote();
    let base = kbd106();
    let char_vks: Vec<u8> = CHAR_KEYS
        .iter()
        .map(|(_, k)| ours.vk_of(k.code) as u8)
        .collect();
    for (vk, _, _) in &base.rows {
        if char_vks.contains(vk) {
            continue;
        }
        for bits in 0..=(SHIFT | CTRL | KANA) {
            if bits & 0x04 != 0 {
                continue;
            }
            assert_eq!(
                ours.char(*vk, bits),
                base.char(*vk, bits),
                "VK {vk:#04x} 修飾 {bits:#04x}"
            );
        }
    }
}

#[test]
/// 文字キーの VK と、英数（修飾なし・Shift）と Ctrl の列は kbd106.dll と同じ（SC-009）。
fn char_keys_match_kbd106_in_alnum_and_ctrl() {
    let ours = morote();
    let base = kbd106();
    for (position, key) in CHAR_KEYS {
        let vk = ours.vk_of(key.code);
        assert_eq!(vk, base.vk_of(key.code), "{position}");
        let vk = vk as u8;
        for bits in [
            0,
            SHIFT,
            CTRL,
            SHIFT | CTRL,
            KANA | CTRL,
            KANA | SHIFT | CTRL,
        ] {
            assert_eq!(
                ours.char(vk, bits),
                base.char(vk, bits),
                "{position} 修飾 {bits:#04x}"
            );
        }
    }
}

#[test]
/// 文字キーの文字は、配列表と JIS 配列のとおり（FR-008、FR-012、FR-013、contracts/kbd-encoding.md の「レイアウト DLL の列」）。
fn char_keys_follow_layout() {
    let t = morote();
    let layout = nicola();
    let kana = |key, face| char_of(layout, key, face, InputMode::Kana).map(|o| o.base as u16);
    let left = layout.face_for(Role::LeftThumb).unwrap();
    let right = layout.face_for(Role::RightThumb).unwrap();
    for (index, (position, key)) in CHAR_KEYS.iter().enumerate() {
        let vk = t.vk_of(key.code) as u8;
        let jis = &JIS_KEYS[index];
        let alnum = Some(ch(jis.alnum));
        let alnum_shift = jis.alnum_shift.map(ch);
        // 英数: 面によらず JIS 配列の英字・記号。濁点を送るときの Shift + M では何も出さない（FR-012）。
        // M だけは JIS の文字（Google 日本語入力が Shift を外して数え直すため。contracts/kbd-encoding.md）
        assert_eq!(t.char(vk, 0), alnum, "{position}");
        assert_eq!(t.char(vk, SHIFT), alnum_shift, "{position}");
        assert_eq!(t.char(vk, LEFT_FACE_BIT), alnum, "{position} L");
        assert_eq!(t.char(vk, RIGHT_FACE_BIT), alnum, "{position} R");
        assert_eq!(t.char(vk, MARK_BIT), alnum, "{position} M");
        assert_eq!(t.char(vk, SHIFT | MARK_BIT), None, "{position} Shift M");
        // 英数で Shift があれば、L・R によらず Shift 側（FR-008、FR-012。T049）
        assert_eq!(
            t.char(vk, SHIFT | LEFT_FACE_BIT),
            alnum_shift,
            "{position} Shift L"
        );
        assert_eq!(
            t.char(vk, SHIFT | RIGHT_FACE_BIT),
            alnum_shift,
            "{position} Shift R"
        );
        // 英数で L・R・M を重ねても文字にならない、または英字のまま（余分な文字を出さない）
        assert_eq!(t.char(vk, MARK_BIT | LEFT_FACE_BIT), None, "{position} M L");
        // かな: 修飾なしと Shift は通常面（配列表にない位置と、通常面が JIS と同じ位置の Shift は JIS の Shift 側）、
        // L・R はシフト面
        let normal = kana(*key, layout.normal_face());
        assert_eq!(t.char(vk, KANA), normal, "{position} かな");
        let shifted = if kana_shift_is_jis(layout, *key) {
            alnum_shift
        } else {
            normal
        };
        assert_eq!(t.char(vk, KANA | SHIFT), shifted, "{position} かな Shift");
        assert_eq!(
            t.char(vk, KANA | LEFT_FACE_BIT),
            kana(*key, left),
            "{position} かな L"
        );
        assert_eq!(
            t.char(vk, KANA | RIGHT_FACE_BIT),
            kana(*key, right),
            "{position} かな R"
        );
        // 濁点キー（JIS の濁点キーと同じ VK）だけが、かな + M で濁点・半濁点を出す
        let mark = if vk == DAKUTEN_KEY.vk {
            Some(0xFF9E)
        } else if vk == HANDAKUTEN_KEY.vk {
            Some(0xFF9F)
        } else {
            None
        };
        assert_eq!(t.char(vk, KANA | MARK_BIT), mark, "{position} かな M");
        assert_eq!(
            t.char(vk, KANA | SHIFT | MARK_BIT),
            mark,
            "{position} かな Shift M"
        );
        // 仮想修飾キーを 2 つ重ねた組は何も出さない
        assert_eq!(
            t.char(vk, KANA | LEFT_FACE_BIT | RIGHT_FACE_BIT),
            None,
            "{position}"
        );
    }
}
