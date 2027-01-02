//! 配列表のテスト（tasks.md T023、SC-001）。
//!
//! 期待値は、NICOLA 規格書の本文 3 の図 1・図 2 と本文 4「文字の選択」から、`layouts/nicola.toml` とは別に書き起こしたもの。
//! 2018.11 の訂正（B01 単独 =「．」、B10 単独 =「・」、D12 単独 =「゛」・シフト =「゜」）を反映している。

use morote_core::jis::JIS_KEYS;
use morote_core::key::{CHAR_KEYS, PhysicalKey};
use morote_core::layout::{FaceId, InputMode, Mark, Role, char_of, kana_shift_is_jis, nicola};

/// 段ごとの期待値。1 文字が 1 つの位置（01 から順）で、`_` は「何も出さない」。
/// (段, 面, 文字の並び)
const EXPECTED: [(&str, &str, &str); 9] = [
    ("D", "normal", "。かたこさらちくつ，、゛"),
    ("C", "normal", "うしてけせはときいん"),
    ("B", "normal", "．ひすふへめそねほ・"),
    ("D", "left", "ぁえりゃれぱぢぐづぴ_゜"),
    ("C", "left", "をあなゅもばどぎぽ_"),
    ("B", "left", "ぅーろやぃぷぞぺぼ゛"),
    ("D", "right", "゜がだござよにるまぇ_゜"),
    // C01 親指右の「ゔ」は規格書で任意。置くことにした（2027-01-02。利用者の要望）
    ("C", "right", "ゔじでげぜみおのょっ"),
    ("B", "right", "_びずぶべぬゆむわぉ"),
];

fn key(name: &str) -> PhysicalKey {
    PhysicalKey::from_name(name).unwrap()
}

/// 規格書が定める (位置コード, 面の名前) → 文字。`None` は何も出さない。
fn expected_entries() -> Vec<(String, &'static str, Option<String>)> {
    let mut entries = Vec::new();
    for (row, face, chars) in EXPECTED {
        for (i, c) in chars.chars().enumerate() {
            let position = format!("{row}{:02}", i + 1);
            let text = (c != '_').then(|| c.to_string());
            entries.push((position, face, text));
        }
    }
    entries
}

#[test]
/// 面は通常・左・右の 3 つで、左右の親指キーの面が割り当てられている。
fn nicola_has_three_faces() {
    let layout = nicola();
    assert_eq!(layout.name, "NICOLA");
    assert_eq!(layout.version, "2018.11");
    assert_eq!(layout.faces.len(), 3);
    assert_eq!(layout.normal_face(), layout.face_by_id("normal").unwrap());
    assert_eq!(layout.face_for(Role::LeftThumb), layout.face_by_id("left"));
    assert_eq!(
        layout.face_for(Role::RightThumb),
        layout.face_by_id("right")
    );
}

#[test]
/// かな入力では、規格書が定める全位置 × 3 面が規格書どおりである（SC-001）。
fn kana_output_matches_spec_for_all_positions_and_faces() {
    let layout = nicola();
    let entries = expected_entries();
    assert_eq!(entries.len(), 32 * 3, "規格書が定める位置は 32");
    for (position, face, expected) in entries {
        let face_id = layout.face_by_id(face).unwrap();
        let actual = char_of(layout, key(&position), face_id, InputMode::Kana).map(|o| o.text);
        assert_eq!(actual, expected, "{position} {face}");
    }
}

/// 最上段の割り当て（規格書の外。2026-12-20 に利用者が決めた）。[単独, 親指左, 親指右]。空文字列は何も出さない。
const NUMBER_ROW: [(&str, [&str; 3]); 13] = [
    ("E01", ["1", "?", "?"]),
    ("E02", ["2", "/", "/"]),
    ("E03", ["3", "~", "~"]),
    ("E04", ["4", "｢", "｢"]),
    ("E05", ["5", "｣", "｣"]),
    ("E06", ["6", "[", "["]),
    ("E07", ["7", "]", "]"]),
    ("E08", ["8", "(", "("]),
    ("E09", ["9", ")", ")"]),
    ("E10", ["0", "{", "{"]),
    ("E11", ["-", "}", "}"]),
    ("E12", ["^", "", ""]),
    ("E13", ["\\", "", ""]),
];

#[test]
/// 最上段は、決めた割り当てのとおり。かな入力の Shift は JIS 配列の Shift 側（「!」など）になる。
fn number_row_follows_assignment() {
    let layout = nicola();
    for (position, faces) in NUMBER_ROW {
        let physical = key(position);
        for (face, expected) in faces.iter().enumerate() {
            let actual = char_of(layout, physical, FaceId(face as u8), InputMode::Kana);
            let expected = (!expected.is_empty()).then(|| expected.to_string());
            assert_eq!(actual.map(|o| o.text), expected, "{position} {face}");
        }
        assert!(kana_shift_is_jis(layout, physical), "{position}");
    }
    // 規格書が定める位置では、かな入力の Shift は通常面
    assert!(!kana_shift_is_jis(layout, key("C01")));
    assert!(!kana_shift_is_jis(layout, key("B01")));
}

#[test]
/// 規格書が定めない位置のうち、配列表にない C11、C12、B11 は、かな入力でも面によらず JIS 配列の英字・記号を出す。
fn undefined_positions_output_jis_alnum_in_kana_mode() {
    let layout = nicola();
    let defined: Vec<String> = expected_entries().into_iter().map(|(p, _, _)| p).collect();
    let mut count = 0;
    for (index, (position, physical)) in CHAR_KEYS.iter().enumerate() {
        if defined.iter().any(|p| p == position) || position.starts_with('E') {
            continue;
        }
        assert!(kana_shift_is_jis(layout, *physical), "{position}");
        count += 1;
        for face in 0..3 {
            let output = char_of(layout, *physical, FaceId(face), InputMode::Kana).unwrap();
            assert_eq!(output.text, JIS_KEYS[index].alnum, "{position}");
        }
    }
    assert_eq!(count, 3, "C11、C12、B11");
}

#[test]
/// 英数入力では、全文字キーで面によらず JIS 配列の英字・記号を出す（FR-012）。
fn alnum_mode_outputs_jis_regardless_of_face() {
    let layout = nicola();
    for (index, (position, physical)) in CHAR_KEYS.iter().enumerate() {
        for face in 0..3 {
            let output = char_of(layout, *physical, FaceId(face), InputMode::Alnum).unwrap();
            assert_eq!(output.text, JIS_KEYS[index].alnum, "{position}");
            assert_eq!(output.mark, None, "{position}");
        }
    }
}

#[test]
/// 代替の文字は `substitutes` のとおり、濁音・半濁音は清音と濁点・半濁点に分ける（FR-015、R-03）。
fn substitutes_and_voiced_marks() {
    let layout = nicola();
    assert_eq!(
        layout.substitutes,
        vec![
            ("，".to_string(), ",".to_string()),
            ("．".to_string(), ".".to_string())
        ]
    );
    let normal = layout.face_by_id("normal").unwrap();
    let left = layout.face_by_id("left").unwrap();
    let right = layout.face_by_id("right").unwrap();
    let out = |name: &str, face| char_of(layout, key(name), face, InputMode::Kana).unwrap();

    let period = out("B01", normal);
    assert_eq!(
        (period.text.as_str(), period.base, period.mark),
        ("．", '.', None)
    );
    let comma = out("D10", normal);
    assert_eq!(
        (comma.text.as_str(), comma.base, comma.mark),
        ("，", ',', None)
    );

    let ga = out("D02", right);
    assert_eq!((ga.base, ga.mark), ('ｶ', Some(Mark::Dakuten)));
    let pa = out("D06", left);
    assert_eq!((pa.base, pa.mark), ('ﾊ', Some(Mark::Handakuten)));
    let dakuten = out("D12", normal);
    assert_eq!((dakuten.base, dakuten.mark), ('ﾞ', None));
    let u = out("C01", normal);
    assert_eq!((u.base, u.mark), ('ｳ', None));
}

#[test]
/// 文字キーでないキーと、範囲外の面には出力がない。
fn non_char_keys_and_unknown_faces_have_no_output() {
    let layout = nicola();
    assert_eq!(
        char_of(layout, key("Muhenkan"), FaceId(0), InputMode::Kana),
        None
    );
    assert_eq!(
        char_of(layout, key("C01"), FaceId(3), InputMode::Kana),
        None
    );
}
