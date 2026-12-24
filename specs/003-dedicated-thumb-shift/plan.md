# Implementation Plan: 親指キーをシフト専用にする・文字キーをリピートさせない

**Branch**: `003-dedicated-thumb-shift` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

設定ファイルに 2 つの項目を足す。`thumb.single_stroke`（親指キーの単独打鍵を届けるか。既定 `true`）と、
`judge.repeat`（文字キーをリピートさせるか。既定 `true`。`false` では文字キーを離したときに確定する）である。
変わるのはエンジン（`morote-core` の `config`・`judge`・`trace`）だけで、常駐部・レイアウト DLL・アイコン版は変えない。

v0.1.0-alpha.3 の `judge.unlimited`（`"thumb_first"`・`"char_first"`・`"both"`）はなくす。連続シフト（`"thumb_first"`）は「おこ」が「おご」になる誤判定のため削除し、
`"char_first"` は `judge.repeat = false` に置き換える（spec.md の Clarifications）。

## Technical Context

**Language/Version**: Rust（stable、edition 2024。001 と同じ）

**Primary Dependencies**: 001 と同じ。新しいクレートは足さない

**Storage**: 001 の設定ファイルに省略できる項目を 2 つ足す。`version` は 1 のまま

**Testing**: `cargo test`。判定は 001 と同じ表形式のテスト（`tests/judge_table.rs` の書き方）、設定は `tests/config.rs`。Linux の CI でも動く

**Target Platform**: Windows 11（x64）

**Performance Goals**: 001 の SC-002 を変えない（リピートさせない設定の単独打鍵は、利用者が選んだとおり離したときに確定する）

**Constraints**: キー処理の経路でメモリ確保を増やさない

**Scale/Scope**: 設定 2 項目、判定の規則 3 つ（単独打鍵を届けない、文字キーの判定待ちの期限なし、文字キーのリピートを届けない）

## Constitution Check

| 原則 | 確認内容 | 結果 |
|---|---|---|
| I. 入力を失わない | 単独打鍵を届けない親指キーは、押下も解放も届けない（対のまま）。素通しで届けた親指キーの押下には必ず解放を届ける。リピートを届けないのは押下の繰り返しだけで、解放は必ず届ける。乱数の打鍵列のテスト（001 の `every_output_press_is_released`）をすべての設定で回す | 適合 |
| II. 純粋なエンジン | 変更はエンジンの中だけで、時刻は今までどおり入力として受け取る。「期限なし」は `next_deadline` が `None` を返すだけで、時計を読まない。入力モードは今までどおり知らない（001 の FR-011） | 適合 |
| III. テストファースト | 設定の解析と判定の表形式テストを先に書き、失敗を確かめてから実装する | 適合（tasks で順序を守る） |
| IV. 設定ファイルが唯一の真実 | 設定は設定ファイルだけで選ぶ。既存の項目の意味は変えず、`version` も上げない（`judge.unlimited` はプレリリースにだけあった項目。spec.md の Assumptions） | 適合 |
| V. 低遅延・軽量 | 確定を離すまで遅らせるのは、利用者がリピートさせない設定を選んだときだけ | 適合 |
| VI. 小さく始める | 連続シフト、かな入力のときだけの設定は作らない | 適合 |
| VII. SOLID・DRY・YAGNI | 設定の分岐は `Judge` の 4 か所（親指キーの単独打鍵の確定、文字キーの期限、C 待ちでの親指キーの押下、文字キーのリピート）に閉じる。v0.1.0-alpha.3 の連続シフトのコード（`start_char`・`shifting_thumb`）は消す。設定の既定値は `Config::default` と `DEFAULT_CONFIG_TOML` の 2 か所で、一致をテストで確かめる（001 と同じ） | 適合 |
| VIII. 日本語 | ドキュメント・コメントは日本語、識別子は英語 | 適合 |

違反はなく、Complexity Tracking に記録するものはない。

## 設計

### 設定（001 の data-model.md §7、contracts/config-file.md に追記する）

| 項目 | 型 | 既定値 | 検証 |
|---|---|---|---|
| `thumb.single_stroke` | 真偽値 | `true` | — 。`false` で親指キーの単独打鍵を届けない（FR-001、FR-002） |
| `judge.repeat` | 真偽値 | `true` | — 。`false` で文字キーをリピートさせず、離したときに確定する（FR-003、FR-004、FR-006） |

- 2 つは独立に選べ、組み合わせの誤りはない。
- `judge.unlimited` があれば誤りとし、その位置を指して「なくなった。代わりは `judge.repeat = false`」と案内する（FR-007）。
  知らない項目の一般の誤り（001）より分かりやすくするため、解析の型にだけ残して、値を読む前に誤りにする。
- エンジンの `JudgeConfig` に `thumb_single_stroke: bool` と `char_repeat: bool` を足す。

### 判定（001 の data-model.md §5 の表に足す規則）

001 の遷移表はそのまま使い、次の点だけを変える。

1. **単独打鍵を届けない**（`thumb_single_stroke = false`）: 「M を単独打鍵（`Pass`）として確定する」すべての箇所（期限、M を離す、別の親指キー、3 打鍵の振り分け、修飾キーなどによる確定）で、
   `Pass` を出さず、M を `consumed`（解放を届けない、リピートを無視する）にする。判定の記録（`Decision`、判定 = 単独打鍵）は残す。
   修飾キーを押しているときに押した親指キーは、001 のとおり `Passed`（素通し）にする。
2. **リピートさせない**（`char_repeat = false`）:
   - 「C 待ち」の期限をなくす（`next_deadline` は `None`）。C は離したとき・別の文字キー・修飾キーなどで、001 の規則のとおり確定する。
   - 「C 待ち」で親指キー M を押したとき、t1 = M − C ≦ T なら 001 のとおり「C→M 待ち」へ。t1 > T なら C をすぐ M の面で確定し（規則 = `LateThumb`）、M を `consumed` にする。
   - 文字キーとして確定したキー（`held` が `Char`）のリピートは出力しない。判定待ちのキーのリピートは 001 のとおり無視する。`Passed` のキーのリピートは 001 のとおり届ける。
   - 親指キーが先の判定（「M 待ち」「M→C 待ち」の期限）は 001 のまま。

- 判定の記録の規則（`Rule`）に `LateThumb`（文字キーを押してから判定時間を過ぎた後の親指キーとの同時打鍵）を足す（FR-008。v0.1.0-alpha.3 の `Continuous` を改めた）。
- 設定の切替（`set_config`）は 001 のとおり、判定待ちを確定してから新しい設定にする。押下中のキーの状態は保つ。

## Project Structure

```text
specs/003-dedicated-thumb-shift/
├── spec.md
├── plan.md        # 本ファイル（data-model と contracts の変更もここに書き、001 の文書に追記する）
├── quickstart.md
└── tasks.md

crates/morote-core/src/config.rs   # 設定の項目、解析、既定の内容
crates/morote-core/src/judge.rs    # 判定の規則
crates/morote-core/src/trace.rs    # Rule::LateThumb
crates/morote-core/tests/config.rs
crates/morote-core/tests/judge_table.rs
crates/morote-core/tests/session.rs
docs/install.md                    # 設定の表と、IME で変換・無変換を割り当てる手順の例
```
