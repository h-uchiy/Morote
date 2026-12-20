---

description: "通知領域のアイコンで常駐する の作業項目"
---

# Tasks: 通知領域のアイコンで常駐する

**Input**: `specs/002-tray-resident/` の設計文書（plan.md、spec.md、research.md、data-model.md、contracts/、quickstart.md）

**Prerequisites**: plan.md、spec.md、research.md、data-model.md、contracts/

**Tests**: 憲章 原則 III（テストファースト）により、テストを含める。テストは実装より前に書き、実装前に失敗することを確かめる。
画面（アイコン、メニュー、通知、メッセージボックス）は quickstart.md の手動の手順で確かめる。

**Organization**: ユーザーストーリーごとに分ける。Foundational で、2 つの実行ファイルに共通の土台（ライブラリ化、切替の要求、状態の観察者、待ち時間の上限、二重起動の防止、起動の手順の分割）を作る。

## Format: `[ID] [P?] [Story] Description`

- **[P]**: 並行して進められる（別のファイルで、未完了の作業項目に依存しない）
- **[Story]**: どのユーザーストーリーの作業項目か（US1〜US5）
- データの定義は `data-model.md §番号` の形で参照し、ここには書き写さない

## Path Conventions

plan.md の「Source Code」のとおり。エンジンは `crates/morote-core/`、常駐部（2 つの実行ファイルと共通のライブラリ）は `crates/morote/`。

---

## Phase 1: Setup（共通の準備）

- [ ] T001 crates/morote をライブラリと実行ファイルに分ける（research.md R-01）: crates/morote/src/lib.rs を作り、backend・interception・layout_install・logging・resident・watcher のモジュールをそこへ移して公開する。crates/morote/src/main.rs は CLI の入口だけにし、ライブラリを使う。振る舞いは変えず、`cargo test --workspace` と `cargo clippy --workspace --all-targets -- -D warnings` が通ること
- [ ] T002 crates/morote/Cargo.toml に実行ファイル `morotew`（crates/morote/src/bin/morotew.rs。`#![windows_subsystem = "windows"]`、今は起動してすぐ終わるだけ）を足し、windows-sys の機能 `Win32_UI_Shell`・`Win32_UI_WindowsAndMessaging`・`Win32_Graphics_Gdi`・`Win32_UI_HiDpi` を足す（T001 に依存）
- [ ] T003 [P] .github/workflows/release.yml の zip に target/release/morotew.exe を入れ、docs/versioning.md の「zip の中身」を直す

---

## Phase 2: Foundational（共通の土台）

**⚠️ CRITICAL**: このフェーズが終わるまで、ユーザーストーリーの作業に入らない

- [ ] T004 [P] crates/morote-core/tests/session.rs に `Session::toggle` のテストを書く（data-model.md §1）: `Active` で判定待ちのキーが確定してから送ったキーが解放されて `Bypassed` になること、`Bypassed` から `Active` に戻ること、`Failsafe` では何もしないこと、切替のキー操作と同じストロークになること
- [ ] T005 crates/morote-core/src/session.rs に `Session::toggle` を作り、切替のキー操作（`Chord::Toggle`）もこれを呼ぶようにする（research.md R-09）。T004 を通す。specs/001-nicola-mvp/contracts/engine-api.md の `Session` に `toggle` を足す（T004 に依存）
- [ ] T006 crates/morote/src/backend.rs に、要求 `Command`（data-model.md §2）と観察者のトレイト `StateObserver`（data-model.md §3。契約をドキュメントコメントに書く）、CLI 用の何もしない実装を足し、`RunContext` に `commands` と `observer` を足す（research.md R-03）
- [ ] T007 crates/morote/src/interception.rs のテストに、起きたときの処理のテストを書く: `Command::Toggle` を受けると状態が切り替わって観察者が新しい状態で呼ばれること、状態が変わらないときは呼ばれないこと、ループの開始時に今の状態で呼ばれること。起きたときの処理（設定の反映、要求の処理、観察者の呼び出し）は、Interception に依存しない関数に切り出してテストする（T006 に依存）
- [ ] T008 crates/morote/src/interception.rs のループに、待ち時間の上限 200 ms（research.md R-04）、要求の処理、観察者の呼び出しを加える。T007 を通す（T007 に依存）
- [ ] T009 [P] crates/morote/src/instance.rs に二重起動の防止を作り、テストを先に書く（research.md R-05）: 名前付きのミューテックス `Global\Morote.Converter` を取る関数。取れたら持っている間ほかは取れないこと、手放した後は取れること、`ERROR_ACCESS_DENIED` も「すでに動いている」とみなすこと。テストでは名前を変えて、動いている Morote とぶつからないようにする
- [ ] T010 crates/morote/src/resident.rs の起動の手順を、準備（`prepare`）と変換（`convert`）に分ける（research.md R-08）: `prepare` はログの開始・設定の読み込み・二重起動の確認（T009）・Interception を開く・独自レイアウトの確認を行い、失敗したら `StartupError`（data-model.md §4）を返す。`convert` は設定の監視と `InputBackend::run` を行い、`StateObserver` と要求の受け口を受け取る。crates/morote/src/main.rs は `StartupError` を標準エラー出力とログに出して、data-model.md §4 の終了コード（すでに動いているときは 6）で終わる。`StartupError` の種類から終了コードへの対応をテストする。`layout install` / `uninstall` は二重起動の確認をしない（FR-023）ことも、テストで確かめる（T006、T009 に依存）
- [ ] T011 001 の文書を改める: specs/001-nicola-mvp/contracts/cli.md に specs/002-tray-resident/contracts/cli-changes.md の変更を反映し、specs/001-nicola-mvp/research.md R-07 に待ち時間の上限（本フィーチャーの research.md R-04）を書き足す。docs/install.md の「うまくいかないとき」に終了コード 6 を足す

**Checkpoint**: CLI 版が今までどおり動き（終了コード 6 を除く）、要求・観察者・二重起動の防止が使える状態

---

## Phase 3: User Story 1 - ターミナルなしで常駐する（Priority: P1）🎯 MVP

**Goal**: `morotew.exe` を起動すると、コンソールを開かずに通知領域にアイコンが出て、親指シフトで入力できる。「終了」と緊急脱出で終わる

**Independent Test**: quickstart.md のシナリオ 1、2、11、12、17

### Tests for User Story 1

- [ ] T012 [P] [US1] crates/morote/src/tray/icon.rs のテストを書く（data-model.md §5、research.md R-06）: 16・20・24・32 画素のそれぞれで、`Active` は中央が不透明、`Bypassed` は中央が透明で輪郭が不透明、`Failsafe` は三角の外の上の角が透明で中央に白い画素があること、3 つの画素の並びが互いに違うこと

### Implementation for User Story 1

- [ ] T013 [US1] crates/morote/src/tray/icon.rs に、状態と大きさから RGBA の画素を描く関数（Windows に依存しない）と、それを `CreateIconIndirect` でアイコンにする関数を作る。T012 を通す（T012 に依存）
- [ ] T014 [P] [US1] crates/morote/src/logging.rs に、標準エラー出力に書かないログの開始を足す（research.md R-12）
- [ ] T015 [US1] crates/morote/src/tray/mod.rs に画面のスレッドを作る（research.md R-02、R-03、R-13）: 隠したトップレベルのウィンドウ、メッセージループ、`Shell_NotifyIconW` によるアイコンの登録と削除（`NOTIFYICON_VERSION_4`）、`TaskbarCreated` での登録し直し（FR-008）、変換のスレッドの起動（`resident::convert`）、変換のスレッドが戻ったら知らせを受けてアイコンを消して終わること、画面の処理のパニックを捕まえて停止の印を立て、変換のスレッドを待ってから終わること。変換のスレッドがエラー（`ExitReason::Failed`）で戻ったときは、ログに書き、メッセージボックスで知らせてから、アイコンを消して終わる（FR-016a、contracts/tray.md の「終わり方」）。アイコンは画面の拡大率に合わせた大きさ（`GetSystemMetricsForDpi(SM_CXSMICON)`）で作り、`WM_DPICHANGED` などで拡大率が変わったら作り直す（research.md R-06）（T010、T013、T014 に依存）
- [ ] T016 [US1] crates/morote/src/bin/morotew.rs を入口にする: ログの開始（T014）→ `resident::prepare` → 失敗なら `StartupError` をメッセージボックスで出して終わる（contracts/tray.md の「起動」）→ 成功なら画面のスレッド（T015）を動かす（T015 に依存）
- [ ] T017 [US1] crates/morote/src/tray/mod.rs で Windows の終了・サインアウトを扱う（research.md R-11）: `WM_QUERYENDSESSION` に終われると答え、`WM_ENDSESSION` で停止の印を立てて、変換のスレッドが戻るのを最大 2 秒待つ（T015 に依存）
- [ ] T018 [US1] specs/002-tray-resident/quickstart.md のシナリオ 1、2、11、12、17 を実行し、specs/002-tray-resident/checklists/manual-results.md を作って記録する

**Checkpoint**: アイコン版だけで常駐でき、終了で入力が元に戻る

---

## Phase 4: User Story 2 - 状態を見て、メニューで操作する（Priority: P1）

**Goal**: アイコンの見た目と文字で 3 つの状態が分かり、メニューで停止・再開、設定ファイル・ログのフォルダを開く、終了ができる

**Independent Test**: quickstart.md のシナリオ 3〜6、8、15、21、22

- [ ] T019 [US2] crates/morote/src/tray/mod.rs に、アイコン版の `StateObserver`（`PostMessageW` だけを行う。data-model.md §3）と、そのメッセージを受けてアイコンとマウスを重ねたときの文字を変える処理を作る（data-model.md §5、FR-007）
- [ ] T020 [US2] crates/morote/src/tray/mod.rs に、右クリックとキーボードの操作（`WM_CONTEXTMENU`。FR-010）で開くメニューを作る（contracts/tray.md の「メニュー」、research.md R-10）: 状態に応じた「変換を止める / 変換を再開する」（`Failsafe` では選べない）と `Command::Toggle` の送信、「設定ファイルを開く」（なければ既定の内容で作る。001 の処理を使う。関連づけがなければメモ帳）、「ログのフォルダを開く」（なければ作る）、「終了」（停止の印を立てて終わる）。表示の前に `SetForegroundWindow` を呼ぶ（T019 に依存）
- [ ] T021 [US2] crates/morote/src/tray/mod.rs に、`Failsafe` になったときの通知（data-model.md §6、`NIF_INFO`）とログへの記録を作る。通知の文に打鍵の内容を含めない（FR-018）（T019 に依存）
- [ ] T022 [US2] quickstart.md のシナリオ 3〜6、8、15、21、22 と SC-004 の確認（quickstart.md の表の下）を実行し、specs/002-tray-resident/checklists/manual-results.md に記録する

**Checkpoint**: アイコンだけで状態が分かり、ふだんの操作がメニューでできる

---

## Phase 5: User Story 3 - 問題を知らせを見て直す（Priority: P2）

**Goal**: 起動の失敗はメッセージで、設定の誤りは通知で分かる

**Independent Test**: quickstart.md のシナリオ 7、13

- [ ] T023 [US3] crates/morote/src/watcher.rs に、設定の誤りを呼び出し側に知らせる口（誤りの文字列を受け取る関数）を足し、テスト（`sends_valid_configs_only` の隣）で、誤りのときだけ呼ばれることを確かめる。CLI 版は今までどおりログに書くだけにする
- [ ] T024 [US3] crates/morote/src/tray/mod.rs に、設定の誤りの通知（data-model.md §6）を作る。通知の文に打鍵の内容を含めない（FR-018）。監視のスレッドからは `PostMessageW` で画面のスレッドに渡す（research.md R-03）（T023 に依存）
- [ ] T025 [US3] quickstart.md のシナリオ 7、13 と、独自レイアウトが有効でないときの起動（001 の quickstart のシナリオ 13 と同じ手順を `morotew.exe` で）を実行し、specs/002-tray-resident/checklists/manual-results.md に記録する

**Checkpoint**: コンソールがなくても、起動の失敗と設定の誤りに気づける

---

## Phase 6: User Story 4 - 二重に動かさない（Priority: P2）

**Goal**: CLI 版とアイコン版を合わせて 1 つしか変換が動かない

**Independent Test**: quickstart.md のシナリオ 9、10、14、20

実装は Foundational の T009・T010 で済んでいる。ここでは実機で確かめる。

- [ ] T026 [US4] quickstart.md のシナリオ 9、10、14、20 を実行し、specs/002-tray-resident/checklists/manual-results.md に記録する

**Checkpoint**: 二重起動で入力が壊れない

---

## Phase 7: User Story 5 - ログオン時に自動で起動する（Priority: P3）

**Goal**: 文書の手順で、サインインのたびにアイコン版が起動する

**Independent Test**: quickstart.md のシナリオ 18

- [ ] T027 [P] [US5] docs/install.md に、アイコン版の使い方（起動、アイコンの見方、メニュー、通知）を書き、「ログオン時に自動で起動する」の手順を `morotew.exe` を使う形に改める（FR-025）。README.md の「使い方の概要」も直す
- [ ] T028 [US5] quickstart.md のシナリオ 18 を実行し、specs/002-tray-resident/checklists/manual-results.md に記録する（T027 に依存）

**Checkpoint**: 常駐を手で起動しなくてよい

---

## Phase 8: Polish & Cross-Cutting Concerns

- [ ] T029 quickstart.md のシナリオ 16（アイドル時の CPU 使用率、SC-008）と 19（001 の CLI のシナリオ、SC-007）を実行し、specs/002-tray-resident/checklists/manual-results.md に記録する
- [ ] T030 docs/handoff.md の「現在の状態」を更新し、`cargo xtask notices` で THIRD-PARTY-NOTICES.md が変わらないこと（新しいクレートを足していないこと）を確かめる

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup（Phase 1）**: 依存なし。T001 → T002 の順。T003 は並行してよい
- **Foundational（Phase 2）**: Setup の後。T004 → T005、T006 → T007 → T008、T009 は並行してよい。T010 は T006・T009 の後。T011 は T010 の後
- **US1（Phase 3）**: Foundational の後
- **US2（Phase 4）**: US1 の画面のスレッド（T015）の後
- **US3（Phase 5）**: T023 は Foundational の後ならいつでもよい。T024 は US1 の T015 の後
- **US4（Phase 6）**: US1 の後（アイコン版がないと確かめられない）
- **US5（Phase 7）**: US1 の後
- **Polish（Phase 8）**: すべてのストーリーの後

### User Story Dependencies

- **US1（P1）**: Foundational のみに依存
- **US2（P1）**: US1 の画面のスレッドを拡張する
- **US3（P2）**: 起動の失敗は US1 の入口（T016）で済む。設定の誤りの通知は US1 の画面のスレッドに依存
- **US4（P2）**: Foundational で実装済み。確かめるのに US1 が要る
- **US5（P3）**: US1 に依存（文書だけ）

### Within Each User Story

- テストを先に書き、失敗することを確かめてから実装する（憲章 原則 III）
- 同じファイルを変える作業項目（`tray/mod.rs`、`interception.rs`、`resident.rs`、`tests/session.rs`）は並行しない

### Parallel Opportunities

- Setup: T003
- Foundational: T004、T006、T009 は互いに並行できる
- US1: T012 と T014
- US3 の T023 は、US1・US2 の画面の作業と並行できる
- US5 の T027 は、US2〜US4 と並行できる

---

## Parallel Example: Foundational

```text
# 別々のファイルなので並行できる:
T004 crates/morote-core/tests/session.rs（Session::toggle のテスト）
T006 crates/morote/src/backend.rs（Command と StateObserver）
T009 crates/morote/src/instance.rs（二重起動の防止）
```

## Parallel Example: User Story 1

```text
T012 crates/morote/src/tray/icon.rs（アイコンの画素のテスト）
T014 crates/morote/src/logging.rs（標準エラー出力に書かないログ）
```

---

## Implementation Strategy

### MVP First（US1 だけ）

1. Phase 1・2 を終える（CLI は今までどおり動く）
2. US1 を終える: アイコンが出て常駐でき、「終了」と緊急脱出で終わる
3. **止まって確かめる**: quickstart のシナリオ 1、2、11、12、17

### Incremental Delivery

1. US1 → 常駐できる（状態はアイコンの色が変わらない最小の形）
2. US2 → 状態の表示とメニュー（ふだん使いで要るものがそろう）
3. US3 → 起動の失敗と設定の誤りに気づける
4. US4 → 二重起動の確認（実装は Foundational で済んでいる）
5. US5 → 自動起動の文書
6. Polish → CPU・CLI の回帰の確認

---

## Notes

- 画面の作業項目（T015〜T017、T019〜T021、T024）は自動テストが難しいので、ロジックを Windows に依存しない関数に切り出せるものは切り出してテストする（アイコンの画素、起きたときの処理、終了コードの対応）
- 実機の手順（T018、T022、T025、T026、T028、T029）は利用者が行い、結果を受けて記録する
