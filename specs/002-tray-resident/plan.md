# Implementation Plan: 通知領域のアイコンで常駐する

**Branch**: `002-tray-resident` | **Date**: 2026-12-21 | **Spec**: [spec.md](./spec.md)

## Summary

コンソールを持たない実行ファイル `morotew.exe` を足し、通知領域のアイコンで常駐できるようにする。
CLI の `morote.exe` はそのまま残し、2 つは同じライブラリ（判定、設定、ログ、Interception の処理、起動時の確認）を使う（research.md R-01）。
アイコン・メニュー・通知は Win32 API で直接作る（R-02）。画面のスレッドと変換のスレッドを分け、要求はチャネル、状態の変化はウィンドウのメッセージで伝える（R-03）。
メニューの操作をキー入力なしで反映するため、変換のループの待ち時間に上限 200 ms を置く（R-04。001 の R-07 を改める）。
二重起動は `Global\` の名前付きミューテックスで防ぎ、CLI では終了コード 6 で終わる（R-05）。

## Technical Context

**Language/Version**: Rust（stable、edition 2024。001 と同じ `rust-toolchain.toml`）

**Primary Dependencies**: 001 と同じ（`windows-sys`、`tracing` 系、`notify`、`clap`）。`windows-sys` に使う機能（`Win32_UI_Shell`、`Win32_UI_WindowsAndMessaging`、`Win32_Graphics_Gdi` など）を足す。新しいクレートは足さない

**Storage**: 001 と同じ設定ファイル・ログ。新しい保存先はない

**Testing**: `cargo test`。エンジンの `Session::toggle` は Linux でもテストする。アイコンの画素を描く関数、要求と観察者を通したループの振る舞いは Windows のテストで確かめる。画面は quickstart の手動の手順で確かめる

**Target Platform**: Windows 11（x64）

**Project Type**: デスクトップの常駐ソフト（CLI + 通知領域のアイコン）

**Performance Goals**: 状態の表示の変化は 1 秒以内（SC-003）。001 の遅延の目標（SC-002）を変えない

**Constraints**: アイドル時の CPU 使用率は平均 0.1% 未満（SC-008）。観察者の呼び出しは待たない（憲章 原則 V）

**Scale/Scope**: アイコン 1 つ、メニュー 4 項目、通知 2 種類、起動の失敗 4 種類

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| 原則 | 確認内容 | 結果 |
|---|---|---|
| I. 入力を失わない | メニューの「終了」、Windows の終了・サインアウト、画面のスレッドのパニックのどれでも、変換のスレッドが送ったキーを解放してから終わる（R-11、R-13）。起動の失敗のメッセージを出している間はキー入力を受け取らない。二重起動で 2 つがキー入力を奪い合うことを防ぐ（R-05）。緊急脱出はそのまま | 適合 |
| II. 純粋なエンジン | エンジンに足すのは `Session::toggle` だけで、OS に依存しない。Linux でテストする | 適合 |
| III. テストファースト | `Session::toggle`、二重起動の判定、アイコンの画素、要求・観察者を通したループを、実装より前にテストとして書く | 適合（tasks で順序を守る） |
| IV. 設定ファイルが唯一の真実 | アイコンのメニューは、切替のキー操作と同じ実行中の操作だけで、設定を変えない。設定の変更は今までどおり設定ファイルで行う（「設定ファイルを開く」はその入口）。常駐部は GUI（設定の編集画面）なしで完結する。アイコンは常駐部の一部で、別の GUI との通信経路を作らない | 適合 |
| V. 低遅延・軽量 | 観察者は `PostMessageW` だけで待たない。待ち時間の上限 200 ms で起きる処理は要求の確認だけで、ビジーループではない（R-04） | 適合（SC-008 を実測する） |
| VI. 小さく始める | 設定の編集画面、自動起動の登録、先に動いている側の操作、`morotew.exe` の引数、実行ファイルのアイコンのリソースは作らない | 適合 |
| VII. SOLID・DRY・YAGNI | 起動の確認と案内の文言は準備（`prepare`）の 1 か所に置き、出し方だけを 2 つの入口で変える（R-08）。切替の処理は `Session::toggle` の 1 か所（R-09）。状態の知らせは `StateObserver` トレイトで、変換のループは画面を知らない（依存性逆転） | 適合 |
| VIII. 日本語 | ドキュメント・コメントは日本語、識別子は英語 | 適合 |
| 技術的制約: Interception | `interception.dll` の API だけを使う。待ちを外から起こすために自前でドライバと通信することはしない（R-04） | 適合 |
| 技術的制約: GUI は WinUI 3 | 憲章の GUI は「設定ファイルを編集する独立したアプリ」で、本フィーチャーのアイコンはそれに当たらない（常駐部の状態の表示と実行中の操作）。WinUI 3 の GUI は今後のフィーチャーとして残す | 適合 |

**Post-design re-check（Phase 1 後）**: data-model と contracts でも上の判断は変わらない。違反はなく、Complexity Tracking に記録するものはない。

## Project Structure

### Documentation (this feature)

```text
specs/002-tray-resident/
├── plan.md              # 本ファイル
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── tray.md          # アイコン版の振る舞い
│   └── cli-changes.md   # CLI の契約（001）の変更
└── tasks.md             # /speckit-tasks で作る
```

### Source Code (repository root)

```text
crates/
├── morote-core/
│   └── src/session.rs        # Session::toggle を足す（R-09）
└── morote/
    ├── Cargo.toml            # windows-sys の機能を足す。[[bin]] に morotew を足す
    └── src/
        ├── lib.rs            # 新規。共通の処理のモジュールを公開する（R-01）
        ├── main.rs           # morote.exe（CLI）。lib を使うように改める
        ├── bin/morotew.rs    # 新規。morotew.exe（windows_subsystem = "windows"）
        ├── backend.rs        # RunContext に commands・observer を足す（R-03）
        ├── interception.rs   # 待ち時間の上限、要求の処理、観察者の呼び出し（R-03、R-04）
        ├── resident.rs       # prepare / convert に分ける。StartupError（R-08）
        ├── instance.rs       # 新規。二重起動の防止（R-05）
        ├── logging.rs        # 標準エラー出力を使わない設定を足す（R-12）
        ├── watcher.rs        # 設定の誤りを呼び出し側に知らせる口を足す（R-03）
        └── tray/             # 新規。アイコン版の画面（R-02、R-06、R-07、R-10、R-11、R-13）
            ├── mod.rs        # ウィンドウ、メッセージループ、メニュー、通知
            └── icon.rs       # 状態ごとのアイコンの画素を描く（Windows に依存しない部分）
docs/install.md               # アイコン版の使い方と自動起動の手順（FR-025）
.github/workflows/release.yml # zip に morotew.exe を入れる
```

**Structure Decision**: 001 の構成のまま、`crates/morote` をライブラリ + 2 つの実行ファイルにする。新しいクレートは作らない（R-01）。
アイコンの画素を描く部分は Windows に依存しないが、使うのはアイコン版だけなので `crates/morote` に置く（`morote-core` はエンジンの責務に限る）。

## 001 の文書への影響

- 001 の research.md R-07: 待ち時間に上限 200 ms を置くことにした（本フィーチャーの R-04）。
- 001 の contracts/cli.md: 実行ファイルが 2 つになること、二重起動の確認、終了コード 6（contracts/cli-changes.md）。
- docs/install.md: アイコン版の使い方。ログオン時の自動起動の手順を `morotew.exe` に改める。

## Complexity Tracking

違反はない。
