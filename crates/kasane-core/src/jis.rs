//! JIS 配列（OADG 109A）の表。
//!
//! レイアウト DLL の英数の列と、修飾ビットなしの列（JIS かな配列）の唯一の定義である
//! （FR-012、FR-013、SC-009。憲章 原則 VII DRY）。
//! かなは全角のひらがな・記号で書く。OS のレイアウトが出す半角カタカナへの変換は生成時に行う。
//!
//! かなの Shift 側のうち、小書きのかな・句読点・かぎ括弧以外は、Shift なしと同じかなとしている。
//! `kbd106.dll` と同じかどうかは、レイアウト DLL の結合テスト（tasks.md T026）で確かめる。

/// 文字キー 1 つ分の JIS 配列の出力。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct JisKey {
    /// 位置コード（`E01` など）
    pub position: &'static str,
    /// 英数入力・Shift なし
    pub alnum: &'static str,
    /// 英数入力・Shift あり。何も出さないキーは `None`
    pub alnum_shift: Option<&'static str>,
    /// かな入力・Shift なし
    pub kana: &'static str,
    /// かな入力・Shift あり
    pub kana_shift: &'static str,
}

const fn k(
    position: &'static str,
    alnum: &'static str,
    alnum_shift: Option<&'static str>,
    kana: &'static str,
    kana_shift: &'static str,
) -> JisKey {
    JisKey {
        position,
        alnum,
        alnum_shift,
        kana,
        kana_shift,
    }
}

/// JIS 配列の全文字キー（`key::CHAR_KEYS` と同じ順）。
pub const JIS_KEYS: [JisKey; 48] = [
    k("E01", "1", Some("!"), "ぬ", "ぬ"),
    k("E02", "2", Some("\""), "ふ", "ふ"),
    k("E03", "3", Some("#"), "あ", "ぁ"),
    k("E04", "4", Some("$"), "う", "ぅ"),
    k("E05", "5", Some("%"), "え", "ぇ"),
    k("E06", "6", Some("&"), "お", "ぉ"),
    k("E07", "7", Some("'"), "や", "ゃ"),
    k("E08", "8", Some("("), "ゆ", "ゅ"),
    k("E09", "9", Some(")"), "よ", "ょ"),
    k("E10", "0", None, "わ", "を"),
    k("E11", "-", Some("="), "ほ", "ほ"),
    k("E12", "^", Some("~"), "へ", "へ"),
    k("E13", "\\", Some("|"), "ー", "ー"),
    k("D01", "q", Some("Q"), "た", "た"),
    k("D02", "w", Some("W"), "て", "て"),
    k("D03", "e", Some("E"), "い", "ぃ"),
    k("D04", "r", Some("R"), "す", "す"),
    k("D05", "t", Some("T"), "か", "か"),
    k("D06", "y", Some("Y"), "ん", "ん"),
    k("D07", "u", Some("U"), "な", "な"),
    k("D08", "i", Some("I"), "に", "に"),
    k("D09", "o", Some("O"), "ら", "ら"),
    k("D10", "p", Some("P"), "せ", "せ"),
    k("D11", "@", Some("`"), "゛", "゛"),
    k("D12", "[", Some("{"), "゜", "「"),
    k("C01", "a", Some("A"), "ち", "ち"),
    k("C02", "s", Some("S"), "と", "と"),
    k("C03", "d", Some("D"), "し", "し"),
    k("C04", "f", Some("F"), "は", "は"),
    k("C05", "g", Some("G"), "き", "き"),
    k("C06", "h", Some("H"), "く", "く"),
    k("C07", "j", Some("J"), "ま", "ま"),
    k("C08", "k", Some("K"), "の", "の"),
    k("C09", "l", Some("L"), "り", "り"),
    k("C10", ";", Some("+"), "れ", "れ"),
    k("C11", ":", Some("*"), "け", "け"),
    k("C12", "]", Some("}"), "む", "」"),
    k("B01", "z", Some("Z"), "つ", "っ"),
    k("B02", "x", Some("X"), "さ", "さ"),
    k("B03", "c", Some("C"), "そ", "そ"),
    k("B04", "v", Some("V"), "ひ", "ひ"),
    k("B05", "b", Some("B"), "こ", "こ"),
    k("B06", "n", Some("N"), "み", "み"),
    k("B07", "m", Some("M"), "も", "も"),
    k("B08", ",", Some("<"), "ね", "、"),
    k("B09", ".", Some(">"), "る", "。"),
    k("B10", "/", Some("?"), "め", "・"),
    k("B11", "\\", Some("_"), "ろ", "ろ"),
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
        assert_eq!(by_position("C01").unwrap().kana, "ち");
        assert_eq!(by_position("B11").unwrap().alnum_shift, Some("_"));
        assert!(by_position("A01").is_none());
    }
}
