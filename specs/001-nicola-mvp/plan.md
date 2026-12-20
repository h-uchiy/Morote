# Implementation Plan: NICOLA 親指シフト MVP

**Branch**: `main`（feature directory: `specs/001-nicola-mvp`） | **Date**: 2026-12-18 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/001-nicola-mvp/spec.md`

## Summary

Windows 11 で、NICOLA 配列の親指シフト入力を提供する。方式は親指の友 Mk-2 と同じ 2 層構成である。

- Rust の常駐部が Interception で全キーボードの入力を横取りし、NICOLA 規格書 本文 5 に従って同時打鍵を判定する。
- 判定結果（物理キー + 面）を「面を表す仮想修飾キー + 元の文字キー」のキーイベント列に符号化して、OS に送る。
- OS に導入した独自のキーボードレイアウト DLL（C、配列表から生成）が、かなロック状態に従って文字にする。

常駐部は入力モードを一切見ないので、モードずれが原理的に起きない。
濁音・半濁音で未確定文字列が確定する Mk-2 の問題は、濁点キーの VK の選び方で避ける（[research.md R-03](./research.md#r-03-濁音半濁音で未確定文字列を確定させない方法fr-014sc-010)）。
Interception は古いクロス署名のドライバで、Windows の新しい署名の方針のもとで導入できなくなるおそれがある（[research.md R-06](./research.md#r-06-interception-との連携)）。
そのため、入出力の方式を差し替えられる設計にする。OS に依存しない処理はエンジンの `Session` にまとめ、Interception 版はその入出力の方式の 1 つとして作る（[research.md R-14](./research.md#r-14-入出力の方式を差し替えられる設計開放閉鎖の原則)）。
方式の前提のうち実機でしか確かめられないものは、実装の最初の段階で検証（spike）する（[research.md R-12](./research.md#r-12-実機検証spikeの計画)）。

## Technical Context

**Language/Version**: Rust stable（edition 2024）。レイアウト DLL は C（MSVC、Windows SDK の `kbd.h`）

**Primary Dependencies**: Interception（`interception.dll`、実行時に読み込む）、`windows-sys`、`serde`、`toml`、`notify`、`tracing` 系、`clap`、`thiserror`、`anyhow`（[research.md R-13](./research.md#r-13-技術選定のまとめ)）

**Storage**: ファイルのみ。設定 `%APPDATA%\Morote\config.toml`、ログ `%LOCALAPPDATA%\Morote\logs\`、
レジストリ（`i8042prt\Parameters` の `LayerDriver JPN`、元の値の保存先 `HKLM\SOFTWARE\Morote`）

**Testing**: `cargo test`。エンジンは Linux でも動く表形式テスト。レイアウト DLL は Windows のみの結合テストで配列表と照合する。
Interception 連携とアプリでの入力は [quickstart.md](./quickstart.md) の手動の手順で確かめる

**Target Platform**: Windows 11 x64、Microsoft IME（かな入力）、JIS 配列キーボード

**Project Type**: デスクトップの常駐プログラム（コマンドライン、GUI なし）＋ キーボードレイアウト DLL

**Performance Goals**: 単独打鍵の確定は判定時間 + 5 ms 以内。同時打鍵の確定は、判定に必要な打鍵がそろうか期限が来てから 5 ms 以内（SC-002）。
設定の反映は 1 秒以内（SC-003）

**Constraints**: アイドル時の CPU 使用率は平均 0.1% 未満（SC-007）。入力を失わない・押されたままのキーを残さない（憲章 原則 I）。
打鍵内容と、どの物理キーかを特定できる情報をログに残さない。詳細レベルのログでも同じ（FR-026、SC-011）

**Scale/Scope**: 利用者 1 人の PC で常駐する。配列は NICOLA 固定（文字キー 48 × 3 面）

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| 原則 | 確認内容 | 結果 |
|---|---|---|
| I. 入力を失わない | 緊急脱出のキー操作を固定し、設定に依存させない（R-11）。送った押下のうち解放していないものを `Session` が記録し、終了・素通しへの移行時に解放する（data-model §8）。これらは入出力の方式によらず共通で、Linux の自動テストで確かめる。仮想修飾キーは押下の直後に解放する（R-02）。強制終了しても Interception のフィルタが外れる | 適合 |
| II. 純粋なエンジン | 判定・符号化・配列表・設定の解析を `morote-core` に置く。OS・ファイル I/O・時刻の取得・ログの出力先に依存させない（状態遷移の記録はエンジンが定義するトレイトに渡す。R-10）。時刻は `KeyEvent.time` と `on_timer(now)` で渡す（contracts/engine-api.md）。Linux の CI でテストする | 適合 |
| III. テストファースト | 判定を表形式テストで先に書く。配列表は全キー × 全面をテストする（SC-001）。詳細ログにキーの識別情報が出ないことも自動テストで確かめる（SC-011）。タスクではテストを実装より前に置く | 適合（tasks で順序を守る） |
| IV. 設定ファイルが唯一の真実 | 利用者が変えられる振る舞いは `config.toml` だけで決まる（contracts/config-file.md）。常駐部は GUI なしで完結する | 適合 |
| V. 低遅延・軽量 | 期限までだけ待ち、期限がなければ無限に待つ（R-07）。出力バッファを再利用する。ログは別スレッドで書く（R-10） | 適合（S7 で遅延を実測する） |
| VI. 小さく始める | 配列表の形式は面の数・親指キーの数を固定しない（contracts/layout-definition.md）。MVP に要らない機能（連続シフト、零遅延、配列の編集）は作らない | 適合 |
| VII. SOLID・DRY・YAGNI | 依存の向きは `morote` → `morote-core` の一方向。入出力の方式は `InputBackend` の実装として足せる（開放閉鎖の原則。R-14。仕様が予定する拡張であり、YAGNI との衝突の判断は「Structure Decision」の前に記す）。MVP で作るのは Interception 版だけで、方式を選ぶ設定は置かない（YAGNI）。配列表・JIS 配列表・符号化の値・既定の設定は 1 か所にだけ定義し、DLL・テスト・文書はそこから作る。Interception のバインディングは必要な 7 関数だけを手で書く | 適合 |
| VIII. 日本語 | ドキュメント・コメントは日本語、識別子は英語 | 適合 |
| 技術的制約: ライセンス | `interception.dll` は実行時に読み込む動的リンクで、同梱時に LGPL-3.0 の本文とソースの入手先を添える。Mk-2 のソースは流用しない（レイアウト DLL は `kbd.h` と Microsoft のサンプルを参考に自前で書く） | 適合 |
| 技術的制約: 常駐部は Rust | 常駐部とエンジンは Rust。レイアウト DLL は常駐部ではなく、OS が読み込むデータの DLL なので C で書く（R-04） | 適合 |

**Post-design re-check（Phase 1 後）**: data-model と contracts でも上の判断は変わらない。違反はなく、Complexity Tracking に記録するものはない。

## 仕様の修正（2026-12-19 に反映済み）

計画の中で見つかった仕様の不整合と不足は、利用者の確認を得て spec.md（Clarifications Session 2026-12-19）に反映した。

1. **SC-002**: 3 打鍵の振り分け（FR-004）と逐次打鍵の識別（FR-005）のために 2 打鍵目の後も最大 t1 待つ必要があるため（R-08）、
   「判定に必要な打鍵がそろうか期限が来てから 5 ミリ秒以内（2 打鍵目の押下から最大で判定時間 + 5 ミリ秒）」に改めた。
2. **Shift キー**: Ctrl・Alt・Windows キーと同じく、押している間は変換しない（FR-008）。
3. **詳細ログ**: 誤判定や暴走の調査のため、判定エンジンの状態遷移を詳細レベルのログに記録する。
   どの物理キーかは記録せず、キーの種類だけを記録する（FR-026、SC-011、R-10）。

## Project Structure

### Documentation (this feature)

```text
specs/001-nicola-mvp/
├── spec.md
├── plan.md              # このファイル
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/           # Phase 1
│   ├── config-file.md       # 設定ファイル（利用者・GUI 向け）
│   ├── cli.md               # コマンドライン（利用者・インストーラー向け）
│   ├── kbd-encoding.md      # 常駐部 ↔ レイアウト DLL
│   ├── layout-definition.md # 配列表の定義形式
│   └── engine-api.md        # エンジンの公開 API
├── checklists/
│   └── requirements.md
└── tasks.md             # Phase 2（/speckit-tasks で作る）
```

### Source Code (repository root)

```text
Cargo.toml                    # ワークスペース
crates/
├── morote-core/              # 純粋なエンジン。OS に依存しない（Linux でビルド・テストできる）
│   ├── src/
│   │   ├── lib.rs
│   │   ├── key.rs            # 物理キーと名前・スキャンコードの対応表
│   │   ├── jis.rs            # JIS 配列（英数・かな）の表
│   │   ├── layout.rs         # 配列表の型と読み込み（layouts/nicola.toml）
│   │   ├── judge.rs          # 同時打鍵の判定（状態機械）
│   │   ├── encoding.rs       # 仮想修飾キー・濁点キーの値と、出力 → ストローク列の変換
│   │   ├── config.rs         # 設定ファイルの解析・検証・既定値
│   │   ├── trace.rs          # 判定の状態遷移の記録（キーの種類だけを持つ型とトレイト）
│   │   ├── chord.rs          # 切替・緊急脱出のキー操作の検出
│   │   ├── injected.rs       # 送った押下の記録と一括解放
│   │   └── session.rs        # 入出力の方式によらない処理のまとめ（状態 Active / Bypassed / Failsafe）
│   └── tests/
│       ├── judge_table.rs    # 判定の表形式テスト
│       ├── layout.rs         # 配列表の全キー × 全面（SC-001）
│       ├── encoding.rs
│       ├── session.rs        # 切替・緊急脱出・一括解放・設定の切替
│       ├── config.rs
│       └── trace_privacy.rs  # 全キーを打鍵した記録にキーの識別情報が出ないこと（SC-011）
└── morote/                   # 常駐部（Windows 専用の実行ファイル）
    ├── src/
    │   ├── main.rs           # コマンドライン（run / layout install / layout uninstall）
    │   ├── resident.rs       # 起動・終了の手順（設定の読み込み、入出力の方式の選択、Ctrl+C とパニックの処理）
    │   ├── backend.rs        # 入出力の方式のトレイト InputBackend
    │   ├── interception.rs   # Interception 版の InputBackend（interception.dll の実行時読み込み、FFI、メインループ）
    │   ├── watcher.rs        # 設定ファイルの監視と再読み込み
    │   ├── layout_install.rs # レイアウト DLL の導入・削除・検出
    │   └── logging.rs        # ログの出力先。詳細レベルでは trace の記録を書き出す
    └── tests/
        └── kbd_dll.rs        # ビルドした DLL を配列表と照合する（Windows のみ）
kbd/                          # キーボードレイアウト DLL（C）
├── kbdmorote.c               # 骨格（KbdLayerDescriptor など。手書き）
├── kbdmorote.def
├── kbdmorote.rc
└── generated/                # xtask gen-kbd が生成する（git 管理しない）
layouts/
└── nicola.toml               # 配列表の唯一の定義
xtask/                        # cargo xtask gen-kbd / build-kbd
docs/
├── handoff.md
└── substitutes.md            # 代替文字の一覧（gen-kbd が生成し、CI で一致を確かめる）
.github/workflows/ci.yml      # Linux: core のテスト・fmt・clippy／Windows: 全体のビルド・clippy
```

**原則の衝突の判断（憲章 原則 VII）**: `InputBackend` トレイトは MVP では実装が 1 つ（Interception 版）しかなく、
YAGNI の観点では拡張点を先に作っていることになる。しかし、仕様（spec.md の Assumptions、Clarifications Session 2026-12-20）は
Interception を使わない入出力の方式を将来のフィーチャーとして予定しており、原則 VI の「仕様で予定が明記された将来の拡張」に当たる。
トレイトは「ループ全体を動かす」1 つの操作だけに絞り、方式を選ぶ設定は置かない（未使用のコードを先回りして書かない）。
`Session` をエンジンに置くことは、この拡張とは別に、原則 II・III（切替・緊急脱出・一括解放を Linux でテストする）だけで正当化できる。

**Structure Decision**: Rust のワークスペースに 2 つのクレートを置く。
`morote-core` が純粋なエンジン、`morote` が Windows 専用の常駐部で、依存は常駐部 → エンジンの一方向である（原則 II、VII）。
入出力の方式によらない処理（キー操作の検出、判定、符号化、送った押下の記録、状態）はエンジンの `Session` に置く。
常駐部は `InputBackend` の実装（MVP は Interception 版）と、起動・設定・ログ・導入の処理だけを持つ（R-14）。
将来のキーフック型や自前のドライバは、`InputBackend` の実装を足して対応する（R-15）。
レイアウト DLL は OS が読み込む C の DLL として `kbd/` に分ける。
配列表は `layouts/nicola.toml` に 1 つだけ置き、エンジン・DLL・文書はそこから作る（原則 VII DRY、FR-016）。
クレートをこれ以上分けないのは YAGNI のためである。配列表と設定の解析は、エンジンの中のモジュールとして責務を分ける。

## 実装の順序（tasks への申し送り）

1. **実機検証（spike）**: research.md R-12 の S1〜S9。結果を research.md に追記し、`contracts/kbd-encoding.md` の暫定値を確定する。
   S1・S2・S5 のいずれかが不合格なら、方式（R-02・R-03・R-05）を見直してから先に進む。S8 が不合格なら R-15 の優先度を上げる。
2. **エンジン**: 判定の表形式テスト → 判定の実装 → 配列表・符号化 → セッション（切替・緊急脱出・一括解放）→ 設定の解析（US1・US2・US4 の中核）。
3. **レイアウト DLL**: 生成・ビルド・結合テスト（US1、US3、SC-009）。
4. **常駐部**: `InputBackend` と Interception 版 → 起動・終了の手順（US2）→ 設定の監視（US4）→ ログ・未導入の検出（US5）→ 導入・削除のコマンド。
5. **手動検証**: quickstart.md の全シナリオ。

## Complexity Tracking

憲章からの逸脱はないため、記録するものはない。
