//! `cargo xtask gen-kbd`: レイアウト DLL のデータ表と、代替文字の一覧を生成する（tasks.md T031）。
//!
//! 列の作り方は contracts/kbd-encoding.md の「レイアウト DLL の列」のとおり。
//! - 文字キーの英数の列: `morote_core::jis`
//! - 文字キーのかなの列: 配列表（`morote_core::layout`）
//! - 仮想修飾キー・濁点キー: `morote_core::encoding`
//! - それ以外: `crate::jis106`（日本語 106/109 キーボードの、文字キー以外の表）

use std::fmt::Write as _;

use anyhow::{Result, bail, ensure};
use morote_core::encoding::{
    DAKUTEN_KEY, HANDAKUTEN_KEY, LEFT_FACE_BIT, LEFT_FACE_MODIFIER, MARK_BIT, MARK_MODIFIER,
    RIGHT_FACE_BIT, RIGHT_FACE_MODIFIER, VIRTUAL_KEYS,
};
use morote_core::jis::JIS_KEYS;
use morote_core::key::CHAR_KEYS;
use morote_core::layout::{InputMode, Layout, Role, char_of, kana_shift_is_jis};

use crate::jis106::{
    CHAR_KEY_CTRL, CONTROL_ROWS, E0_SCAN_TO_VK, E1_SCAN_TO_VK, KBDALT, KBDCTRL, KBDKANA, KBDSHIFT,
    KEY_NAMES, KEY_NAMES_EXT, NONE, NUMPAD_ROWS, PLAIN_ROWS, SCAN_TO_VK, STANDARD_MODIFIERS,
    VK_FUNCTIONS,
};

/// 文字キーの行の列（`CharModifiers.ModNumber` が指す列の番号）。
pub mod column {
    pub const BASE: u8 = 0;
    pub const SHIFT: u8 = 1;
    pub const KANA: u8 = 2;
    pub const KANA_SHIFT: u8 = 3;
    pub const CTRL: u8 = 4;
    pub const KANA_CTRL: u8 = 5;
    pub const SHIFT_CTRL: u8 = 6;
    pub const KANA_SHIFT_CTRL: u8 = 7;
    pub const KANA_LEFT: u8 = 8;
    pub const KANA_RIGHT: u8 = 9;
    pub const KANA_MARK: u8 = 10;
    /// 列の数
    pub const COUNT: usize = 11;
    /// 何も出さない（kbd.h の `SHFT_INVALID`）
    pub const INVALID: u8 = 0x0F;
}

/// 修飾ビットの最大値（`wMaxModBits`）。
pub const MAX_MOD_BITS: u8 = 0x7F;

/// `CAPLOK`・`KANALOK`（kbd.h）
const CAPLOK: u8 = 0x01;
const KANALOK: u8 = 0x08;

/// 修飾ビットの組 → 列（`ModNumber`）。
///
/// - Alt を含む組と、仮想修飾キーを 2 つ以上含む組は何も出さない。
/// - Shift か Ctrl を含むときは、仮想修飾キーを無視して kbd106.dll と同じ列にする
///   （判定は Shift などを押している間は変換しないので、通常は起きない）。
/// - かなロックなし（英数）: L・R・M は無視する（FR-012）。
/// - かなロック: L・R・M はそれぞれの面の列。
/// - Shift + M: かなロックなら濁点の列、英数なら何も出さない。常駐部は濁点キーを Shift + M で送るので、英数では濁点キーが何も出さない。
///   M だけの英数の列（JIS の文字）は、Google 日本語入力が Shift を外して数え直すときのためにある（contracts/kbd-encoding.md）。
pub fn mod_number(bits: u8) -> u8 {
    use column::*;
    let shift = bits & KBDSHIFT != 0;
    let ctrl = bits & KBDCTRL != 0;
    let kana = bits & KBDKANA != 0;
    let faces = [LEFT_FACE_BIT, RIGHT_FACE_BIT, MARK_BIT]
        .into_iter()
        .filter(|b| bits & b != 0)
        .collect::<Vec<_>>();
    if bits & KBDALT != 0 || faces.len() > 1 {
        return INVALID;
    }
    let mark = faces.first() == Some(&MARK_BIT);
    match (shift, ctrl, kana) {
        (false, false, false) => BASE,
        (false, false, true) => match faces.first() {
            None => KANA,
            Some(&b) if b == LEFT_FACE_BIT => KANA_LEFT,
            Some(&b) if b == RIGHT_FACE_BIT => KANA_RIGHT,
            Some(_) => KANA_MARK,
        },
        (true, false, false) if mark => INVALID,
        (true, false, true) if mark => KANA_MARK,
        (true, false, false) => SHIFT,
        (true, false, true) => KANA_SHIFT,
        (false, true, false) => CTRL,
        (false, true, true) => KANA_CTRL,
        (true, true, false) => SHIFT_CTRL,
        (true, true, true) => KANA_SHIFT_CTRL,
    }
}

/// スキャンコード（`E0` なし）→ VK の表（0x00〜0x7F）。割り当てなしは `0xFF`。
pub fn scan_to_vk() -> Result<[u16; 0x80]> {
    let mut table = [0x00FF_u16; 0x80];
    for &(scan, vk) in SCAN_TO_VK {
        table[usize::from(scan)] = vk;
    }
    for key in VIRTUAL_KEYS {
        let slot = &mut table[usize::from(key.scan)];
        ensure!(
            *slot == 0x00FF,
            "仮想修飾キーのスキャンコード {:#04x} は、すでに VK {:#06x} に割り当てられています",
            key.scan,
            *slot
        );
        *slot = u16::from(key.vk);
    }
    Ok(table)
}

/// 文字キーの VK（`CHAR_KEYS` の順）。
pub fn char_key_vks() -> Result<Vec<u8>> {
    let table = scan_to_vk()?;
    CHAR_KEYS
        .iter()
        .map(|(position, key)| {
            ensure!(!key.extended, "文字キー {position} が E0 付きです");
            let vk = table[usize::from(key.code)];
            ensure!(
                vk & 0xFF00 == 0 && vk != 0xFF,
                "文字キー {position} の VK がありません"
            );
            Ok(vk as u8)
        })
        .collect()
}

fn one_char(s: &str) -> Result<u16> {
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if (c as u32) <= 0xFFFF => Ok(c as u16),
        _ => bail!("1 文字ではありません: {s:?}"),
    }
}

/// 文字キー 1 つの行（列は `column` の順）。
pub fn char_key_row(layout: &Layout, index: usize, vk: u8) -> Result<[u16; column::COUNT]> {
    use column::*;
    let (_, key) = CHAR_KEYS[index];
    let jis = &JIS_KEYS[index];
    let mut row = [NONE; COUNT];
    row[usize::from(BASE)] = one_char(jis.alnum)?;
    row[usize::from(SHIFT)] = jis.alnum_shift.map(one_char).transpose()?.unwrap_or(NONE);
    let kana = |face| char_of(layout, key, face, InputMode::Kana).map_or(NONE, |o| o.base as u16);
    let normal = kana(layout.normal_face());
    row[usize::from(KANA)] = normal;
    // かな入力の Shift は通常面。ただし配列表にない位置と、最上段の数字のように通常面が JIS と同じ位置は、JIS の Shift 側
    row[usize::from(KANA_SHIFT)] = if kana_shift_is_jis(layout, key) {
        row[usize::from(SHIFT)]
    } else {
        normal
    };
    if let Some((_, ctrl)) = CHAR_KEY_CTRL.iter().find(|(v, _)| *v == vk) {
        row[usize::from(CTRL)] = ctrl[0];
        row[usize::from(KANA_CTRL)] = ctrl[1];
        row[usize::from(SHIFT_CTRL)] = ctrl[2];
        row[usize::from(KANA_SHIFT_CTRL)] = ctrl[3];
    }
    for (role, col) in [(Role::LeftThumb, KANA_LEFT), (Role::RightThumb, KANA_RIGHT)] {
        if let Some(face) = layout.face_for(role) {
            row[usize::from(col)] = kana(face);
        }
    }
    if vk == DAKUTEN_KEY.vk {
        row[usize::from(KANA_MARK)] = 0xFF9E; // ﾞ
    } else if vk == HANDAKUTEN_KEY.vk {
        row[usize::from(KANA_MARK)] = 0xFF9F; // ﾟ
    }
    Ok(row)
}

fn is_lower_letter(s: &str) -> bool {
    s.len() == 1 && s.as_bytes()[0].is_ascii_lowercase()
}

fn wch(v: u16) -> String {
    if v == NONE {
        "WCH_NONE".into()
    } else {
        format!("0x{v:04x}")
    }
}

fn wstr(s: &str) -> String {
    let mut out = String::from("L\"");
    for c in s.chars() {
        if c.is_ascii() && c != '"' && c != '\\' {
            out.push(c);
        } else {
            let _ = write!(out, "\\x{:04x}\" L\"", c as u32);
        }
    }
    out.push('"');
    out
}

/// レイアウト DLL のデータ表（kbd/generated/kbd_tables.h）。
pub fn kbd_tables(layout: &Layout) -> Result<String> {
    use column::COUNT;
    let vsc = scan_to_vk()?;
    let vks = char_key_vks()?;
    {
        let mut sorted = vks.clone();
        sorted.sort_unstable();
        sorted.dedup();
        ensure!(sorted.len() == vks.len(), "文字キーの VK が重なっています");
    }
    for vk in [DAKUTEN_KEY.vk, HANDAKUTEN_KEY.vk] {
        ensure!(
            vks.contains(&vk),
            "濁点キーの VK {vk:#04x} が文字キーの VK ではありません"
        );
    }

    let mut s = String::new();
    let w = &mut s;
    writeln!(w, "/* 生成物（cargo xtask gen-kbd）。手で編集しない。 */")?;
    writeln!(w, "/* 配列表: {} {} */\n", layout.name, layout.version)?;
    writeln!(w, "TYPEDEF_VK_TO_WCHARS({COUNT})\n")?;

    writeln!(w, "static ALLOC_SECTION_LDATA USHORT ausVK[] = {{")?;
    for chunk in vsc.chunks(8) {
        let cells: Vec<String> = chunk.iter().map(|v| format!("0x{v:04x}")).collect();
        writeln!(w, "    {},", cells.join(", "))?;
    }
    writeln!(w, "}};\n")?;

    for (name, items) in [("aE0VscToVk", E0_SCAN_TO_VK), ("aE1VscToVk", E1_SCAN_TO_VK)] {
        writeln!(w, "static ALLOC_SECTION_LDATA VSC_VK {name}[] = {{")?;
        for (scan, vk) in items {
            writeln!(w, "    {{ 0x{scan:02x}, 0x{vk:04x} }},")?;
        }
        writeln!(w, "    {{ 0, 0 }}\n}};\n")?;
    }

    writeln!(w, "static ALLOC_SECTION_LDATA VK_TO_BIT aVkToBits[] = {{")?;
    let ours = [
        (LEFT_FACE_MODIFIER.vk, LEFT_FACE_BIT),
        (RIGHT_FACE_MODIFIER.vk, RIGHT_FACE_BIT),
        (MARK_MODIFIER.vk, MARK_BIT),
    ];
    for (vk, bits) in STANDARD_MODIFIERS.iter().chain(ours.iter()) {
        writeln!(w, "    {{ 0x{vk:02x}, 0x{bits:02x} }},")?;
    }
    writeln!(w, "    {{ 0, 0 }}\n}};\n")?;

    writeln!(w, "static ALLOC_SECTION_LDATA MODIFIERS CharModifiers = {{")?;
    writeln!(w, "    &aVkToBits[0],\n    0x{MAX_MOD_BITS:02x},\n    {{")?;
    let numbers: Vec<String> = (0..=MAX_MOD_BITS)
        .map(|b| format!("0x{:02x}", mod_number(b)))
        .collect();
    for chunk in numbers.chunks(16) {
        writeln!(w, "        {},", chunk.join(", "))?;
    }
    writeln!(w, "    }}\n}};\n")?;

    // 文字キー（11 列）
    writeln!(
        w,
        "static ALLOC_SECTION_LDATA VK_TO_WCHARS{COUNT} aVkToWch{COUNT}[] = {{"
    )?;
    for (index, &vk) in vks.iter().enumerate() {
        let row = char_key_row(layout, index, vk)?;
        let mut attr = KANALOK;
        if is_lower_letter(JIS_KEYS[index].alnum) {
            attr |= CAPLOK;
        }
        let cells: Vec<String> = row.iter().map(|&c| wch(c)).collect();
        writeln!(
            w,
            "    {{ 0x{vk:02x}, 0x{attr:02x}, {{ {} }} }}, /* {} */",
            cells.join(", "),
            CHAR_KEYS[index].0
        )?;
    }
    writeln!(
        w,
        "    {{ 0, 0, {{ {} }} }}\n}};\n",
        ["0"; COUNT].join(", ")
    )?;

    // 文字キー以外: Ctrl の列がある 6 列の行と、4 列の行
    writeln!(
        w,
        "static ALLOC_SECTION_LDATA VK_TO_WCHARS6 aVkToWch6[] = {{"
    )?;
    for (vk, cells) in CONTROL_ROWS {
        let cells: Vec<String> = cells.iter().map(|&c| wch(c)).collect();
        writeln!(w, "    {{ 0x{vk:02x}, 0x00, {{ {} }} }},", cells.join(", "))?;
    }
    writeln!(w, "    {{ 0, 0, {{ 0, 0, 0, 0, 0, 0 }} }}\n}};\n")?;
    for (name, rows) in [("aVkToWch4", PLAIN_ROWS), ("aVkToWchNumpad", NUMPAD_ROWS)] {
        writeln!(w, "static ALLOC_SECTION_LDATA VK_TO_WCHARS4 {name}[] = {{")?;
        for (vk, cells) in rows {
            let cells: Vec<String> = cells.iter().map(|&c| wch(c)).collect();
            writeln!(w, "    {{ 0x{vk:02x}, 0x00, {{ {} }} }},", cells.join(", "))?;
        }
        writeln!(w, "    {{ 0, 0, {{ 0, 0, 0, 0 }} }}\n}};\n")?;
    }

    writeln!(
        w,
        "static ALLOC_SECTION_LDATA VK_TO_WCHAR_TABLE aVkToWcharTable[] = {{"
    )?;
    writeln!(
        w,
        "    {{ (PVK_TO_WCHARS1)aVkToWch{COUNT}, {COUNT}, sizeof(aVkToWch{COUNT}[0]) }},"
    )?;
    writeln!(
        w,
        "    {{ (PVK_TO_WCHARS1)aVkToWch6, 6, sizeof(aVkToWch6[0]) }},"
    )?;
    writeln!(
        w,
        "    {{ (PVK_TO_WCHARS1)aVkToWch4, 4, sizeof(aVkToWch4[0]) }},"
    )?;
    writeln!(w, "    /* テンキーの数字は最後に置く */")?;
    writeln!(
        w,
        "    {{ (PVK_TO_WCHARS1)aVkToWchNumpad, 4, sizeof(aVkToWchNumpad[0]) }},"
    )?;
    writeln!(w, "    {{ NULL, 0, 0 }}\n}};\n")?;

    for (name, items) in [("aKeyNames", KEY_NAMES), ("aKeyNamesExt", KEY_NAMES_EXT)] {
        writeln!(w, "static ALLOC_SECTION_LDATA VSC_LPWSTR {name}[] = {{")?;
        for (scan, text) in items {
            writeln!(w, "    {{ 0x{scan:02x}, {} }},", wstr(text))?;
        }
        writeln!(w, "    {{ 0, NULL }}\n}};\n")?;
    }

    writeln!(w, "static ALLOC_SECTION_LDATA VK_F aVkToF[] = {{")?;
    let params = |p: &[(u8, u32); 8]| {
        p.iter()
            .map(|(i, v)| format!("{{ {i}, 0x{v:x} }}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    for f in VK_FUNCTIONS {
        writeln!(
            w,
            "    {{ 0x{:02x}, {}, {}, 0x{:02x},\n      {{ {} }},\n      {{ {} }} }},",
            f.vk,
            f.proc_type,
            f.proc_current,
            f.proc_switch,
            params(&f.proc),
            params(&f.proc_alt)
        )?;
    }
    writeln!(w, "}};\n")?;
    writeln!(w, "#define NUM_VK_TO_F {}", VK_FUNCTIONS.len())?;
    Ok(s)
}

/// 代替文字の一覧（docs/substitutes.md。FR-015）。
pub fn substitutes_md(layout: &Layout) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<!-- 生成物（cargo xtask gen-kbd）。手で編集しない。元は layouts/nicola.toml の [substitutes] -->"
    );
    let _ = writeln!(s, "# 代替文字の一覧\n");
    let _ = writeln!(
        s,
        "NICOLA 配列で定義されているが、Windows のキーボードレイアウトの仕組みでは入力できない記号と、代わりに入力する文字です（{} {}）。\n",
        layout.name, layout.version
    );
    let _ = writeln!(s, "| 配列表の文字 | 入力される文字 |\n|---|---|");
    for (from, to) in &layout.substitutes {
        let _ = writeln!(
            s,
            "| {from}（U+{:04X}） | {to}（U+{:04X}） |",
            from.chars().next().map_or(0, |c| c as u32),
            to.chars().next().map_or(0, |c| c as u32)
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use morote_core::layout::nicola;

    #[test]
    /// 英数では L・R・M を無視する（Shift + M は何も出さない）。かなでは L・R・M がそれぞれの列になる。
    fn mod_number_maps_faces() {
        use column::*;
        assert_eq!(mod_number(0), BASE);
        assert_eq!(mod_number(LEFT_FACE_BIT), BASE);
        assert_eq!(mod_number(RIGHT_FACE_BIT), BASE);
        // M だけ（英数）は JIS と同じ列、Shift + M（英数）は何も出さない、Shift + M（かな）は濁点の列（Google 日本語入力のため）
        assert_eq!(mod_number(MARK_BIT), BASE);
        assert_eq!(mod_number(KBDSHIFT | MARK_BIT), INVALID);
        assert_eq!(mod_number(KBDKANA | KBDSHIFT | MARK_BIT), KANA_MARK);
        // Shift と L・R は今までどおり kbd106.dll と同じ列
        assert_eq!(mod_number(KBDSHIFT | RIGHT_FACE_BIT), SHIFT);
        assert_eq!(mod_number(KBDKANA | KBDSHIFT | LEFT_FACE_BIT), KANA_SHIFT);
        assert_eq!(mod_number(KBDKANA), KANA);
        assert_eq!(mod_number(KBDKANA | LEFT_FACE_BIT), KANA_LEFT);
        assert_eq!(mod_number(KBDKANA | RIGHT_FACE_BIT), KANA_RIGHT);
        assert_eq!(mod_number(KBDKANA | MARK_BIT), KANA_MARK);
        assert_eq!(mod_number(KBDKANA | KBDSHIFT), KANA_SHIFT);
        assert_eq!(
            mod_number(KBDKANA | LEFT_FACE_BIT | RIGHT_FACE_BIT),
            INVALID
        );
        assert_eq!(mod_number(KBDALT), INVALID);
    }

    #[test]
    /// 生成できる。文字キーの VK は重ならず、仮想修飾キーのスキャンコードは空いている。
    fn tables_are_generated() {
        let text = kbd_tables(nicola()).unwrap();
        assert!(text.contains("aVkToWch11"));
        assert_eq!(char_key_vks().unwrap().len(), CHAR_KEYS.len());
    }

    #[test]
    /// 文字キーの行: C01（A）は英数 a / A、かなは通常面「う」→「ｳ」、左「を」→「ｦ」、右「ゔ」→「ｳ」（濁点は続けて送る）。
    fn char_key_row_for_c01() {
        use column::*;
        let vks = char_key_vks().unwrap();
        let row = char_key_row(nicola(), 25, vks[25]).unwrap();
        assert_eq!(CHAR_KEYS[25].0, "C01");
        assert_eq!(row[usize::from(BASE)], 'a' as u16);
        assert_eq!(row[usize::from(SHIFT)], 'A' as u16);
        assert_eq!(row[usize::from(KANA)], 'ｳ' as u16);
        assert_eq!(row[usize::from(KANA_SHIFT)], 'ｳ' as u16);
        assert_eq!(row[usize::from(KANA_LEFT)], 'ｦ' as u16);
        assert_eq!(row[usize::from(KANA_RIGHT)], 'ｳ' as u16);
        assert_eq!(row[usize::from(KANA_MARK)], NONE);
    }
}
