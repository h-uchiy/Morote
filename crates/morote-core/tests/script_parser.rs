//! 判定テストの補助（tests/common）が表を正しく読むことの確認。

mod common;

use common::{Expected, Input, parse_script};
use morote_core::key::{KeyAction, PhysicalKey};

fn key(name: &str) -> PhysicalKey {
    PhysicalKey::from_name(name).unwrap()
}

#[test]
/// contracts/engine-api.md の例を読める。
fn reads_engine_api_example() {
    let steps = parse_script(
        r"
        # 判定時間 T = 50ms, n = 1.86
        #  時刻(ms)  入力              →  出力
           0        Press C01
          20        Press Muhenkan                         （t1 = 20、期限 = 20 + 20 = 40）
          40        (期限)             →  Stroke(C01, left, Press)
          60        Release C01        →  Stroke(C01, left, Release)
          80        Release Muhenkan   →  （なし。同時打鍵に使った親指キー）
        ",
    );
    assert_eq!(steps.len(), 5);
    assert_eq!(steps[1].time, 20_000);
    assert!(
        matches!(steps[1].input, Input::Key(e) if e.key == key("Muhenkan") && e.action == KeyAction::Press)
    );
    assert_eq!(steps[1].expected, vec![]);
    assert_eq!(steps[2].input, Input::Timer);
    assert_eq!(
        steps[2].expected,
        vec![Expected::Stroke {
            key: key("C01"),
            face: "left".into(),
            action: KeyAction::Press
        }]
    );
    assert_eq!(steps[4].expected, vec![]);
}

#[test]
/// 複数の出力と、小数の時刻を読める。
fn reads_multiple_outputs_and_fractional_time() {
    let steps = parse_script("12.5 Press Esc → Stroke(C01, normal, Press) Pass(Esc, Press)");
    assert_eq!(steps[0].time, 12_500);
    assert_eq!(
        steps[0].expected,
        vec![
            Expected::Stroke {
                key: key("C01"),
                face: "normal".into(),
                action: KeyAction::Press
            },
            Expected::Pass {
                key: key("Esc"),
                action: KeyAction::Press
            },
        ]
    );
}

#[test]
#[should_panic(expected = "知らない物理キー名")]
/// 知らないキー名は、行番号付きで失敗する。
fn unknown_key_name_fails_with_line_number() {
    parse_script("0 Press Foo");
}
