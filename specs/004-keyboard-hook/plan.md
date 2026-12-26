# Implementation Plan: キーボードフックの入出力の方式

**Branch**: `004-keyboard-hook` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

入出力の方式（`InputBackend`。001 の research.md R-14）に、低水準キーボードフック（`WH_KEYBOARD_LL`）と `SendInput` による実装 `HookBackend` を足す。
設定ファイルの `input.method`（既定 `"hook"`。2026-12-27 に `"interception"` から改めた。spec.md の Clarifications）で選ぶ。判定エンジン・独自のキーボードレイアウト・アイコン版の画面は変えない。

## Technical Context

**Language/Version**: Rust（stable、edition 2024。001 と同じ）

**Primary Dependencies**: 001 と同じ（`windows-sys` の既存の機能 `Win32_UI_WindowsAndMessaging`・`Win32_UI_Input_KeyboardAndMouse` で足りる）。新しいクレートは足さない

**Storage**: 001 の設定ファイルに省略できる表 `[input]` を足す。`version` は 1 のまま

**Testing**: `cargo test`。設定の解析は `morote-core` の `tests/config.rs`（Linux の CI でも動く）。フックの構造体と `INPUT` の変換、元のキー入力を通すかの判断は、`morote` の単体テスト（Windows）。フックそのものは実機の確認（quickstart.md）

**Target Platform**: Windows 11（x64）

**Constraints**: フックの処理は判定エンジンの 1 回分と注入（`SendInput`）だけにし、待ち・ファイルの入出力・メモリ確保を入れない（バッファは使い回す。憲章 原則 V）

## Constitution Check

- **原則 I（安全）**: 停止・緊急脱出・エラーのときは、押したままのキーを解放してからフックを外す（Interception の方式と同じ手順を共有する）。フックが外れれば、キー入力は OS に通常どおり届く。
  プロセスが落ちても、Windows がフックを外す。
- **原則 II（エンジンの純粋さ）**: エンジンは変えない。方式の型（`KBDLLHOOKSTRUCT`、`INPUT`）は `HookBackend` の外に出さない。
- **原則 III（テストファースト）**: 設定の解析と、変換・判断の純粋な関数のテストを先に書く。
- **技術的制約（v2.1.0）**: 方式は `InputBackend` の実装として差し替える。文字への変換は独自のキーボードレイアウトに任せ、入力モードを判定しない。どの方式に対応し、どれを既定にするかは、この仕様で定める（キーボードフックが既定。2026-12-27 に改めた）。

## 設計

### 設定

- `Config.input: InputSettings { method: InputMethod }`、`enum InputMethod { Interception, Hook }`（既定 `Interception`）。
- `[input] method` は `"interception"` か `"hook"`。ほかの値は位置付きの誤り。`DEFAULT_CONFIG_TOML` に説明付きで書く。
- 監視のスレッドは、新しい設定の `input` が前と違えば「起動し直すと反映される」とログに書く（FR-008）。エンジンは `input` を使わない。

### 共通のループの部品（`crates/morote/src/event_loop.rs`）

Interception の方式にあった、方式に依存しない部品を移す: `guarded`（エンジンのパニックの扱い）、`TimerResolution`（`timeBeginPeriod(1)`）、
`MAX_WAIT_MS`・`timeout_ms`、`Wake`（設定・要求の処理と状態の知らせ）。

### `HookBackend`（`crates/morote/src/hook.rs`）

- `run` を呼んだスレッドでフックを付け、`MsgWaitForMultipleObjectsEx`（期限か上限 200 ms まで）と `PeekMessageW` でメッセージを回す。フックはメッセージを取り出す間に呼ばれる。
- フックとループが共有する状態（セッションへのポインタ、エンジンの出力、注入を待つストローク、緊急脱出の印）は、スレッドローカルのポインタで渡す。
  使う間はポインタを抜いておき、入れ子で呼ばれたら（使っている最中にフックが呼ばれたら）変換せずに通す。
- フック: 注入されたキー入力と、走査コードで表せないキー入力（`scanCode` が 0 か 0xFF より大きい）は通す。それ以外は `KeyEvent`（`scanCode`、`LLKHF_EXTENDED`、`LLKHF_UP`、時刻は受け取った時点）にしてエンジンに渡す。
  出力が「同じキー入力 1 つ」で、注入を待つストロークがなければ元を通す。そうでなければ元を止め（1 を返す）、出力をフックの中で注入する
  （`SendInput` を 1 回。`KEYEVENTF_SCANCODE`、拡張キーは `KEYEVENTF_EXTENDEDKEY`、解放は `KEYEVENTF_KEYUP`、`dwExtraInfo` に印）。
  フックの中で `SendInput` を呼ぶのは、PowerToys の Keyboard Manager と同じやり方で、注入したキー入力は後で `LLKHF_INJECTED` 付きでフックに戻る。
- ループ: 期限・要求・停止の処理は Interception の方式と同じで、出力は同じく注入する。緊急脱出の印が立っていれば、注入を済ませて戻る。
- フックは `Drop` で外す。

### 起動（`resident::prepare`）

- 設定の `input.method` で方式を選ぶ。`Hook` では Interception の DLL とドライバを確かめない。独自のレイアウトは、どちらでも確かめる。
- `Prepared.backend` は `Box<dyn InputBackend + Send>`。
- `Hook` で管理者として動いていなければ、ログに警告を書き、`Prepared::notice` で案内を返す。アイコン版はアイコンを出した後に通知する（FR-007）。

## Project Structure

```text
crates/morote-core/src/config.rs        # InputSettings・InputMethod、[input] の解析
crates/morote-core/tests/config.rs      # [input] のテスト
crates/morote/src/event_loop.rs         # 新規: 方式に依存しないループの部品（interception.rs から移す）
crates/morote/src/hook.rs               # 新規: HookBackend
crates/morote/src/interception.rs       # 共通の部品を event_loop.rs から使う
crates/morote/src/resident.rs           # 方式の選択、管理者でないときの案内
crates/morote/src/watcher.rs            # 方式の変更のログ
crates/morote/src/tray/mod.rs           # 起動時の案内の通知
docs/install.md、specs/001-nicola-mvp/contracts/config-file.md、docs/handoff.md
```
