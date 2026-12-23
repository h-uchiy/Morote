# Implementation Plan: 親指キーをシフト専用にする

**Branch**: `003-dedicated-thumb-shift` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

設定ファイルに 2 つの項目を足す。`thumb.single_stroke`（親指キーの単独打鍵を届けるか。既定 `true`）と、
`judge.unlimited`（判定時間を過ぎても同時打鍵とみなす方式。`"off"`・`"thumb_first"`・`"char_first"`・`"both"`。既定 `"off"`）である。
変わるのはエンジン（`morote-core` の `config` と `judge`）だけで、常駐部・レイアウト DLL・アイコン版は変えない。
判定時間そのものは無限にせず、判定時間のうちは NICOLA の規則で判定し、その後の扱いだけを方式で変える（spec.md の Assumptions）。

## Technical Context

**Language/Version**: Rust（stable、edition 2024。001 と同じ）

**Primary Dependencies**: 001 と同じ。新しいクレートは足さない

**Storage**: 001 の設定ファイルに省略できる項目を 2 つ足す。`version` は 1 のまま

**Testing**: `cargo test`。判定は 001 と同じ表形式のテスト（`tests/judge_table.rs` の書き方）、設定は `tests/config.rs`。Linux の CI でも動く

**Target Platform**: Windows 11（x64）

**Performance Goals**: 001 の SC-002 を変えない。連続シフトの文字キーは押した時点で確定する（待ちなし）

**Constraints**: キー処理の経路でメモリ確保を増やさない（押下中のキーの表 `held` を探すだけ）

**Scale/Scope**: 設定 2 項目、判定の規則 3 つ（単独打鍵を届けない、連続シフト、文字キーが先の無期限）

## Constitution Check

| 原則 | 確認内容 | 結果 |
|---|---|---|
| I. 入力を失わない | 単独打鍵を届けない親指キーは、押下も解放も届けない（対のまま）。素通しで届けた親指キーの押下には必ず解放を届ける。乱数の打鍵列のテスト（001 の `every_output_press_is_released`）をすべての設定で回す | 適合 |
| II. 純粋なエンジン | 変更はエンジンの中だけで、時刻は今までどおり入力として受け取る。「期限なし」は `next_deadline` が `None` を返すだけで、時計を読まない | 適合 |
| III. テストファースト | 設定の解析と判定の表形式テストを先に書き、失敗を確かめてから実装する | 適合（tasks で順序を守る） |
| IV. 設定ファイルが唯一の真実 | 方式は設定ファイルだけで選ぶ。既存の項目の意味は変えず、`version` も上げない（001 の contracts/config-file.md の方針） | 適合 |
| V. 低遅延・軽量 | 連続シフトは押した時点で確定する。文字キーが先の無期限は、利用者が選んだときだけ確定を離すまで遅らせる（spec の Clarifications） | 適合 |
| VI. 小さく始める | 単独打鍵を届ける設定での連続シフト、判定時間を無限の値にする設定は作らない | 適合 |
| VII. SOLID・DRY・YAGNI | 方式の分岐は `Judge` の 3 か所（親指キーの単独打鍵の確定、文字キーの判定の始め方、文字キーの期限）に閉じる。設定の既定値は `Config::default` と `DEFAULT_CONFIG_TOML` の 2 か所で、一致をテストで確かめる（001 と同じ） | 適合 |
| VIII. 日本語 | ドキュメント・コメントは日本語、識別子は英語 | 適合 |

違反はなく、Complexity Tracking に記録するものはない。

## 設計

### 設定（001 の data-model.md §7、contracts/config-file.md に追記する）

| 項目 | 型 | 既定値 | 検証 |
|---|---|---|---|
| `thumb.single_stroke` | 真偽値 | `true` | — 。`false` で親指キーの単独打鍵を届けない（FR-001、FR-002） |
| `judge.unlimited` | 文字列 | `"off"` | `"off"`・`"thumb_first"`・`"char_first"`・`"both"` のどれか。`"thumb_first"`・`"both"` は `thumb.single_stroke = false` のときだけ（FR-003、FR-004） |

- 組み合わせの誤りは `judge.unlimited` の位置を指して報告する。
- エンジンの `JudgeConfig` に `thumb_single_stroke: bool` と `unlimited: Unlimited`（`Off`・`ThumbFirst`・`CharFirst`・`Both`）を足す。

### 判定（001 の data-model.md §5 の表に足す規則）

001 の遷移表はそのまま使い、次の 3 点だけを変える。

1. **単独打鍵を届けない**（`thumb_single_stroke = false`）: 「M を単独打鍵（`Pass`）として確定する」すべての箇所（期限、M を離す、別の親指キー、3 打鍵の振り分け、修飾キーなどによる確定）で、
   `Pass` を出さず、M を `consumed`（解放を届けない、リピートを無視する）にする。判定の記録（`Decision`、判定 = 単独打鍵）は残す。
   修飾キーを押しているときに押した親指キーは、001 のとおり `Passed`（素通し）にする。
2. **連続シフト**（`unlimited` が `ThumbFirst` か `Both`）: 文字キー C の判定を始めるとき（001 の表で「C 待ち」へ移る箇所すべて）、
   `consumed` の親指キーを押していれば、C を「C 待ち」にせず、その親指キーの面ですぐ確定する（規則 = 連続シフト、相手 = その親指キー）。
   `consumed` の親指キーが 2 つあれば、後から押したほう（`held` で後ろにあるほう）にする。
   `consumed` になるのは、同時打鍵に使った親指キーと、単独打鍵を届けない設定で単独打鍵と判定した親指キーである。
   したがって、親指キーを押してから判定時間を過ぎると、親指キーは（何も届けずに）`consumed` になり、その後の文字キーはすべて連続シフトになる。
3. **文字キーが先の無期限**（`unlimited` が `CharFirst` か `Both`）: 「C 待ち」の期限をなくす（`next_deadline` は `None`）。
   「C 待ち」で親指キー M を押したとき、t1 = M − C ≦ T なら 001 のとおり「C→M 待ち」へ。t1 > T なら C をすぐ M の面で確定し（規則 = 連続シフト）、M を `consumed` にする。
   「C 待ち」の文字キーのリピートは、001 のとおり無視する（リピートなし）。

- 判定の記録の規則（`Rule`）に `Continuous`（連続シフト）を足す（FR-008）。記録の型に物理キーを持たせない決まりは変えない。
- 設定の切替（`set_config`）は 001 のとおり、判定待ちを確定してから新しい方式にする。押下中のキーの状態は保つ。

## Project Structure

```text
specs/003-dedicated-thumb-shift/
├── spec.md
├── plan.md        # 本ファイル（data-model と contracts の変更もここに書き、001 の文書に追記する）
├── quickstart.md
└── tasks.md

crates/morote-core/src/config.rs   # 設定の項目、解析、既定の内容
crates/morote-core/src/judge.rs    # 判定の 3 つの規則
crates/morote-core/src/trace.rs    # Rule::Continuous
crates/morote-core/tests/config.rs
crates/morote-core/tests/judge_table.rs
crates/morote/src/logging.rs ほか   # Rule の表示があれば足す
docs/install.md                    # 設定の表と、IME で変換・無変換を割り当てる手順の例
```
