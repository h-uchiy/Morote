---

description: "キーボードフックの入出力の方式 の作業項目"
---

# Tasks: キーボードフックの入出力の方式

**Input**: `specs/004-keyboard-hook/` の設計文書（plan.md、spec.md、quickstart.md）

**Tests**: 憲章 原則 III（テストファースト）により、テストを実装より前に書き、実装前に失敗することを確かめる。

## Phase 1: Foundational

- [x] T001 crates/morote-core/tests/config.rs に `[input] method` の解析のテストを書く: 既定は `Interception`、`"hook"`、知らない値・型の誤り（位置付き）、知らない項目の誤り、`DEFAULT_CONFIG_TOML` と `Config::default` の一致
- [x] T002 crates/morote-core/src/config.rs に `InputSettings`・`InputMethod`、解析、既定の内容の説明を足して T001 を通す
- [x] T003 crates/morote/src/event_loop.rs を作り、interception.rs から `guarded`・`TimerResolution`・`MAX_WAIT_MS`・`timeout_ms`・`Wake` とそのテストを移す（振る舞いは変えない）

## Phase 2: User Story 1 - Interception なしで使う (P1)

- [x] T004 [US1] crates/morote/src/hook.rs に、純粋な関数のテストを書く: `KBDLLHOOKSTRUCT` の値から物理キー・押下/解放への変換（拡張キー、走査コード 0 と 0xFF 超は `None`）、`RawStroke` から `INPUT` への変換（走査コード指定・拡張・解放・印）、元のキー入力を通すかの判断（同じキー 1 つで待ちがないときだけ）
- [x] T005 [US1] hook.rs に T004 の関数を実装する
- [x] T006 [US1] hook.rs に `HookBackend`（フック、メッセージのループ、注入、停止・緊急脱出・エラーの手順）を実装する（plan.md「HookBackend」）
- [x] T007 [US1] crates/morote/src/resident.rs で、設定の `input.method` により方式を選ぶ。`Hook` では Interception を確かめない
- [x] T008 [US1] crates/morote/src/watcher.rs で、`input` が変わったら「起動し直すと反映される」とログに書く（FR-008）

## Phase 3: User Story 2 - 管理者として実行中のアプリでも使う (P1)

- [x] T009 [US2] resident.rs で、`Hook` かつ管理者でなければ警告をログに書き、`Prepared::notice` で案内を返す。crates/morote/src/tray/mod.rs で、アイコンを出した後に通知する（FR-007）

## Phase 4: Polish

- [x] T010 docs/install.md に、方式の選び方、キーボードフックの方式の設定、タスク スケジューラで管理者としてログオン時に起動する手順、Interception のドライバの削除、方式ごとの制約を書く（FR-009）
- [x] T011 specs/001-nicola-mvp/contracts/config-file.md、data-model.md §7、docs/handoff.md を更新する
- [x] T012 `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` を通す
- [ ] T013 quickstart.md のシナリオを実機で確かめ、checklists/manual-results.md に記録する（利用者）
