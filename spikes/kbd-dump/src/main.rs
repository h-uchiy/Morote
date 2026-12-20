//! 実機検証（spike）: キーボードレイアウト DLL の表を書き出す。
//!
//! `KbdLayerDescriptor` と `KbdNlsLayerDescriptor` が返す表（kbd.h の `KBDTABLES` と `KBDNLSTABLES`）を、
//! 読み取りだけで書き出す。レイアウト DLL を OS に導入しないので、キーボードの設定は変わらない。
//!
//! 使い方: `cargo run -- [DLL のパス]`（既定は C:\Windows\System32\kbd106.dll）。x64 でのみ動く。

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

// kbd.h の構造体（x64 では KBD_LONG_POINTER は通常のポインタ）。

#[repr(C)]
struct VkToBit {
    vk: u8,
    mod_bits: u8,
}

#[repr(C)]
struct Modifiers {
    vk_to_bit: *const VkToBit,
    max_mod_bits: u16,
    mod_number: [u8; 0], // 可変長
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
#[derive(Clone, Copy)]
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

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// UTF-16 の NUL 終端文字列を読む。
///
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

/// 文字を表示用にする（WCH_NONE などの特別な値は名前で）。
fn show_wch(w: u16) -> String {
    match w {
        0xF000 => "NONE".into(),
        0xF001 => "DEAD".into(),
        0xF002 => "LGTR".into(),
        0x0000..=0x001F => format!("{w:#06x}"),
        _ => match char::from_u32(u32::from(w)) {
            Some(c) => format!("{w:#06x}'{c}'"),
            None => format!("{w:#06x}"),
        },
    }
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| r"C:\Windows\System32\kbd106.dll".into());
    println!("# {path}");
    // SAFETY: 引数は NUL 終端の UTF-16。レイアウト DLL はデータだけを持ち、DllMain で何もしない。
    let module = unsafe { LoadLibraryW(wide(&path).as_ptr()) };
    assert!(!module.is_null(), "DLL を読み込めない: {path}");

    // SAFETY: 関数名は NUL 終端の ASCII。
    let layer = unsafe { GetProcAddress(module, c"KbdLayerDescriptor".as_ptr().cast()) }
        .expect("KbdLayerDescriptor がない");
    // SAFETY: kbd.h の宣言どおり、引数なしで PKBDTABLES を返す関数である。
    let layer: extern "system" fn() -> *const KbdTables = unsafe { std::mem::transmute(layer) };
    // SAFETY: 返された表は DLL の静的データで、DLL を解放しないかぎり有効。
    let t = unsafe { &*layer() };
    // SAFETY: 以下、kbd.h の構造に従って DLL の静的データを読むだけである。
    unsafe { dump_tables(t) };

    // SAFETY: 同上。
    if let Some(nls) = unsafe { GetProcAddress(module, c"KbdNlsLayerDescriptor".as_ptr().cast()) } {
        // SAFETY: kbd.h の宣言どおり、引数なしで PKBDNLSTABLES を返す関数である。
        let nls: extern "system" fn() -> *const KbdNlsTables = unsafe { std::mem::transmute(nls) };
        let n = nls();
        if n.is_null() {
            println!("\n## NLS: なし（NULL）");
        } else {
            // SAFETY: 同上。
            unsafe { dump_nls(&*n) };
        }
    } else {
        println!("\n## NLS: KbdNlsLayerDescriptor がない");
    }
}

/// # Safety
/// `t` はレイアウト DLL が返した有効な表であること。
unsafe fn dump_tables(t: &KbdTables) {
    println!(
        "\n## 全体\ntype = {}, subtype = {:#x}, locale_flags = {:#x}, max_vsc_to_vk = {:#x}, lg_max = {}, cb_lg_entry = {}",
        t.kbd_type, t.kbd_sub_type, t.locale_flags, t.max_vsc_to_vk, t.lg_max, t.cb_lg_entry
    );

    println!("\n## 修飾キー（aVkToBits）");
    // SAFETY: 呼び出し側の約束による。
    let m = unsafe { &*t.char_modifiers };
    let mut p = m.vk_to_bit;
    // SAFETY: VkToBit の列は vk = 0 で終わる。
    unsafe {
        while (*p).vk != 0 {
            println!("vk {:#04x} -> bits {:#04x}", (*p).vk, (*p).mod_bits);
            p = p.add(1);
        }
    }
    let mod_numbers: Vec<u8> = (0..=m.max_mod_bits as usize)
        // SAFETY: ModNumber は wMaxModBits + 1 個ある。
        .map(|i| unsafe { *m.mod_number.as_ptr().add(i) })
        .collect();
    println!("wMaxModBits = {}, ModNumber = {:?}（0x0F = SHFT_INVALID）", m.max_mod_bits, mod_numbers);

    println!("\n## スキャンコード → VK（ausVK。フラグ: 0x100 EXT, 0x200 MULTIVK, 0x400 SPECIAL, 0x800 NUMPAD）");
    for vsc in 0..t.max_vsc_to_vk as usize {
        // SAFETY: ausVK は bMaxVSCtoVK 個ある。
        let vk = unsafe { *t.vsc_to_vk.add(vsc) };
        if vk & 0xFF != 0xFF {
            println!("{vsc:#04x} -> {vk:#06x}");
        }
    }
    for (name, mut q) in [("E0", t.vsc_to_vk_e0), ("E1", t.vsc_to_vk_e1)] {
        println!("\n## {name} 付きのスキャンコード → VK");
        // SAFETY: VSC_VK の列は vsc = 0 で終わる。
        unsafe {
            while !q.is_null() && (*q).vsc != 0 {
                println!("{name} {:#04x} -> {:#06x}", (*q).vsc, (*q).vk);
                q = q.add(1);
            }
        }
    }

    println!("\n## VK → 文字（aVkToWcharTable。Attributes: 0x01 CAPLOK, 0x08 KANALOK）");
    let mut table = t.vk_to_wchar_table;
    // SAFETY: 表の列は pVkToWchars = NULL で終わる。各表の行は cbSize バイトで、VirtualKey = 0 で終わる。
    unsafe {
        while !(*table).vk_to_wchars.is_null() {
            let n = (*table).n_modifications as usize;
            let size = (*table).cb_size as usize;
            println!("### {n} 列（1 行 {size} バイト）");
            let mut row = (*table).vk_to_wchars;
            while *row != 0 {
                let vk = *row;
                let attr = *row.add(1);
                let wch: Vec<String> = (0..n)
                    .map(|i| show_wch(row.add(2 + i * 2).cast::<u16>().read_unaligned()))
                    .collect();
                println!("vk {vk:#04x} attr {attr:#04x}: {}", wch.join(" | "));
                row = row.add(size);
            }
            table = table.add(1);
        }
    }

    for (name, mut q) in [("キー名", t.key_names), ("キー名（E0）", t.key_names_ext)] {
        println!("\n## {name}");
        // SAFETY: VSC_LPWSTR の列は vsc = 0 で終わる。
        unsafe {
            while !q.is_null() && (*q).vsc != 0 {
                println!("{:#04x} {}", (*q).vsc, read_wstr((*q).name));
                q = q.add(1);
            }
        }
    }
}

/// # Safety
/// `n` はレイアウト DLL が返した有効な表であること。
unsafe fn dump_nls(n: &KbdNlsTables) {
    println!(
        "\n## NLS（KbdNlsLayerDescriptor）\nOEMIdentifier = {:#x}, LayoutInformation = {:#x}, NumOfVkToF = {}, NumOfMouseVKey = {}",
        n.oem_identifier, n.layout_information, n.num_of_vk_to_f, n.num_of_mouse_vkey
    );
    println!("（ProcType: 1 NORMAL, 2 TOGGLE。Proc の番号: 1 NOEVENT, 2 SEND_BASE_VK, 3 SEND_PARAM_VK, 4 KANALOCK, 5 ALPHANUM, 6 HIRAGANA, 7 KATAKANA, 8 SBCSDBCS, 9 ROMAN, 10 CODEINPUT）");
    for i in 0..n.num_of_vk_to_f as usize {
        // SAFETY: VK_F は NumOfVkToF 個ある。
        let f = unsafe { &*n.vk_to_f.add(i) };
        let fmt = |ps: &[VkFParam; 8]| {
            ps.iter()
                .map(|p| format!("{}:{:#x}", p.index, p.param))
                .collect::<Vec<_>>()
                .join(" ")
        };
        println!(
            "vk {:#04x} type {} current {} switch {:#04x}\n  normal [{}]\n  alt    [{}]",
            f.vk,
            f.proc_type,
            f.proc_current,
            f.proc_switch,
            fmt(&f.proc),
            fmt(&f.proc_alt)
        );
    }
}
