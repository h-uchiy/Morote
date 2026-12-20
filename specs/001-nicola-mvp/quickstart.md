# Quickstart: NICOLA 親指シフト MVP の検証手順

**Feature**: [spec.md](./spec.md) | **Plan**: [plan.md](./plan.md)

MVP が動くことを確かめる手順である。自動テストで確かめられないもの（Interception 連携、レイアウト DLL、アプリでの入力）は、
ここに書いた手動の手順で確かめる（憲章 開発ワークフロー）。

## 1. 開発環境

| 必要なもの | 用途 |
|---|---|
| Rust stable（`rustup`、ターゲット `x86_64-pc-windows-msvc`） | 常駐部・エンジン・xtask |
| Visual Studio 2022 以降、または Visual Studio Build Tools 2026 の「C++ によるデスクトップ開発」と Windows SDK | レイアウト DLL のビルド（`cl.exe`、`kbd.h`） |
| Interception（https://github.com/oblitum/Interception のリリース） | キー入力の横取り。`install-interception.exe /install` を管理者権限で実行し、再起動する |

エンジンの単体テストは Linux でも実行できる（CI と同じ）。

## 2. 自動テスト（どの OS でも）

```powershell
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test -p kasane-core
```

期待する結果: すべて成功する。push 前に必ず実行する（憲章 開発ワークフロー）。主に次を確かめている:

- 判定の表形式テスト（FR-001〜010。[contracts/engine-api.md](./contracts/engine-api.md) の形式）
- 配列表の全キー × 全面の出力（SC-001）
- 設定ファイルの解析・検証（FR-018、FR-021）
- 詳細ログにキーの識別情報と文字が出ないこと（SC-011）

## 3. ビルドと導入（Windows、管理者権限の PowerShell）

```powershell
cargo xtask gen-kbd          # 配列表からレイアウト DLL のデータ表を生成する
cargo xtask build-kbd        # レイアウト DLL をビルドする
cargo build --release -p kasane
cargo test -p kasane     # ビルドした DLL を配列表と照合する結合テストを含む
# Interception の配布物の DLL を kasane.exe と同じフォルダに置く（kasane はこのフォルダの DLL だけを読み込む）
Copy-Item <Interception の展開先>\library\x64\interception.dll .\target\release\
Copy-Item .\target\kbd\kbdkasane.dll .\target\release\
.\target\release\kasane.exe layout install
```

期待する結果: 「再起動後に有効になる」と表示され、終了コードは 0。Windows を再起動する。

- 別のレイアウト（Mk-2 や、実機検証の検証用レイアウト `kbdkspk.dll`）が `LayerDriver JPN` に設定されていると、
  それが「元の値」として保存され、削除のときにそれに戻る。先にそのソフトの手順で外し、Windows 標準の値（`kbd106.dll`）に戻しておく。
- 紅皿などのキーフック型の配列変換ソフトは止めておく（Interception で送ったキーを横取りするため。research.md の S2・S4 の結果）。
- 終了するには、`kasane run` を起動したコンソールで Ctrl+C を押す。

事前に、Windows の設定で Microsoft IME を「かな入力」にしておく。
かなではなく英字が出るアプリがあれば、そのアプリで IME の入力方式がローマ字入力になっていないか確かめる（T040 の Windows Terminal で起きた）。
最上段の親指シフトの「/」が「・」になるときは、IME の設定の「記号」を「「」／」などにする（IME が `/` を「・」に変える設定のため。NICOLA の「・」は影響を受けない）。

## 4. 手動検証のシナリオ

`kasane run` をコンソールから起動して行う。各シナリオは仕様の受け入れシナリオに対応する。

| # | 手順 | 期待する結果 | 仕様 |
|---|---|---|---|
| 1 | 常駐部を起動しないで、メモ帳でかな入力・英数入力をする | かな入力では NICOLA の通常面（単独打鍵）の文字、英数入力では英字配列で入力される | US2-4、SC-009 |
| 2 | 常駐部を起動し、メモ帳のかな入力で `A` の位置のキーを単独で打つ。続けて左親指キーとの同時打鍵、`H` の位置のキーと左親指キー（親指キーが先）を試す | 「う」「を」「ば」 | US1-1〜3 |
| 3 | 親指キーを単独で打つ | 変換・無変換が働く | US1-5 |
| 4 | 英数入力で、単独打鍵と同時打鍵をする。Shift を押しながら文字キーを打つ | 単独打鍵と同時打鍵は同じ英字になる。Shift では大文字がすぐに出る | US3-1〜2、US1-9、FR-012、FR-008 |
| 5 | キー操作・言語バーのクリック・ウィンドウ切替で入力モードを変え、直後に打鍵する | 実際の入力モードどおりの文字になる | US3、SC-008 |
| 6 | メモ帳・Edge・Word・Teams・Windows Terminal・エクスプローラーで、濁音・半濁音を含む文を入力する | 未確定文字列が途中で確定しない | SC-010 |
| 7 | 設定ファイルの `judge.time_ms` を変えて保存する | 1 秒以内に「反映した」とログに出る | US4-1 |
| 8 | 設定ファイルに誤った値を書いて保存する | 誤りの行番号がログに出て、元の設定のまま動く | US4-3 |
| 9 | `左 Ctrl + 右 Ctrl + F12` を押す。もう一度押す | 素通しになり、もう一度押すと変換に戻る | US2-1〜2 |
| 10 | 文字キーを押したまま `左 Ctrl + 右 Ctrl + Esc` を押す | 常駐部が終了し、押されたままのキーが残らない | US2-3、SC-005 |
| 11 | タスクマネージャーで常駐部を強制終了する | 入力が通常どおり届き、押されたままのキーが残らない | FR-025 |
| 12 | Interception を一時的に外して（または DLL の名前を変えて）`kasane run` を起動する | 案内が出て、終了コード 3 で終わる | US5-2 |
| 13 | `layout uninstall` 後、再起動する前に `kasane run` を起動する | 「再起動が必要」と案内され、終了コード 4 で終わる | US5-3 |
| 14 | 何も押さずに 5 分置き、タスクマネージャーで CPU 使用率を見る | ほぼ 0%（平均 0.1% 未満） | SC-007 |
| 15 | 設定ファイルで `log.debug = true` にして文章を入力し、ログを開く | 状態遷移と判定の根拠（t1・t2）が記録されている。キー名・スキャンコード・入力した文字は記録されていない | US5-4、FR-026、SC-011 |

## 5. 削除

```powershell
.\target\release\kasane.exe layout uninstall
```

期待する結果: 「再起動後に元のレイアウトに戻る」と表示される。再起動すると、通常の JIS 配列に戻る。
