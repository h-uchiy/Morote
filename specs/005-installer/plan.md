# Implementation Plan: インストーラ

**Branch**: `005-installer` | **Date**: 2026-12-27 | **Spec**: [spec.md](./spec.md)

## Summary

Windows Installer（MSI）のインストーラを、WiX Toolset v7 で作る（research.md R-01）。
レイアウトの導入・削除、自動起動のタスクの登録・削除、動いている Morote の停止は、Rust の DLL のカスタムアクション（新しいクレート `morote-msica`）で行い、
処理の本体は `morote` のライブラリ（`layout_install` など）を使う（R-02）。常駐部には、インストーラから止めるためのイベント `Global\Morote.Stop` を足す（R-05）。
判定エンジンとレイアウト DLL は変えない。

## Technical Context

**Language/Version**: Rust（stable、edition 2024）。インストーラの定義は WiX v7 の `.wxs`（XML）

**Primary Dependencies**: WiX Toolset v7（`WixToolset.Sdk`、`WixToolset.UI.wixext`、`WixToolset.Util.wixext`。ビルドのときだけ使う。配布物には含めない）、.NET SDK（WiX のビルドに使う）。
Rust のクレートは足さない（`windows-sys` に `Win32_System_ApplicationInstallationAndServicing` などの機能を足す）

**Storage**: 新しく保存するものはない。導入の状態は Windows Installer が持ち、導入前のレイアウトの値は今までどおり `HKLM\SOFTWARE\Morote`（001 の R-05）、自動起動はタスク スケジューラの `\Morote\`

**Testing**: `cargo test`（タスクの XML、MSI の版、再起動の判断、`CustomActionData`）。GitHub Actions の Windows のランナーで MSI の結合テスト（導入・二度目・削除・失敗の巻き戻し。R-10）。実機の確認は quickstart.md

**Target Platform**: Windows 11（x64）

**Constraints**: 導入先は Program Files の下に固定。設定ファイルに触れない（憲章 原則 IV、spec.md の FR-004）。画面なしでは再起動しない

**Scale/Scope**: MSI 1 つ、カスタムアクションの DLL 1 つ、常駐部の停止のイベント、リリースのワークフローと文書の更新

## Constitution Check

- **原則 I（入力を失わない）**: 更新・削除で Morote を止めるときは、停止のイベントで今までの停止の手順（押したままのキーを解放してからフックを外す）を通す。強制終了は最後の手段（R-05）。
  削除では必ずレイアウトを導入前に戻し、更新の途中の失敗では前の版のレイアウトを外さない（R-03）。
- **原則 II（純粋なエンジン）**: エンジンは変えない。
- **原則 III（テストファースト）**: 純粋な関数（XML、版、判断、引数）の単体テストと、MSI の結合テストを先に書く。
- **原則 IV（設定ファイル）**: インストーラは設定ファイルを作らず、変えない。入力の方式の既定は設定の既定（`"hook"`）で決まる。
- **原則 VII（DRY）**: レイアウトの規則は `layout_install` を共有する。版は Cargo.toml の 1 か所から作る（docs/versioning.md）。
- **原則 VIII（日本語）**: 画面の文言、文書、コメントは日本語。
- **ライセンス**: WiX は MS-RL のビルドの道具で、作った MSI に MS-RL の義務はかからないと読める。v7 では OSMF の EULA への同意が要る（料金は収入がないのでかからない。R-01）。
  Interception は同梱しない（憲章の技術的制約、spec.md の FR-005）。

## 設計

### カスタムアクション（`crates/morote-msica`）

| 名前 | 種類 | いつ | すること |
|---|---|---|---|
| `PrepareData` | 即時 | 導入・削除の初め | `UserSID`、`AUTOSTART`、導入前にレイアウトが入っていたか、ほかの独自レイアウトの有無を調べ、遅延のアクションの `CustomActionData` を作る |
| `StopMorote` | 遅延（システム） | ファイルの置き換え・削除の前 | `Global\Morote.Stop` を立て、最大 5 秒待ち、終わらなければ強制終了（R-05） |
| `LayoutInstall` / `LayoutInstallRollback` | 遅延 / 巻き戻し | ファイルを置いた後 | レイアウトの導入。変えたときだけ、画面なしなら再起動を要求（3010）、画面ありなら終わりの画面でサインアウトを案内（R-07）。巻き戻しは、導入前に入っていなかったときだけ外す（R-03） |
| `TaskRegister` / `TaskRegisterRollback` | 遅延 / 巻き戻し | 新しく導入するとき、`AUTOSTART=1` | 導入した利用者のタスクを登録（R-04） |
| `LayoutUninstall` | 遅延 | 削除（更新のための削除を除く） | レイアウトを導入前に戻し、`LayoutInstall` と同じくサインアウトを案内（画面なしは 3010） |
| `TaskUnregister` | 遅延 | 削除（同上） | `\Morote\` のタスクをすべて消す |
| `RestartMorote` | 遅延 | 更新の終わり | 止めた Morote がタスクのものなら `schtasks /Run` |

- 判断はすべて純粋な関数にし（`morote-msica` の中、または `morote` の `layout_install`・新しいモジュール `autostart`）、DLL の入口は MSI の API とのやりとりだけにする。
- `layout_install::install` は、変えたかどうか（再起動が要るか）を返すようにする。`morote layout install` の CLI の案内も、変えなかったときは「すでに導入済みです」にする。

### 常駐部の変更（`crates/morote`）

- `resident::convert` が、`Global\Morote.Stop` を待つスレッドを動かす。立ったら `STOP` を立てる（CLI 版・アイコン版の両方）。イベントの権限は、管理者とシステムだけが立てられるようにする。
- 新しいモジュール `autostart`: タスクの XML の生成と、`schtasks.exe` の呼び出し（登録・削除・起動）。docs/install.md の手作業の手順と同じ内容のタスクになる。

### インストーラの定義（`installer/`）

```text
installer/
├── Morote.wixproj      # WixToolset.Sdk。版は xtask が Cargo.toml から渡す（R-06）
├── Package.wxs         # 製品、MajorUpgrade、ファイル、スタートメニュー、カスタムアクションの順序
└── Ui.wxs              # 画面（自動起動のチェックボックス、ほかのレイアウトの注意、終わりの案内。R-08）
```

- 導入先: `[ProgramFiles64Folder]Morote\`（`morotew.exe`、`kbdmorote.dll`、`morote_msica.dll` は MSI の中だけ、文書 4 つ）。
- コンソール版の `morote.exe` は入れない（常駐させるとコンソールを占めるので、ふだん使う人はいない。調べるときは zip 版を使う）。v0.1.0-alpha.7 の次の版から。
- スタートメニュー: 「Morote」（`morotew.exe`）と「Morote の導入手順」。
- `xtask build-msi`: リリースのビルド → `build-kbd` → MSI の版を計算 → `dotnet build installer/Morote.wixproj`。

### リリースのワークフロー

- zip に加えて MSI を作り、SHA-256 とともに下書きのリリースに置く。
- MSI の結合テスト（R-10）を、リリースのワークフローと手動で動かせるワークフローで行う（通常の CI は Linux のまま）。
- WiX v7 の OSMF の EULA への同意は、ビルドの引数で行う（同意の方法は実装のときに WiX の文書で確かめる）。

## Project Structure

```text
crates/morote/src/autostart.rs          # 新規: タスクの XML と schtasks
crates/morote/src/layout_install.rs     # install が「変えたか」を返す
crates/morote/src/resident.rs           # 停止のイベントを待つ
crates/morote/src/instance.rs           # 停止のイベントの名前と権限
crates/morote-msica/                    # 新規: カスタムアクションの DLL（cdylib）
installer/                              # 新規: WiX の定義
xtask/src/build_msi.rs                  # 新規: MSI の版の計算とビルド
.github/workflows/release.yml           # MSI を作って置く、結合テスト
docs/install.md、docs/versioning.md、README.md、docs/handoff.md
```

## 進め方

1. **spike**（R-07）: サインアウトで足りることを確かめた（2026-12-27）。画面ありではサインアウトを案内し、画面なしでは 3010 で知らせる。
2. 純粋な関数のテストと実装（版、XML、再起動の判断、`CustomActionData`）。
3. 常駐部の停止のイベント。
4. カスタムアクションの DLL。
5. WiX の定義と `xtask build-msi`。開発機で導入・削除を試す。
6. MSI の結合テスト（ワークフロー）。
7. 文書（docs/install.md をインストーラ先に。FR-015）。
8. quickstart.md の実機の確認（利用者）。
