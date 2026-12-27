# 引き継ぎメモ（2026-12-22 更新）

クラウドセッションからローカル（UM790Pro）の Claude Code へ作業を引き継ぐためのメモ。
決定事項の正本は憲章と仕様であり、本メモはその要約と、仕様に書いていない調査メモである。

## 現在の状態

- 憲章: `.specify/memory/constitution.md`（v2.1.0、原則 I〜VIII。2026-12-24 に入出力の方式を特定の方式に依存しない形に改めた）
- MVP 仕様: `specs/001-nicola-mvp/spec.md`（Clarifications 済み、`[NEEDS CLARIFICATION]` なし）
- 品質チェックリスト: `specs/001-nicola-mvp/checklists/requirements.md`（全項目合格）
- Spec Kit の進捗（2026-12-21）: constitution → specify → clarify → plan → tasks → implement。
  US1〜US5 と Polish の文書・ライセンス（T066〜T068）まで実装した。T016 まで値を確定し、T015 は済んだ分を research.md R-12 に追記した。
  **残りは実機での確認**: T069〜T071、spike の T009・T011、別の PC での T052 など（T053 と PowerShell の S4 は 2026-12-22 に済んだ）。一覧は
  `specs/001-nicola-mvp/checklists/manual-results.md` の「未実施の確認」にある。
- 002 の仕様: `specs/002-tray-resident/`（通知領域のアイコンで常駐する `morotew.exe`。CLI の `morote.exe` は残す）。
  Spec Kit の進捗（2026-12-21）: specify → plan → tasks → analyze → implement。US1〜US5 と Polish の文書まで実装した。
  `crates/morote` はライブラリ（`src/lib.rs`）と 2 つの実行ファイル（`src/main.rs` が `morote.exe`、`src/bin/morotew.rs` が `morotew.exe`）。
  **残りは実機での確認**: T018（20 回の起動、サインアウト）、T026（ユーザーの切り替え）、T029（001 の CLI のシナリオ）。
  T022・T025・T028 は済んだ。一覧は `specs/002-tray-resident/checklists/manual-results.md` の「未実施の確認」にある。
- 003 の仕様: `specs/003-dedicated-thumb-shift/`（親指キーをシフト専用にする `thumb.single_stroke`、文字キーをリピートさせない `judge.repeat`）。
  2026-12-24 に specify → clarify → plan → tasks → implement。変更はエンジン（`morote-core` の config・judge・trace）だけ。
  v0.1.0-alpha.3 の `judge.unlimited`（連続シフト）は「おこ」→「おご」の誤判定のため削除した（spec.md の Clarifications）。
  **残りは実機での確認**: T014（quickstart.md のシナリオ 1〜12）。
- 004 の仕様: `specs/004-keyboard-hook/`（Interception のドライバの不具合を避けるため、キーボードフック `WH_KEYBOARD_LL` と `SendInput` の方式を足し、`input.method` で選ぶ。2026-12-27 にキーボードフックを既定にした。Interception は `method = "interception"`）。
  2026-12-24 に specify → plan → tasks → implement。方式に依存しないループの部品を `crates/morote/src/event_loop.rs` に移し、`crates/morote/src/hook.rs` を足した。
  管理者として実行中のアプリに効かせるには Morote を管理者として動かす（管理者でなければ起動時に通知）。
  **残りは実機での確認**: T013（quickstart.md のシナリオ 1〜13）。
- 005 の仕様: `specs/005-installer/`（インストーラ。WiX v7 の MSI、カスタムアクションは Rust の DLL `crates/morote-msica`、`cargo xtask build-msi`）。
  2026-12-27 に T001〜T020 を実装した。GitHub Actions の MSI test ワークフローの結合テストは通った。残りは実機の確認（T021、quickstart.md。利用者）。
- 配布: GitHub の Releases に v0.1.0-alpha.7 をプレリリースとして公開した（2026-12-27。alpha.6 で初めてインストーラ（MSI）を置き、入力の方式の既定をキーボードフックにした。alpha.7 は、インストーラが再起動を求める不具合とアイコンの登録の修正）。
  タグを push するとリリース用のワークフローが下書きを作る（docs/versioning.md）。
- Spec Kit のスクリプトは Python 版（`.specify/scripts/python/`）。Windows では `python` で実行できる。

## 開発環境（2026-12-20 に確認、T001）

| 項目 | 版・場所 |
|---|---|
| Rust | stable（`x86_64-pc-windows-msvc`）、cargo 1.100.1。`C:\Users\hiroy\.cargo\bin`（ユーザーの PATH に入っている） |
| IDE | JetBrains RustRover |
| C/C++ ビルド | Visual Studio Build Tools 2026（`C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools`）、MSVC 14.52.37025 |
| Windows SDK | 10.0.26100.0。`kbd.h` は `C:\Program Files (x86)\Windows Kits\10\Include\10.0.26100.0\um\kbd.h` |
| Interception | 導入済み。ドライバ `keyboard.sys`・`mouse.sys` が動作中。インストーラーは `%USERPROFILE%\Downloads\Interception\command line installer\install-interception.exe` |
| OS | Windows 11 Home 10.0.26300。メモリ整合性（HVCI）は有効 |

## 確定した主な決定事項

- モードずれ対策は親指の友 Mk-2 方式。常駐部は入力モードを判定せず、英数・かなを問わず同時打鍵を判定して
  「どの物理キーが、どの面で打鍵されたか」を OS に届ける。文字への変換は独自のキーボードレイアウトが
  OS のかなロック状態に従って行う（FR-011〜013）
- 出力はかな入力のみ。ローマ字入力には対応しない
- 英数モードでの同時打鍵は、文字キー単独と同じ英字。親指キーの入力は届けない（FR-012）
- 親指キー単独打鍵は本来のキー（左 = 無変換、右 = 変換）。IME オン/オフ機能は撤回（FR-009）
- Shift・Ctrl・Alt・Windows キーを押している間は変換しない（FR-008）
- 同時打鍵の確定は、判定に必要な打鍵がそろうか期限が来てから 5 ms 以内（SC-002。2 打鍵目から最大で判定時間 + 5 ms）
- 誤判定・暴走の調査用に、判定の状態遷移を詳細レベルのログに記録できる（設定 `log.debug`）。
  キーロガーにしないため、どの物理キーかは記録せず、キーの種類（文字キー、左右の親指キー、修飾キー、その他）だけを記録する
  （FR-026、SC-011。記録用の型に物理キーを持たせない設計は research.md R-10）
- 配列表は MVP では NICOLA 固定。設定ファイルで変えられるのは判定時間・親指キー割当・
  逐次打鍵判定の係数 n・切替キー（FR-015、FR-017）
- 同時打鍵の判定規則は NICOLA 規格書（本文 5、参考 7）に根拠があるものに限る（FR-001〜010）。
  連続シフト（本文 6.1）は MVP では提供せず、MVP 以降に設定で有効化できる機能として扱う（FR-007）。
  逐次打鍵の判定は本文 5.5.2 の t1 > t2 × n で、係数 n の既定は 1.86（紅皿の重なり 35% に相当）。
  NICOLA にない判定基準は MVP の範囲外で、必要があれば後のフェーズで実装する
- 対象キーボードは JIS 配列のみ。US 配列は将来
- 対象 IME は MVP では Microsoft IME のみ。Google 日本語入力は将来
- winget 配布は MVP の次のフィーチャー。MVP では導入・削除を画面操作なしに実行できる形にする（FR-028）。
  次のフィーチャーでの論点: 管理者権限のインストーラー（MSI 想定）、再起動、Interception の再配布ライセンス、
  Interception が winget にあるか（依存指定できるか）、コード署名と SmartScreen
- ドキュメント・コメントは日本語、識別子は英語（憲章 原則 VIII）
- Interception は 2011 年の証明書によるクロス署名のドライバで、2015 年より前の証明書の例外で読み込まれている。
  Microsoft は 2026 年 4 月から Windows 11 24H2 以降でクロス署名のドライバを既定で信頼しない方針に移っており、
  将来 Interception を導入できなくなるおそれがある（research.md R-06、実機検証 S8）。
  そのため、入出力の方式を差し替えられる設計にした: OS に依存しない処理はエンジンの `Session`、
  入出力は常駐部の `InputBackend` の実装（MVP は Interception 版だけ）。将来の選択肢はキーフック型（独自レイアウトはそのまま使う）と
  自前のフィルタドライバ（アテステーション署名に EV 証明書が要る）（research.md R-14、R-15）
- プロジェクト名を ThumbShift から Kasane に改め（2026-12-20）、さらに Morote（諸手）に改めた（2026-12-21）。
  Kasane は同じ分野（Windows の親指シフト）に同名のソフトがあったため。識別子は次のとおり:
  リポジトリ `h-uchiy/Morote`、実行ファイル `morote.exe`、クレート `morote-core`（エンジン）と `morote`（常駐部。どちらも crates.io には公開しない）、
  設定 `%APPDATA%\Morote`、ログ `%LOCALAPPDATA%\Morote`、レジストリ `HKLM\SOFTWARE\Morote`、レイアウト DLL `kbdmorote.dll`、
  winget のパッケージ ID `HUchiyama.Morote`（予定）。
  名前の衝突の調査（2026-12-21、ウェブ・GitHub・crates.io）: キー配列・親指シフト・IME の分野に同名はない。
  crates.io の `morote` は空いている。GitHub には個人の小さなリポジトリがあるだけ。日本の商標（第 9・42 類）は未確認

## ライセンス（2026-12-17）

- 本ソフトは MIT（`LICENSE`）。Interception の利用条件と参考実装からの流用制限は憲章の技術的制約にある。
- Interception: README とライセンス PDF（`licenses/commercial-usage/*.pdf`）のどこにも「商用」の定義がない。
  非商用は LGPL-3.0（ライブラリ）で、ライブラリの API のみで通信する限りドライバ・インストーラーの再配布可。
  商用は「Interception API」ライセンス（独自アプリ向け、LGPL の例外付き）または「Interception」ライセンス（全ソース、2,200 USD）。
- 業務での利用が商用に当たるかを作者に問い合わせる（2026-12-17 時点で未送信・未回答）。

## 参考実装の調査メモ（2026-12-15）

### 親指の友 Mk-2（`kbf_oya_mk2_v21l10.zip`）

- 構成: KMDF のキーボードフィルタドライバ（`src/filter/`）＋ 独自キーボードレイアウト DLL（`src/layout/kb611/kbol_611.c`）。
- フィルタドライバは同時打鍵が成立すると、独自の仮想修飾キー（`VK_OEM_KY_STRAIGHT` / `VK_OEM_KY_CROSS`）を
  付けて送る。レイアウト DLL の `aVkToBits` でこれを修飾ビット（`KBDROYA` / `KBDLOYA`）に割り当て、
  `KBDKANA` との組み合わせごとに文字を定義している（例: 'A' → 英字 a / かな う / かな＋親指 を）。
- 濁音は「清音のキー」＋「濁点用ダミーキー」（スキャンコード `0x5E` → VK `0x97`、かなロック時だけ ﾞ）の 2 打鍵で出している。
  `WCH_LGTR`（リガチャ）はテンキーの「000」「00」にだけ使っている（以前の本メモの「濁音をリガチャで出す」は誤り）。
  ソースに「Japanist では VK 0x9C 以降だと文字として受け付けない」とあり、IME は VK の値で文字キーかを判断している。
  『』など 1 バイト文字の範囲外の記号は入力できず、代替文字にしている。
- `IOCTL_KEYBOARD_SET_INDICATORS` を見ているのは、LED 変化で設定を切り替える補助機能のため。モード判定には使っていない。
- readme の「NICOLA規格との相違点」に、英数入力でも親指シフトのロジックが動くこと、零遅延モードなどの記述がある。
- レイアウト DLL の変更は再起動まで反映されない。複数キーボードで異なるレイアウト DLL は使えない（Windows の制約）。
- アンインストール時は `HKLM\SYSTEM\CurrentControlSet\Services\i8042prt\Parameters` の
  `LayerDriver` などを元（`kbd106.dll` 等）に戻す必要がある。

### 紅皿（https://github.com/k-ayaki/benizara）

- AutoHotKey によるフック型。IME 状態は `IME.ahk` で問い合わせている（本ソフトでは採らない方式）。
- 同時打鍵判定の参考になる。重なりの割合のしきい値: `g_OverlapMO := 35`、`g_OverlapOM := 70`、
  `g_OverlapOMO := 50`、`g_OverlapSS := 35`（`benizara190817a.ahk` 77 行目付近）。
- 逐次打鍵の判定（処理C、1106〜1127 行）は 100 × t2 / (t1 + t2) < 35 で逐次打鍵。NICOLA 本文 5.5.2 の
  t1 > t2 × n と同じ判定で、n = 65 / 35 ≈ 1.86 に当たる。
- `g_OverlapOM` / `g_OverlapOMO` / `g_OverlapSS` は NICOLA にない紅皿独自の判定基準で、MVP では採らない。
- `紅皿動作仕様書_v1.5.0.pdf` に判定ロジックの仕様がある（未読）。

### NICOLA 配列規格書（http://nicola.sunicom.co.jp/spec/kikaku.htm）

- HTTPS では証明書エラーになる。HTTP で取得すること。
- 本文 5 が同時打鍵の判定規則、参考 5 が同時打鍵マーカー方式、参考 7 がキーリピート。
- 配列図は画像。2018.11 の訂正（B01 単独「．」、B10 単独「・」、D12 単独「゛」/シフト「゜」）がある。

## plan で扱う予定の技術メモ（未検証）

- Interception で注入したキー入力が、独自レイアウト DLL の仮想修飾キーとして Mk-2 と同じように解釈されるか。
  判定結果をどう符号化して送るか（仮想修飾キーのスキャンコード等）。
- 独自レイアウト DLL の作り方（`kbol_611.c` を参考に Rust 以外で書くか、配列表から生成するか）。
  配列表は 1 か所で定義し、DLL とテストをそこから作る（FR-016、原則 VII DRY）。
- 独自レイアウトの導入・削除の手順（`LayerDriver` レジストリ、再起動）と、未導入の検出方法（FR-027、FR-028）。
- Rust ワークスペースは「純粋なエンジンのクレート」と「Interception / Win32 連携の常駐部」に分ける（原則 II、VII の依存性逆転）。
- 設定ファイル形式は TOML を想定。

## plan の最初に行う検証（spike）

Windows 実機で次を確認する小さなプログラムを作る:

1. Windows 11 の新しい Microsoft IME をかな入力にしたとき、OS のかなロック状態が IME の入力モードに連動し、
   独自レイアウト DLL のかな列が使われるか（Mk-2 の `kbol_611.dll` をそのまま試すのが早い）
2. Interception で注入した仮想修飾キー＋文字キーが、レイアウト DLL で意図した文字になるか
3. キー操作・マウス操作（言語バー等）・ウィンドウ切替でモードを変えたとき、出力が追従するか（SC-008）
4. メモ帳 / Edge / Word / Teams / Windows Terminal / エクスプローラーで結果が揃うか
   （Teams は最近の版で Mk-2 が不審な挙動をするとのこと。どんな挙動かを確かめる）
5. Mk-2 で、濁音・半濁音の入力時に未確定文字列が確定する症状を再現し、原因を切り分ける
   - 有力な仮説: 濁点用ダミーキーの VK（未割り当ての `0x97`）を、IME が文字キーでないと見なして確定している
   - 対策の候補と検証の計画は `specs/001-nicola-mvp/research.md` の R-03、R-12（S5）
6. 対象 IME は MVP では Microsoft IME のみ。Google 日本語入力は将来
