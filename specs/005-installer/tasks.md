---

description: "インストーラ の作業項目"
---

# Tasks: インストーラ

**Input**: `specs/005-installer/` の設計文書（plan.md、research.md、contracts/msi.md、quickstart.md）

**Tests**: 憲章 原則 III（テストファースト）により、テストを実装より前に書き、実装前に失敗することを確かめる。

## Format: `[ID] [P?] [Story] Description`

- **[P]**: 並行して進められる
- **[Story]**: どのユーザーストーリーの作業項目か（US1〜US4）

## Phase 1: Setup

- [x] T001 サインアウトで足りるかの spike（research.md R-07）。結果: 足りる（2026-12-27、利用者）
- [x] T002 WiX v7（`WixToolset.Sdk`）を開発機で使えるようにし、OSMF の EULA への同意の方法を確かめて research.md R-01 に書く
- [x] T003 crates/morote-msica（`cdylib`）を作り、ワークスペースに足す。`windows-sys` に MSI の API の機能を足す（使わない依存は cargo が警告するので、依存は T010 で足す）

## Phase 2: Foundational（純粋な関数と常駐部）

- [x] T004 [P] xtask/src/build_msi.rs に MSI の版の変換のテストを書く（research.md R-06 の例、範囲外の版は誤り）→ 実装する
- [x] T005 [P] crates/morote/src/autostart.rs にタスクの XML の生成のテストを書く（SID、`InteractiveToken`、`HighestAvailable`、ログオン時のトリガー、電源の条件と時間の上限なし、パスの XML のエスケープ）→ 実装する
- [x] T006 [P] crates/morote/src/layout_install.rs に「変えたか（サインアウトが要るか）」の判断のテストを書く（DLL が同じでレジストリが本ソフトを指す → 変えない。どちらかが違う → 変える）→ `install` が結果を返すようにし、CLI の案内を「すでに導入済み」に分ける
- [x] T007 [P] crates/morote-msica に `CustomActionData` の組み立てと解析のテストを書く（値の区切りとエスケープ、欠けた値）→ 実装する
- [x] T008 crates/morote/src/instance.rs・resident.rs: 停止のイベント `Global\Morote.Stop`（管理者とシステムだけが立てられる権限）を作り、待つスレッドで `STOP` を立てる。手動の確認: イベントを立てると、押したままのキーを解放して終わる（手動の確認は、quickstart.md のシナリオ 5 の「Morote が止まり」で T021 に行う）
- [x] T009 crates/morote/src/resident.rs の「再起動してください」の案内を「サインアウトしてサインインし直すか、再起動してください」に改め、テストを直す（research.md R-07）

## Phase 3: User Story 1 - 新しく導入する (P1)

- [x] T010 [US1] crates/morote-msica（`windows-sys` の `Win32_System_ApplicationInstallationAndServicing` と `morote` を依存に足す）: `PrepareData`（`UserSID`・`AUTOSTART`・`UILevel`・導入前の状態・ほかの独自レイアウトの有無）、`LayoutInstall`・`LayoutInstallRollback`、`TaskRegister`・`TaskRegisterRollback`、ログの出力。画面のための `DetectLayout`（ほかの独自レイアウトの名前を `MOROTE_OTHER_LAYOUT` に入れる）も足した
- [x] T011 [US1] installer/Morote.wixproj・Package.wxs: 製品、`MajorUpgrade`、ファイル（Program Files の下）、スタートメニュー、カスタムアクションの順序（plan.md の表）
- [x] T012 [US1] installer/Ui.wxs: ようこそ、ほかの独自レイアウトの注意、自動起動のチェックボックス（既定でオン）、終わりの画面（サインアウトと IME の案内）。サインアウトが要るかは、実行の後に `CheckSignOut` で調べて案内を選ぶ
- [x] T013 [US1] xtask の `build-msi`: リリースのビルド → `build-kbd` → 版の計算 → `dotnet build`。開発機で導入を試すのは T021（利用者）

## Phase 4: User Story 2 - 削除する (P1)

- [x] T014 [US2] crates/morote-msica: `StopMorote`（イベント → ミューテックスを 5 秒待つ → 強制終了）、`LayoutUninstall`、`TaskUnregister`（更新のための削除では動かさない）
- [x] T015 [US2] Package.wxs: 導入先のフォルダを丸ごと消す（利用者が置いた `interception.dll` を含む）。終わりの画面に、残したもの（設定・ログ）の場所と Interception のドライバの削除の案内

## Phase 5: User Story 3 - 更新する (P2)

- [x] T016 [US3] `RestartMorote`（止めた印が `HKLM\SOFTWARE\Morote\Installer` にあり、導入した利用者のタスクがあれば `schtasks /Run`。古い版の削除で止めても印は残る）、`DowngradeErrorMessage`。更新でタスク・導入前の値を変えないこと

## Phase 6: User Story 4 - 画面なし (P2)

- [x] T017 [US4] .github/workflows に MSI の結合テストを書く（Windows のランナー）: 画面なしで導入 → 3010 とファイル・レジストリ・タスク → 同じ版をもう一度 → 削除 → レジストリが導入前と同じ。失敗させた導入で巻き戻ること（research.md R-10）。手順は installer/test-msi.ps1、手動のワークフローは .github/workflows/msi-test.yml。失敗はテスト用のプロパティ `MOROTE_TEST_FAIL=1`（遅延のカスタムアクション `FailForTest`）で起こす。2026-12-27 にランナーで通った（3 回目。1 回目で、画面なしの 3010 と、元はなかった `LayerDriver JPN` の削除の不具合が見つかり直した）
- [x] T018 [US4] .github/workflows/release.yml で MSI と SHA-256 を作り、下書きのリリースに置く

## Phase 8: 実機の確認で見つかった不具合（2026-12-27、v0.1.0-alpha.6、利用者の別の PC）

- [x] T022 画面ありの導入・削除で、サインアウトではなく再起動を求められる。ランナーの `/qr`（Morote が動いていない）では 0 なので、
  動いている Morote を Restart Manager が閉じられないのが原因とみた（アイコン版は `WM_ENDSESSION` で変換を止めるだけで、プロセスを終えていなかった）。
  `WM_ENDSESSION` で、キーを解放してから終わるようにした（`ENDSESSION_CLOSEAPP` はログに分けて書く）。installer/test-msi.ps1 に `/qr` の導入・削除（0 になる）を足した。手動の確認は T021
- [x] T023 自動起動なしで、プロセスは動いているが「通知領域にアイコンを登録できません」になる。ログオンの直後などでエクスプローラーが応答しきれないとき、
  登録し直していなかった。2 秒ごとに最大 2 分、登録し直すようにした。手動の確認は T021

## Phase 7: Polish

- [x] T019 docs/install.md をインストーラ先の形に改める（FR-015）。docs/versioning.md に MSI の版、README、docs/handoff.md、THIRD-PARTY-NOTICES（WiX の部品を MSI に入れるなら）を更新する。THIRD-PARTY-NOTICES は変えていない（MSI に入る WiX の部品は、WixUI の画面と画像だけ。2026-12-27、利用者の判断で載せない）
- [x] T020 `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` を通す
- [ ] T021 quickstart.md のシナリオを実機で確かめ、checklists/manual-results.md に記録する（利用者）
