//! 設定の解析のテスト（tasks.md T054、contracts/config-file.md の「規則」、data-model.md §7、FR-021）。

use morote_core::config::{
    Config, ConfigError, DEFAULT_CONFIG_TOML, InputMethod, JudgeConfig, parse_config,
};
use morote_core::key::PhysicalKey;

fn key(name: &str) -> PhysicalKey {
    PhysicalKey::from_name(name).unwrap()
}

/// `version = 1` に続けて `body` を書いた設定を解析する。
fn parse(body: &str) -> Result<Config, ConfigError> {
    parse_config(&format!("version = 1\n{body}"))
}

fn error(body: &str) -> ConfigError {
    parse(body).expect_err("誤りになる")
}

#[test]
/// 既定の設定ファイルの内容は、既定値になる。
fn default_toml_gives_default_config() {
    assert_eq!(
        parse_config(DEFAULT_CONFIG_TOML).unwrap(),
        Config::default()
    );
}

#[test]
/// BOM があってもなくても読める。
fn bom_is_accepted() {
    let with_bom = format!("\u{FEFF}{DEFAULT_CONFIG_TOML}");
    assert_eq!(parse_config(&with_bom).unwrap(), Config::default());
}

#[test]
/// 項目を省略すると既定値になる。version だけでもよい。
fn omitted_items_use_defaults() {
    assert_eq!(parse("").unwrap(), Config::default());
    let config = parse("[judge]\ntime_ms = 80\n").unwrap();
    assert_eq!(config.judge.time_ms, 80);
    assert_eq!(config.judge.sequential_factor, 1.86);
    let config = parse("[thumb]\nleft = \"Space\"\n").unwrap();
    assert_eq!(config.thumb.left, key("Space"));
    assert_eq!(config.thumb.right, key("Henkan"));
}

#[test]
/// version は必須で、1 だけを受け付ける。
fn version_is_required_and_must_be_known() {
    let e = parse_config("[judge]\ntime_ms = 80\n").unwrap_err();
    assert_eq!((e.line, e.column), (1, 1));
    assert!(e.message.contains("version"), "{e}");
    let e = parse_config("version = 2\n").unwrap_err();
    assert_eq!((e.line, e.column), (1, 11));
    assert!(e.message.contains("知らない版"), "{e}");
}

#[test]
/// 判定時間は 50〜200。誤りには行番号・列番号が付く。
fn judge_time_bounds() {
    assert_eq!(parse("[judge]\ntime_ms = 50").unwrap().judge.time_ms, 50);
    assert_eq!(parse("[judge]\ntime_ms = 200").unwrap().judge.time_ms, 200);
    for bad in [49, 201, -1] {
        let e = error(&format!("[judge]\ntime_ms = {bad}"));
        assert_eq!((e.line, e.column), (3, 11), "{bad}");
        assert!(e.message.contains("50〜200"), "{e}");
    }
}

#[test]
/// 係数 n は 1.0〜10.0。整数で書いてもよい。
fn sequential_factor_bounds() {
    assert_eq!(
        parse("[judge]\nsequential_factor = 1.0")
            .unwrap()
            .judge
            .sequential_factor,
        1.0
    );
    assert_eq!(
        parse("[judge]\nsequential_factor = 10")
            .unwrap()
            .judge
            .sequential_factor,
        10.0
    );
    for bad in ["0.99", "10.01", "nan"] {
        let e = error(&format!("[judge]\nsequential_factor = {bad}"));
        assert!(e.message.contains("1.0〜10.0"), "{bad}: {e}");
    }
}

#[test]
/// 親指キーは、知っている名前で、文字キーでなく、左右が異なること。
fn thumb_keys_are_validated() {
    let e = error("[thumb]\nleft = \"Muhenkann\"");
    assert_eq!((e.line, e.column), (3, 8));
    assert!(e.message.contains("Muhenkann"), "{e}");
    let e = error("[thumb]\nright = \"C01\"");
    assert!(e.message.contains("文字キー"), "{e}");
    let e = error("[thumb]\nleft = \"Henkan\"");
    assert!(e.message.contains("別のキー"), "{e}");
    let config = parse("[thumb]\nleft = \"Henkan\"\nright = \"Muhenkan\"").unwrap();
    assert_eq!(config.thumb.left, key("Henkan"));
}

#[test]
/// 切替のキーは 2〜4 個で、重複がなく、緊急脱出のキー操作と重ならないこと。
fn toggle_keys_are_validated() {
    let config = parse("[toggle]\nkeys = [\"LeftCtrl\", \"F11\"]").unwrap();
    assert_eq!(config.toggle.keys, [key("LeftCtrl"), key("F11")]);
    for bad in [
        "[\"F12\"]",
        "[\"LeftShift\", \"RightShift\", \"LeftAlt\", \"F11\", \"F12\"]",
    ] {
        let e = error(&format!("[toggle]\nkeys = {bad}"));
        assert!(e.message.contains("2〜4 個"), "{bad}: {e}");
    }
    let e = error("[toggle]\nkeys = [\"F12\", \"F12\"]");
    assert!(e.message.contains("同じキー"), "{e}");
    let e = error("[toggle]\nkeys = [\"F12\", \"Nope\"]");
    assert!(e.message.contains("Nope"), "{e}");
    // 緊急脱出のキーをすべて含む設定と、緊急脱出のキーの一部だけの設定は誤り（FR-023）
    for bad in [
        "[\"LeftCtrl\", \"RightCtrl\", \"Esc\", \"F12\"]",
        "[\"LeftCtrl\", \"RightCtrl\"]",
        "[\"RightCtrl\", \"Esc\"]",
    ] {
        let e = error(&format!("[toggle]\nkeys = {bad}"));
        assert!(e.message.contains("緊急脱出"), "{bad}: {e}");
    }
}

#[test]
/// log.debug は真偽値。
fn log_debug_is_boolean() {
    assert!(parse("[log]\ndebug = true").unwrap().log.debug);
    let e = error("[log]\ndebug = \"yes\"");
    assert_eq!(e.line, 3);
}

#[test]
/// 知らない表や項目は誤り（綴りの誤りに気付けるように）。
fn unknown_tables_and_items_are_errors() {
    let e = error("[judge]\ntime = 80");
    assert_eq!(e.line, 3);
    assert!(e.message.contains("time"), "{e}");
    let e = error("[jugde]\ntime_ms = 80");
    assert_eq!(e.line, 2);
    let e = parse_config("verison = 1\n").unwrap_err();
    assert_eq!(e.line, 1);
}

#[test]
/// 書き方の誤り（TOML として読めない）にも、行番号と日本語の説明が付く。
fn syntax_errors_have_positions() {
    let e = error("[judge]\ntime_ms = ");
    assert_eq!(e.line, 3);
    assert!(
        e.message
            .starts_with("設定ファイルの書き方に誤りがあります"),
        "{e}"
    );
    let e = error("[judge]\ntime_ms = 80.5");
    assert_eq!(e.line, 3);
    assert_eq!(e.to_string(), format!("3 行 11 列: {}", e.message));
}

// ---- 親指キーをシフト専用にする（specs/003-dedicated-thumb-shift、T001）------------------------

#[test]
/// 単独打鍵を届けるか（thumb.single_stroke）は真偽値で、既定は届ける。
fn thumb_single_stroke_is_boolean_and_defaults_to_true() {
    assert!(Config::default().thumb.single_stroke);
    assert!(parse("").unwrap().thumb.single_stroke);
    assert!(
        !parse("[thumb]\nsingle_stroke = false")
            .unwrap()
            .thumb
            .single_stroke
    );
    let e = error("[thumb]\nsingle_stroke = \"no\"");
    assert_eq!(e.line, 3);
}

#[test]
/// 文字キーのリピート（judge.repeat）は真偽値で、既定はリピートさせる。単独打鍵の扱いとは独立に選べる。
fn judge_repeat_is_boolean_and_independent() {
    assert!(Config::default().judge.repeat);
    assert!(JudgeConfig::default().char_repeat);
    for (body, repeat, single_stroke) in [
        ("[judge]\nrepeat = false", false, true),
        (
            "[judge]\nrepeat = false\n[thumb]\nsingle_stroke = false",
            false,
            false,
        ),
        (
            "[judge]\nrepeat = true\n[thumb]\nsingle_stroke = false",
            true,
            false,
        ),
    ] {
        let judge = parse(body).unwrap().judge_config();
        assert_eq!(judge.char_repeat, repeat, "{body}");
        assert_eq!(judge.thumb_single_stroke, single_stroke, "{body}");
    }
    let e = error("[judge]\nrepeat = \"off\"");
    assert_eq!(e.line, 3);
}

#[test]
/// v0.1.0-alpha.3 の judge.unlimited は誤りとし、代わりの設定を案内する（003 の FR-007）。
fn judge_unlimited_is_removed_with_guidance() {
    for value in ["\"off\"", "\"char_first\"", "\"thumb_first\"", "\"both\""] {
        let e = error(&format!(
            "[judge]\nunlimited = {value}\n[thumb]\nsingle_stroke = false"
        ));
        assert_eq!((e.line, e.column), (3, 13), "{value}");
        assert!(e.message.contains("なくなりました"), "{e}");
        assert!(e.message.contains("judge.repeat = false"), "{e}");
    }
}

#[test]
/// 入出力の方式は省略すると Interception。"hook" でキーボードフック（004 の FR-001）。
fn input_method_defaults_to_interception() {
    assert_eq!(Config::default().input.method, InputMethod::Interception);
    assert_eq!(parse("").unwrap().input.method, InputMethod::Interception);
    assert_eq!(
        parse("[input]\n").unwrap().input.method,
        InputMethod::Interception
    );
    assert_eq!(
        parse("[input]\nmethod = \"interception\"")
            .unwrap()
            .input
            .method,
        InputMethod::Interception
    );
    let config = parse("[input]\nmethod = \"hook\"").unwrap();
    assert_eq!(config.input.method, InputMethod::Hook);
    // ほかの設定は変わらない
    assert_eq!(config.judge_config(), Config::default().judge_config());
}

#[test]
/// 知らない方式・型・項目は、位置付きの誤り。
fn input_method_is_validated() {
    let e = error("[input]\nmethod = \"Hook\"");
    assert_eq!((e.line, e.column), (3, 10));
    assert!(e.message.contains("\"interception\""), "{e}");
    assert!(e.message.contains("\"hook\""), "{e}");
    let e = error("[input]\nmethod = 1");
    assert_eq!(e.line, 3);
    let e = error("[input]\nmode = \"hook\"");
    assert_eq!(e.line, 3);
}
