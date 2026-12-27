//! 遅延のカスタムアクションに渡す `CustomActionData` の組み立てと解析。
//!
//! 遅延のカスタムアクションはプロパティを直接読めないので、即時のカスタムアクション（`PrepareData`）が
//! 必要な値を 1 つの文字列にまとめる。形は `キー=値` を `;` で区切ったもの。値の中の `\`・`;`・`=` は `\` を前に付ける。

use std::collections::BTreeMap;
use std::fmt;

/// `CustomActionData` の誤り。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataError {
    /// `=` のない項目、`\` で終わる値など。
    Malformed(String),
    /// 同じキーが 2 度ある。
    Duplicate(String),
    /// 要るキーがない。
    Missing(String),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(item) => write!(f, "CustomActionData の形が正しくありません: {item}"),
            Self::Duplicate(key) => write!(f, "CustomActionData に {key} が 2 度あります"),
            Self::Missing(key) => write!(f, "CustomActionData に {key} がありません"),
        }
    }
}

impl std::error::Error for DataError {}

/// 解析した `CustomActionData`。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionData(BTreeMap<String, String>);

/// キーと値の組を `CustomActionData` の文字列にする。キーは英数字だけにすること。
pub fn build(pairs: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (i, (key, value)) in pairs.iter().enumerate() {
        debug_assert!(is_key(key), "{key}");
        if i > 0 {
            out.push(';');
        }
        out.push_str(key);
        out.push('=');
        for c in value.chars() {
            if matches!(c, '\\' | ';' | '=') {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out
}

fn is_key(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// `CustomActionData` の文字列を解析する。
pub fn parse(text: &str) -> Result<ActionData, DataError> {
    let mut map = BTreeMap::new();
    if text.is_empty() {
        return Ok(ActionData(map));
    }
    let malformed = || DataError::Malformed(text.to_owned());
    let mut chars = text.chars();
    loop {
        let mut key = String::new();
        loop {
            match chars.next() {
                Some('=') => break,
                Some(c) => key.push(c),
                None => return Err(malformed()),
            }
        }
        if !is_key(&key) {
            return Err(malformed());
        }
        let mut value = String::new();
        let more = loop {
            match chars.next() {
                Some('\\') => match chars.next() {
                    Some(c @ ('\\' | ';' | '=')) => value.push(c),
                    _ => return Err(malformed()),
                },
                Some(';') => break true,
                Some('=') => return Err(malformed()),
                Some(c) => value.push(c),
                None => break false,
            }
        };
        if map.contains_key(&key) {
            return Err(DataError::Duplicate(key));
        }
        map.insert(key, value);
        if !more {
            return Ok(ActionData(map));
        }
    }
}

impl ActionData {
    /// キーの値。ないときは誤り。
    pub fn get(&self, key: &str) -> Result<&str, DataError> {
        self.0
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| DataError::Missing(key.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 組み立てて解析すると、もとの値に戻る（区切りの文字や `\` を含む値、空の値も）。
    #[test]
    fn round_trips_values_with_separators() {
        let pairs = [
            ("UserSID", "S-1-5-21-1-2-3-1001"),
            ("Path", r"C:\Program Files\Morote\"),
            ("Odd", "a;b=c\\;d"),
            ("Empty", ""),
            ("UILevel", "5"),
        ];
        let data = parse(&build(&pairs)).unwrap();
        for (key, value) in pairs {
            assert_eq!(data.get(key).unwrap(), value, "{key}");
        }
    }

    #[test]
    fn builds_readable_text() {
        assert_eq!(build(&[("A", "1"), ("B", r"x;y\z")]), r"A=1;B=x\;y\\z");
    }

    #[test]
    fn empty_text_has_no_values() {
        let data = parse("").unwrap();
        assert_eq!(data.get("A"), Err(DataError::Missing("A".into())));
    }

    #[test]
    fn missing_key_is_error() {
        let data = parse("A=1").unwrap();
        assert_eq!(data.get("B"), Err(DataError::Missing("B".into())));
    }

    #[test]
    fn rejects_malformed_text() {
        for bad in ["A", "A=1;B", r"A=1\", "=1", r"A=\x", "A=1=2"] {
            assert!(matches!(parse(bad), Err(DataError::Malformed(_))), "{bad}");
        }
        assert_eq!(parse("A=1;A=2"), Err(DataError::Duplicate("A".into())));
    }
}
