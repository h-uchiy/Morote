//! JIS 配列（OADG 109A）の表。
//!
//! レイアウト DLL の英数の列の唯一の定義である（FR-012、SC-009。憲章 原則 VII DRY）。
//! かなの列は NICOLA の配列表（`layout`）から作る。JIS かな配列は使わない
//! （2026-12-20 に FR-013 を緩め、常駐部が止まっているときのかな入力も NICOLA の通常面にした）。

/// 文字キー 1 つ分の JIS 配列の出力。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct JisKey {
    /// 位置コード（`E01` など）
    pub position: &'static str,
    /// 英数入力・Shift なし
    pub alnum: &'static str,
    /// 英数入力・Shift あり。何も出さないキーは `None`
    pub alnum_shift: Option<&'static str>,
}

const fn k(
    position: &'static str,
    alnum: &'static str,
    alnum_shift: Option<&'static str>,
) -> JisKey {
    JisKey {
        position,
        alnum,
        alnum_shift,
    }
}

/// JIS 配列の全文字キー（`key::CHAR_KEYS` と同じ順）。
pub const JIS_KEYS: [JisKey; 48] = [
    k("E01", "1", Some("!")),
    k("E02", "2", Some("\"")),
    k("E03", "3", Some("#")),
    k("E04", "4", Some("$")),
    k("E05", "5", Some("%")),
    k("E06", "6", Some("&")),
    k("E07", "7", Some("'")),
    k("E08", "8", Some("(")),
    k("E09", "9", Some(")")),
    k("E10", "0", None),
    k("E11", "-", Some("=")),
    k("E12", "^", Some("~")),
    k("E13", "\\", Some("|")),
    k("D01", "q", Some("Q")),
    k("D02", "w", Some("W")),
    k("D03", "e", Some("E")),
    k("D04", "r", Some("R")),
    k("D05", "t", Some("T")),
    k("D06", "y", Some("Y")),
    k("D07", "u", Some("U")),
    k("D08", "i", Some("I")),
    k("D09", "o", Some("O")),
    k("D10", "p", Some("P")),
    k("D11", "@", Some("`")),
    k("D12", "[", Some("{")),
    k("C01", "a", Some("A")),
    k("C02", "s", Some("S")),
    k("C03", "d", Some("D")),
    k("C04", "f", Some("F")),
    k("C05", "g", Some("G")),
    k("C06", "h", Some("H")),
    k("C07", "j", Some("J")),
    k("C08", "k", Some("K")),
    k("C09", "l", Some("L")),
    k("C10", ";", Some("+")),
    k("C11", ":", Some("*")),
    k("C12", "]", Some("}")),
    k("B01", "z", Some("Z")),
    k("B02", "x", Some("X")),
    k("B03", "c", Some("C")),
    k("B04", "v", Some("V")),
    k("B05", "b", Some("B")),
    k("B06", "n", Some("N")),
    k("B07", "m", Some("M")),
    k("B08", ",", Some("<")),
    k("B09", ".", Some(">")),
    k("B10", "/", Some("?")),
    k("B11", "\\", Some("_")),
];

/// 位置コードから JIS 配列の出力を引く。
pub fn by_position(position: &str) -> Option<&'static JisKey> {
    JIS_KEYS.iter().find(|key| key.position == position)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::CHAR_KEYS;

    #[test]
    /// 文字キーの対応表と同じ順で、全キーがある。
    fn all_keys_in_char_key_order() {
        for (jis, (position, _)) in JIS_KEYS.iter().zip(CHAR_KEYS.iter()) {
            assert_eq!(jis.position, *position);
        }
    }

    #[test]
    /// 位置コードで引ける。
    fn lookup_by_position() {
        assert_eq!(by_position("C01").unwrap().alnum, "a");
        assert_eq!(by_position("B11").unwrap().alnum_shift, Some("_"));
        assert!(by_position("A01").is_none());
    }
}
