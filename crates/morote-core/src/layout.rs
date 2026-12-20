//! 配列表（data-model.md §6、contracts/layout-definition.md）。
//!
//! 配列表の唯一の定義は `layouts/nicola.toml` である（憲章 原則 VII DRY）。ここでは、それを読み込んで検証し、
//! (物理キー, 面, 入力モード) → 出る文字を答える。レイアウト DLL のデータ表の生成と、エンジンの符号化表もここから作る。

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::jis;
use crate::key::{CHAR_KEYS, PhysicalKey};

/// 面の番号（data-model.md §3）。配列表の `faces` の順で 0 から数える。
/// NICOLA では 0 = 通常面、1 = 左シフト面、2 = 右シフト面。面の数は型で固定しない（FR-016）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct FaceId(pub u8);

/// 面にする同時打鍵のキーの役割（contracts/layout-definition.md の `with`）。
/// 役割と物理キーの対応は設定ファイル（`thumb.left` / `thumb.right`）で決まる。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Role {
    /// 左の親指キー（`left_thumb`）
    LeftThumb,
    /// 右の親指キー（`right_thumb`）
    RightThumb,
}

/// 面（data-model.md §6 `Layout.faces` の要素）。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Face {
    /// 面の名前（`normal` など）
    pub id: String,
    /// その面にする同時打鍵のキーの役割。通常面は空
    pub with: Vec<Role>,
}

/// 入力モード。テストとレイアウト DLL の生成のためだけの型で、判定エンジンは持たない（FR-011）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum InputMode {
    /// 英数入力（かなロックなし）
    Alnum,
    /// かな入力（かなロックあり）
    Kana,
}

/// 清音の後に続けて送る記号（R-03）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mark {
    /// 濁点「ﾞ」
    Dakuten,
    /// 半濁点「ﾟ」
    Handakuten,
}

/// 1 打鍵で出る文字。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KanaOutput {
    /// 配列表の文字（かな入力では全角のひらがな・記号。英数入力では JIS 配列の英字・記号）
    pub text: String,
    /// OS のレイアウトが出す文字（半角カタカナ・ASCII）。代替（`substitutes`）は適用済み
    pub base: char,
    /// `base` の後に続けて送る濁点・半濁点
    pub mark: Option<Mark>,
}

/// 文字キー 1 つ分の出力（data-model.md §6 `Layout.entries` の要素）。面の順に並ぶ。空文字列の面は `None`。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub outputs: Vec<Option<KanaOutput>>,
}

/// 配列表（data-model.md §6 `Layout`）。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layout {
    /// data-model.md §6 `Layout.name`
    pub name: String,
    /// data-model.md §6 `Layout.version`
    pub version: String,
    /// data-model.md §6 `Layout.faces`
    pub faces: Vec<Face>,
    /// data-model.md §6 `Layout.entries`。`key::CHAR_KEYS` の順。配列表にない位置は `None`
    /// （かな入力でも JIS 配列の英字・記号を出す）
    pub entries: Vec<Option<Entry>>,
    /// data-model.md §6 `Layout.substitutes`。（配列表の文字, 実際に出す文字）
    pub substitutes: Vec<(String, String)>,
}

/// 配列表の誤り。同梱の配列表に誤りがあれば、テストで見つける。
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LayoutError {
    #[error("配列表を解析できません: {0}")]
    Parse(String),
    #[error("配列表の形式 {0} には対応していません（対応しているのは 1）")]
    Format(u32),
    #[error("配列表の名前または版が空です")]
    EmptyName,
    #[error("面の数が 1〜255 の範囲にありません（{0}）")]
    FaceCount(usize),
    #[error("面の名前「{0}」が重複しています")]
    DuplicateFace(String),
    #[error("面「{face}」の役割「{role}」は知らない役割です")]
    UnknownRole { face: String, role: String },
    #[error("役割の組み合わせが同じ面が複数あります（面「{0}」）")]
    DuplicateWith(String),
    #[error("通常面（with を持たない面）がちょうど 1 つではありません")]
    NormalFace,
    #[error("「{0}」は文字キーの位置コードではありません")]
    UnknownPosition(String),
    #[error("位置 {position} の出力が {actual} 個です（面の数は {expected}）")]
    OutputCount {
        position: String,
        expected: usize,
        actual: usize,
    },
    #[error(
        "位置 {position} の「{text}」は、OS のレイアウトで出せる文字に変換できず、代替もありません"
    )]
    Unrepresentable { position: String, text: String },
    #[error(
        "位置 {position} の通常面の「{text}」は濁音・半濁音です（通常面の文字は 1 打鍵で出せる文字でなければなりません）"
    )]
    VoicedOnNormalFace { position: String, text: String },
    #[error("代替「{from}」→「{to}」の右側は、OS のレイアウトで出せる 1 文字でなければなりません")]
    BadSubstitute { from: String, to: String },
}

/// 同梱の NICOLA 配列表（`layouts/nicola.toml`）。
const NICOLA_TOML: &str = include_str!("../../../layouts/nicola.toml");

/// 同梱の配列表を読み込む（contracts/engine-api.md `nicola`）。
///
/// 同梱の配列表に誤りがあれば panic する（ビルドに含めたデータの誤りなので。テストで先に見つける）。
pub fn nicola() -> &'static Layout {
    static NICOLA: OnceLock<Layout> = OnceLock::new();
    NICOLA.get_or_init(|| {
        parse_layout(NICOLA_TOML).expect("同梱の配列表 layouts/nicola.toml が正しい")
    })
}

/// (物理キー, 面, 入力モード) → 出る文字（contracts/engine-api.md `char_of`）。
///
/// - 英数入力では、面によらず JIS 配列の英字・記号（FR-012）。
/// - かな入力では、配列表のその面の文字。配列表にない位置では JIS 配列の英字・記号。
/// - 文字キーでない、面が範囲外、またはその面に何もない場合は `None`。
pub fn char_of(
    layout: &Layout,
    key: PhysicalKey,
    face: FaceId,
    mode: InputMode,
) -> Option<KanaOutput> {
    let index = key.char_index()?;
    if usize::from(face.0) >= layout.faces.len() {
        return None;
    }
    match (mode, &layout.entries[index]) {
        (InputMode::Kana, Some(entry)) => entry.outputs[usize::from(face.0)].clone(),
        _ => Some(alnum_output(index)),
    }
}

/// かな入力で Shift を押したとき、JIS 配列の Shift 側の文字を出す位置か（contracts/kbd-encoding.md の「レイアウト DLL の列」）。
///
/// かな入力の Shift は NICOLA の通常面にする（FR-008、FR-013）。ただし、配列表にない位置と、
/// 通常面の文字が JIS 配列の英字・記号と同じ位置（最上段の数字など）は、Shift で JIS 配列の記号（「!」など）を出す。
pub fn kana_shift_is_jis(layout: &Layout, key: PhysicalKey) -> bool {
    let Some(index) = key.char_index() else {
        return false;
    };
    match &layout.entries[index] {
        None => true,
        Some(entry) => {
            let normal = entry.outputs[usize::from(layout.normal_face().0)].as_ref();
            normal.is_some_and(|o| o.mark.is_none() && o.text == alnum_output(index).text)
        }
    }
}

impl Layout {
    /// 通常面（`with` を持たない面）。検証で、ちょうど 1 つあることを確かめている。
    pub fn normal_face(&self) -> FaceId {
        self.face_with(&[])
            .expect("検証済みの配列表には通常面がある")
    }

    /// 役割 1 つとの同時打鍵でなる面。ない場合は `None`。
    pub fn face_for(&self, role: Role) -> Option<FaceId> {
        self.face_with(&[role])
    }

    /// 面の名前から番号を引く。
    pub fn face_by_id(&self, id: &str) -> Option<FaceId> {
        self.faces.iter().position(|f| f.id == id).map(face_id)
    }

    /// 面の名前。
    pub fn face_name(&self, face: FaceId) -> &str {
        &self.faces[usize::from(face.0)].id
    }

    fn face_with(&self, roles: &[Role]) -> Option<FaceId> {
        self.faces.iter().position(|f| f.with == roles).map(face_id)
    }
}

fn face_id(index: usize) -> FaceId {
    FaceId(u8::try_from(index).expect("面の数は検証で 255 以下"))
}

/// 配列表の文字列を解析・検証する（contracts/layout-definition.md の「規則」）。
pub fn parse_layout(text: &str) -> Result<Layout, LayoutError> {
    let raw: RawLayout = toml::from_str(text).map_err(|e| LayoutError::Parse(e.to_string()))?;
    if raw.format != 1 {
        return Err(LayoutError::Format(raw.format));
    }
    if raw.name.is_empty() || raw.version.is_empty() {
        return Err(LayoutError::EmptyName);
    }
    let faces = parse_faces(&raw.faces)?;

    let mut substitutes = Vec::new();
    for (from, to) in &raw.substitutes {
        let mut chars = to.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if is_os_char(c) => substitutes.push((from.clone(), to.clone())),
            _ => {
                return Err(LayoutError::BadSubstitute {
                    from: from.clone(),
                    to: to.clone(),
                });
            }
        }
    }

    let mut entries: Vec<Option<Entry>> = vec![None; CHAR_KEYS.len()];
    for (position, outputs) in &raw.keys {
        let index = CHAR_KEYS
            .iter()
            .position(|(name, _)| name == position)
            .ok_or_else(|| LayoutError::UnknownPosition(position.clone()))?;
        if outputs.len() != faces.len() {
            return Err(LayoutError::OutputCount {
                position: position.clone(),
                expected: faces.len(),
                actual: outputs.len(),
            });
        }
        let outputs = outputs
            .iter()
            .map(|text| {
                if text.is_empty() {
                    return Ok(None);
                }
                let os_text = substitutes
                    .iter()
                    .find(|(from, _)| from == text)
                    .map_or(text.as_str(), |(_, to)| to.as_str());
                let (base, mark) =
                    to_os_chars(os_text).ok_or_else(|| LayoutError::Unrepresentable {
                        position: position.clone(),
                        text: text.clone(),
                    })?;
                Ok(Some(KanaOutput {
                    text: text.clone(),
                    base,
                    mark,
                }))
            })
            .collect::<Result<Vec<_>, _>>()?;
        // 通常面の文字はレイアウト DLL の修飾なしの列に置き、常駐部が止まっているときにも 1 打鍵で出す（FR-013、R-02）。
        let normal = faces
            .iter()
            .position(|f| f.with.is_empty())
            .expect("検証済み");
        if let Some(output) = &outputs[normal]
            && output.mark.is_some()
        {
            return Err(LayoutError::VoicedOnNormalFace {
                position: position.clone(),
                text: output.text.clone(),
            });
        }
        entries[index] = Some(Entry { outputs });
    }

    Ok(Layout {
        name: raw.name,
        version: raw.version,
        faces,
        entries,
        substitutes,
    })
}

fn parse_faces(raw: &[RawFace]) -> Result<Vec<Face>, LayoutError> {
    if raw.is_empty() || raw.len() > usize::from(u8::MAX) {
        return Err(LayoutError::FaceCount(raw.len()));
    }
    let mut faces: Vec<Face> = Vec::with_capacity(raw.len());
    for face in raw {
        if faces.iter().any(|f| f.id == face.id) {
            return Err(LayoutError::DuplicateFace(face.id.clone()));
        }
        let with = face
            .with
            .iter()
            .map(|role| match role.as_str() {
                "left_thumb" => Ok(Role::LeftThumb),
                "right_thumb" => Ok(Role::RightThumb),
                _ => Err(LayoutError::UnknownRole {
                    face: face.id.clone(),
                    role: role.clone(),
                }),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if faces.iter().any(|f| f.with == with) {
            return Err(LayoutError::DuplicateWith(face.id.clone()));
        }
        faces.push(Face {
            id: face.id.clone(),
            with,
        });
    }
    if faces.iter().filter(|f| f.with.is_empty()).count() != 1 {
        return Err(LayoutError::NormalFace);
    }
    Ok(faces)
}

/// JIS 配列の英字・記号（Shift なし）の出力。
fn alnum_output(index: usize) -> KanaOutput {
    let text = jis::JIS_KEYS[index].alnum;
    let base = text.chars().next().expect("JIS 配列の英字は 1 文字");
    KanaOutput {
        text: text.to_string(),
        base,
        mark: None,
    }
}

/// ひらがな（清音・小書き）と、対応する半角カタカナ。同じ順に並べる。
const HIRAGANA: &str = "ぁあぃいぅうぇえぉおかきくけこさしすせそたちっつてとなにぬねのはひふへほまみむめもゃやゅゆょよらりるれろわをん";
const HALFWIDTH: &str = "ｧｱｨｲｩｳｪｴｫｵｶｷｸｹｺｻｼｽｾｿﾀﾁｯﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓｬﾔｭﾕｮﾖﾗﾘﾙﾚﾛﾜｦﾝ";
/// 記号と、対応する半角の記号。
const SYMBOLS: [(char, char); 8] = [
    ('。', '｡'),
    ('、', '､'),
    ('・', '･'),
    ('「', '｢'),
    ('」', '｣'),
    ('ー', 'ｰ'),
    ('゛', 'ﾞ'),
    ('゜', 'ﾟ'),
];

/// 配列表の 1 文字を、OS のレイアウトが出す文字（と、続けて送る濁点・半濁点）に変換する（R-03）。
/// 変換できなければ `None`。
fn to_os_chars(text: &str) -> Option<(char, Option<Mark>)> {
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if is_os_char(c) {
        return Some((c, None));
    }
    if let Some(&(_, half)) = SYMBOLS.iter().find(|(full, _)| *full == c) {
        return Some((half, None));
    }
    if let Some(half) = halfwidth_of(c) {
        return Some((half, None));
    }
    if c == 'ゔ' {
        return Some(('ｳ', Some(Mark::Dakuten)));
    }
    // 濁音は清音の次の符号位置、半濁音（ぱ行）は清音の 2 つ後にある。
    let code = u32::from(c);
    let before = |n: u32| char::from_u32(code - n).and_then(halfwidth_of);
    const DAKUON: &str = "がぎぐげござじずぜぞだぢづでどばびぶべぼ";
    const HANDAKUON: &str = "ぱぴぷぺぽ";
    if DAKUON.contains(c) {
        return before(1).map(|h| (h, Some(Mark::Dakuten)));
    }
    if HANDAKUON.contains(c) {
        return before(2).map(|h| (h, Some(Mark::Handakuten)));
    }
    None
}

fn halfwidth_of(c: char) -> Option<char> {
    HIRAGANA
        .chars()
        .position(|h| h == c)
        .and_then(|i| HALFWIDTH.chars().nth(i))
}

/// OS のレイアウトがそのまま出せる文字（ASCII の印字可能文字と、半角カタカナ・記号）。
fn is_os_char(c: char) -> bool {
    c.is_ascii_graphic() || ('\u{FF61}'..='\u{FF9F}').contains(&c)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLayout {
    format: u32,
    name: String,
    version: String,
    faces: Vec<RawFace>,
    keys: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    substitutes: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFace {
    id: String,
    #[serde(default)]
    with: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    /// ひらがなと半角カタカナの対応表は同じ長さである。
    fn kana_tables_have_same_length() {
        assert_eq!(HIRAGANA.chars().count(), HALFWIDTH.chars().count());
    }

    #[test]
    /// 清音・濁音・半濁音・記号を、OS のレイアウトが出す文字に変換する。
    fn converts_to_os_chars() {
        assert_eq!(to_os_chars("う"), Some(('ｳ', None)));
        assert_eq!(to_os_chars("ぁ"), Some(('ｧ', None)));
        assert_eq!(to_os_chars("が"), Some(('ｶ', Some(Mark::Dakuten))));
        assert_eq!(to_os_chars("ぢ"), Some(('ﾁ', Some(Mark::Dakuten))));
        assert_eq!(to_os_chars("ぼ"), Some(('ﾎ', Some(Mark::Dakuten))));
        assert_eq!(to_os_chars("ぱ"), Some(('ﾊ', Some(Mark::Handakuten))));
        assert_eq!(to_os_chars("ぽ"), Some(('ﾎ', Some(Mark::Handakuten))));
        assert_eq!(to_os_chars("ゔ"), Some(('ｳ', Some(Mark::Dakuten))));
        assert_eq!(to_os_chars("゛"), Some(('ﾞ', None)));
        assert_eq!(to_os_chars("。"), Some(('｡', None)));
        assert_eq!(to_os_chars("."), Some(('.', None)));
        assert_eq!(to_os_chars("．"), None);
        assert_eq!(to_os_chars("ゐ"), None);
        assert_eq!(to_os_chars("かな"), None);
    }

    const MINIMAL: &str = r#"
format = 1
name = "T"
version = "1"
[[faces]]
id = "normal"
[[faces]]
id = "left"
with = ["left_thumb"]
[keys]
C01 = ["う", "を"]
"#;

    #[test]
    /// 最小の配列表を読み込める。配列表にない位置は、かな入力でも JIS の英字になる。
    fn parses_minimal_layout() {
        let layout = parse_layout(MINIMAL).unwrap();
        let c01 = PhysicalKey::from_name("C01").unwrap();
        let e01 = PhysicalKey::from_name("E01").unwrap();
        assert_eq!(layout.normal_face(), FaceId(0));
        assert_eq!(layout.face_for(Role::LeftThumb), Some(FaceId(1)));
        assert_eq!(layout.face_for(Role::RightThumb), None);
        assert_eq!(
            char_of(&layout, c01, FaceId(1), InputMode::Kana)
                .unwrap()
                .text,
            "を"
        );
        assert_eq!(
            char_of(&layout, e01, FaceId(1), InputMode::Kana)
                .unwrap()
                .text,
            "1"
        );
        assert_eq!(char_of(&layout, c01, FaceId(2), InputMode::Kana), None);
    }

    #[test]
    /// 規則に反する配列表は、理由の分かる誤りになる。
    fn rejects_invalid_layouts() {
        let cases: [(&str, &str, LayoutError); 6] = [
            (
                r#"C01 = ["う", "を"]"#,
                r#"C01 = ["が", "を"]"#,
                LayoutError::VoicedOnNormalFace {
                    position: "C01".into(),
                    text: "が".into(),
                },
            ),
            ("format = 1", "format = 2", LayoutError::Format(2)),
            (
                r#"C01 = ["う", "を"]"#,
                r#"C01 = ["う"]"#,
                LayoutError::OutputCount {
                    position: "C01".into(),
                    expected: 2,
                    actual: 1,
                },
            ),
            (
                r#"C01 = ["#,
                r#"X99 = ["#,
                LayoutError::UnknownPosition("X99".into()),
            ),
            (
                r#"C01 = ["う", "を"]"#,
                r#"C01 = ["ゐ", "を"]"#,
                LayoutError::Unrepresentable {
                    position: "C01".into(),
                    text: "ゐ".into(),
                },
            ),
            (
                r#"with = ["left_thumb"]"#,
                r#"with = ["foot"]"#,
                LayoutError::UnknownRole {
                    face: "left".into(),
                    role: "foot".into(),
                },
            ),
        ];
        for (from, to, expected) in cases {
            let text = MINIMAL.replacen(from, to, 1);
            assert_eq!(parse_layout(&text), Err(expected), "{to}");
        }
    }
}
