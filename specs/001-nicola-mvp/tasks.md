---

description: "NICOLA 親指シフト MVP の作業項目"
---

# Tasks: NICOLA 親指シフト MVP

**Input**: `specs/001-nicola-mvp/` の設計文書（plan.md、spec.md、research.md、data-model.md、contracts/、quickstart.md）

**Prerequisites**: plan.md、spec.md、research.md、data-model.md、contracts/

**Tests**: 憲章 原則 III（テストファースト）により、テストを含める。各ユーザーストーリーのテストは実装より前に書き、
実装前に失敗することを確かめる。自動テストで確かめられないもの（Interception 連携、アプリでの入力）は quickstart.md の手動の手順で確かめる。

**Organization**: ユーザーストーリーごとに分ける。ただし本ソフトでは US1 が常駐部の土台を作るため、US2〜US5 は US1 の後に進める（「Dependencies」を参照）。

## Format: `[ID] [P?] [Story] Description`

- **[P]**: 並行して進められる（別のファイルで、未完了の作業項目に依存しない）
- **[Story]**: どのユーザーストーリーの作業項目か（US1〜US5）
- 説明には対象のファイルの場所を書く。データの制約は `data-model.md §番号 型.フィールド` の形で参照し、ここには書き写さない

## Path Conventions

plan.md の「Source Code」のとおり。エンジンは `crates/morote-core/`、常駐部は `crates/morote/`、
レイアウト DLL は `kbd/`、配列表は `layouts/nicola.toml`、ビルド補助は `xtask/`。実機検証の使い捨てのコードは `spikes/` に置く。

---

## Phase 1: Setup（共通の準備）

**Purpose**: 開発環境とリポジトリの骨格を作る

- [x] T001 開発環境を整える: rustup で Rust stable（`x86_64-pc-windows-msvc`）を入れ、Visual Studio 2022 以降（または Build Tools 2026）の「C++ によるデスクトップ開発」と Windows SDK を入れて `Include\<版>\um\kbd.h` があることを確かめ、Interception を導入して再起動する（specs/001-nicola-mvp/quickstart.md §1）。確かめた版と場所を docs/handoff.md に記録する
- [x] T002 ワークスペースを作る: Cargo.toml（members = `crates/morote-core`、`crates/morote`、`xtask`、edition 2024、`[workspace.lints]` で clippy の警告を設定）、rust-toolchain.toml（stable）、.gitignore（`target/`、`kbd/generated/`）
- [x] T003 [P] エンジンのクレートを作る: crates/morote-core/Cargo.toml（依存は `serde`、`toml`、`thiserror` だけ。OS に依存するクレートを入れない。原則 II）と crates/morote-core/src/lib.rs（`key`、`jis`、`layout`、`judge`、`encoding`、`config`、`trace`、`chord`、`injected`、`session` の空のモジュール）
- [x] T004 [P] 常駐部のクレートを作る: crates/morote/Cargo.toml（`morote-core`、`clap`（derive）、`anyhow`、`notify`、`tracing`、`tracing-subscriber`、`tracing-appender`。`windows-sys` は `[target.'cfg(windows)'.dependencies]`）と crates/morote/src/main.rs（Windows 以外では「Windows 専用」と表示して終了するだけにし、Linux の CI でもワークスペースがビルドできるようにする）
- [x] T005 [P] ビルド補助を作る: xtask/Cargo.toml、xtask/src/main.rs（サブコマンド `gen-kbd`・`build-kbd` の空の入口）、.cargo/config.toml（`xtask` の別名）
- [x] T006 [P] CI を作る: .github/workflows/ci.yml（Linux: `cargo fmt --check`、`cargo clippy --workspace -- -D warnings`、`cargo test -p morote-core`。Windows: `cargo build --workspace`、`cargo clippy --workspace -- -D warnings`）

---

## Phase 2: Foundational（すべてのストーリーの前提）

**Purpose**: 方式の前提を実機で確かめ（spike）、エンジンの基本の型を作る

**⚠️ CRITICAL**: T016 で S1・S2・S5 のいずれかが不合格なら、方式（research.md R-02・R-03・R-05）を見直してから先に進む。
S8 が不合格でも MVP の方式は変えないが、research.md R-15 の選択肢を MVP の次の優先事項にする。
エンジンの基本の型（T017〜T021）は OS に依存しないので、spike と並行して進めてよい。

### 実機検証（spike、research.md R-12）

- [x] T007 S1: spikes/kbd-min/ に最小の検証用レイアウト DLL（C、`kbd.h`。独自の修飾ビット 1 つと、かなの列だけを持つ）と、`LayerDriver JPN` を書き換えて元に戻す spikes/kbd-min/install.ps1 を作る。Windows 11 で読み込まれるか（メモリ整合性（HVCI）が有効な場合を含む）、`OverrideKeyboard*` の変更が要るか、かなロックが Microsoft IME のかな入力モードに連動するかを確かめる。Mk-2 のソースは流用しない
- [x] T008 S2・S4: spikes/inject/（Rust、`interception.dll` を実行時に読み込む）で「仮想修飾キー押下 → 文字キー押下 → 仮想修飾キー解放」を送り、3 面とも意図した文字になるかを、メモ帳・Edge・Word・Windows Terminal・エクスプローラーで確かめる。キーボードを 2 台つなぎ、押したキーボードと別のキーボードに送っても文字と押下・解放の対応が正しいかも確かめる（research.md R-06）。Teams は開発機に入っていないので、MVP の完成後に Teams のある PC で T052 と一緒に確かめる（2026-12-20 に決定）（T007 に依存）
- [ ] T009 S3: spikes/inject/ を使い、キー操作・言語バーのクリック・ウィンドウ切替で入力モードを変えた直後の打鍵が入力モードどおりになるかを、各操作 20 回程度で確かめる（T008 に依存）
- [x] T010 S5: Mk-2 で濁音の入力時に未確定文字列が確定することを再現し、research.md R-03 の候補 1〜3 を spikes/kbd-min/ で試して、確定が起きない方式を選ぶ。あわせて、PowerShell の英数入力で打鍵のたびに余分な文字（暫定の VK `0x98` などでは「@」）が入らない仮想修飾キーの VK を選ぶ（research.md の S2・S4 の結果）（T008 に依存）。VK の選択は 2026-12-20 に済んだ（`0xC1`・`0xC2`。research.md R-02）。濁音の確定の再現は、起きるアプリが開発機にないので MVP の完成後に T053 で行い、それまでは R-03 の候補 1 を暫定とする
- [ ] T011 [P] S6: 32 ビットのアプリで、spikes/kbd-min/ の DLL による入力が 64 ビットのアプリと同じになるかを確かめ、WOW64 用の DLL が要るかを決める（T007 に依存）
- [ ] T012 [P] S7: spikes/inject/ に計測を加え、`timeBeginPeriod(1)` のもとで `interception_wait_with_timeout` の期限の遅れを 1,000 回以上測り、99 パーセンタイルが 5 ms 以内かを確かめる（Interception だけに依存）
  - 2026-12-21: spike は作らず、製品の詳細ログの `TraceEvent.Timing` を scripts/latency.py で集計して確かめる（T069）。T069 が済んだら完了にする
- [x] T013 [P] S8: クロス署名のドライバを信頼しない新しい方針のもとで Interception が読み込まれるかを確かめる: `Microsoft-Windows-CodeIntegrity/Operational` のイベントログ、評価の期間か強制か、許可リストに入っているか。可能なら、新しく入れた Windows 11 でも導入を試す（research.md R-06）
- [x] T014 [P] S9: spikes/sendinput/ で、`SendInput` のスキャンコード指定（`KEYEVENTF_SCANCODE`）で送った「仮想修飾キー + 文字キー」が、spikes/kbd-min/ の DLL を通って意図した面の文字になるかを確かめる（将来のキーフック型の前提。MVP の合否には関わらない。research.md R-15）（T007 に依存）
- [ ] T015 S1〜S9 の結果を specs/001-nicola-mvp/research.md の R-12 に追記し、R-02・R-03・R-04・R-05・R-06・R-07 の「暫定」とリスクを確定する
  - 2026-12-21: 済んだ検証と製品での確認を R-12 に追記し、R-02・R-05 を確定した（kbd-encoding.md の値も確定。T016）。
    残りは S3（T009）、S5 の確定の再現（T053）、S6（T011）、S7（T069 で代える）。R-03・R-04・R-07 は、これらの結果で確定する
- [x] T016 specs/001-nicola-mvp/contracts/kbd-encoding.md の仮想修飾キーのスキャンコード・修飾ビットと、濁点・半濁点キーの方式を確定値に改める。VK は `0xC1`・`0xC2` に決めた（2026-12-20）。スキャンコードは、Windows が USB キーボード（HID）の入力をスキャンコードに変える表で、どのキーにも使われていないものから選ぶ（今の `0x6B`・`0x6C` は F20・F21 のキーが送る値なので使わない）。濁点用の仮想修飾キー M と濁点・半濁点キーのスキャンコード、M の VK（暫定 `0xDF`）も確定する。値は crates/morote-core/src/encoding.rs の定数を改める（T015 に依存）。2026-12-20 に、スキャンコード（L `0x74`、R `0x75`、M `0x6F`、濁点 `0x62`、半濁点 `0x63`）と修飾ビット（`0x10`・`0x20`・`0x40`）を決めた。残りは T015 の後に、濁点の方式（暫定の R-03 の候補 1）と M の VK を確定として扱うかを決めること

### エンジンの基本の型

- [x] T017 [P] crates/morote-core/src/key.rs に物理キーとキーイベントの型を作る: `PhysicalKey`（data-model.md §1 `PhysicalKey.code`、`PhysicalKey.extended`）、名前とスキャンコードの対応表（位置コード `E01`〜`B11` と `Muhenkan`・`Henkan`・`LeftCtrl`・`RightCtrl`・`Esc`・`F1`〜`F12` など。この 1 か所にだけ定義する）、文字キーか・修飾キー（Shift・Ctrl・Alt・Windows）かの判定、`KeyEvent`（data-model.md §2 `KeyEvent.key`、`KeyEvent.action`、`KeyEvent.time`）。名前とスキャンコードの往復の単体テストを先に書く
- [x] T018 [P] crates/morote-core/src/jis.rs に JIS 配列（OADG 109A）の表を作る: 文字キーごとの英数（Shift なし・あり）。レイアウト DLL の英数の列の唯一の定義になる（FR-012、SC-009）。2026-12-20 に FR-013 を緩めたので、JIS かなの列は外した
- [x] T019 [P] crates/morote-core/src/trace.rs に記録の型を作る: `KeyKind`（data-model.md §10 キーの種類）、`PendingState`、`TraceEvent`（data-model.md §10 `TraceEvent.Input`、`Transition`、`Decision`、`Emit`、`RepeatStopped`、`Injected`、`Timing`。`PhysicalKey` と文字を持つフィールドを置かない）、`TraceSink` トレイト、`NoTrace`（contracts/engine-api.md）
- [x] T020 [P] crates/morote-core/src/config.rs に設定の型と既定値を作る: `Config` と `JudgeConfig`（data-model.md §7 `Config.version`、`Config.judge.time_ms`、`Config.judge.sequential_factor`、`Config.thumb.left`、`Config.thumb.right`、`Config.toggle.keys`、`Config.log.debug`）、`Default` の実装、`DEFAULT_CONFIG_TOML`（contracts/config-file.md の既定の内容）。解析は US4 で作る
- [x] T021 crates/morote-core/tests/common/mod.rs に判定テストの補助関数を作る: contracts/engine-api.md の「テストの形式」の表（時刻・入力・期待する出力）を読み、`Judge` に流して出力を比べる（T017 に依存）

**Checkpoint**: 方式の前提が確定し、エンジンの基本の型がそろった

---

## Phase 3: User Story 1 - 親指シフトで日本語を入力する（Priority: P1）🎯 MVP

**Goal**: NICOLA 配列表どおりに、単独打鍵・同時打鍵でかなが入力される

**Independent Test**: 独自レイアウトを導入して常駐部を起動し、IME をかな入力にしたメモ帳で、配列表どおりに単独打鍵・同時打鍵したかなが入力されることを確かめる（quickstart.md シナリオ 2〜4）

### Tests for User Story 1 ⚠️

> 実装より前に書き、失敗することを確かめる

- [x] T022 [P] [US1] crates/morote-core/tests/judge_table.rs に判定の表形式テストを書く: data-model.md §5 の遷移表の各行に少なくとも 1 件、US1 の受け入れシナリオ 1〜9、FR-001〜FR-010（判定時間ちょうどの境界、t1 = t2 × n の境界、FR-004 で差が等しい場合、連続シフトをしない FR-007、判定待ちのキーのリピートを無視する、同時打鍵の親指キーを離した後のリピートを止める、`consumed` の親指キーの解放を出さない、確定前に来た解放の順序、修飾キー・変換対象外のキーでの確定、押下を受け取っていないキーの解放をそのまま出す（data-model.md §5））。`next_deadline` の値も確かめる
- [x] T023 [P] [US1] crates/morote-core/tests/layout.rs に配列表のテストを書く（SC-001）: NICOLA 規格書と 2018.11 の訂正から書き起こした期待値の表で、全文字キー × 3 面のかな入力の出力を `char_of` で照合する。英数入力では面によらず JIS の英字になること、代替文字が `substitutes` どおりであることも確かめる
- [x] T024 [P] [US1] crates/morote-core/tests/encoding.rs に符号化のテストを書く: contracts/kbd-encoding.md の「文字キー 1 打鍵のストローク列」（3 面、濁音・半濁音の後に濁点・半濁点キーを送る、解放は文字キーだけ、リピートの繰り返し、`Pass` はそのまま）を、全文字キー × 全面で確かめる
- [x] T025 [P] [US1] crates/morote-core/tests/session.rs にセッションのテストを書く: `Active` の状態で、`on_input`・`on_timer` が判定と符号化を通した `RawStroke` を返すこと、`next_deadline` が判定の期限と一致すること（contracts/engine-api.md の「セッション」）
- [x] T026 [P] [US1] crates/morote/tests/kbd_dll.rs にレイアウト DLL の結合テストを書く（`#[cfg(windows)]`）: ビルドした DLL を `LoadLibraryW` で読み込み、`KbdLayerDescriptor` の表をたどって、かなロックあり × 修飾ビットなし・Shift・L・R の文字が `char_of` の通常面・通常面・左・右と一致すること（FR-013、FR-008）、文字キー以外のキーの VK が `kbd106.dll` と同じこと（SC-009）を全キーで確かめる。2026-12-20: 文字キー以外の表は kbd106.dll と同じこと、Ctrl の列が同じこと、仮想修飾キー・濁点キーの割り当ても確かめる。先に `cargo xtask build-kbd` が要る

### Implementation for User Story 1

- [x] T027 [P] [US1] layouts/nicola.toml に NICOLA 配列表を書く: contracts/layout-definition.md の形式で、全文字キー × 3 面、2018.11 の訂正（B01 単独 =「．」、B10 単独 =「・」、D12 単独 =「゛」・シフト =「゜」）を反映し、OS のレイアウトで出せない記号の代替を `substitutes` に書く（FR-015）。規格書は http://nicola.sunicom.co.jp/spec/kikaku.htm（HTTPS は証明書エラーになる）
- [x] T028 [US1] crates/morote-core/src/layout.rs に配列表の読み込みを作る: `include_str!` で layouts/nicola.toml を読み、data-model.md §6 `Layout.name`、`Layout.version`、`Layout.faces`、`Layout.entries`、`Layout.substitutes` の規則（contracts/layout-definition.md の「規則」）を検証する。`nicola()`、`char_of()`、全角ひらがな → 半角カタカナと濁音・半濁音の分解を作り、T023 を通す（T017、T018、T027 に依存）
- [x] T029 [US1] crates/morote-core/src/judge.rs に判定の状態機械を作る: data-model.md §4 `Output`、§5 `Judge.pending`（最大 2 キー）、`Judge.held`、`Judge.modifiers` と遷移表のとおりに `new`・`on_event`・`on_timer`・`next_deadline`・`flush` を実装し（contracts/engine-api.md）、T022 を通す。出力バッファは呼び出し側のものを使い、キー処理の経路でメモリ確保を繰り返さない（T017、T019、T020、T021 に依存）
- [x] T030 [US1] crates/morote-core/src/encoding.rs に符号化を作る: T016 で確定した仮想修飾キー・濁点キーの値（この 1 か所にだけ定義する）、`RawStroke`、`Encoder::encode` を実装し、T024 を通す（T016、T028 に依存）。2026-12-20 に暫定の値で作った。T016 で値が決まったら、encoding.rs の定数だけを改める
- [x] T031 [US1] xtask/src/gen_kbd.rs に `cargo xtask gen-kbd` を作る: `layout`・`jis`・`encoding` から、レイアウト DLL のデータ表（kbd/generated/kbd_tables.h。contracts/kbd-encoding.md の「レイアウト DLL の列」のとおり）と docs/substitutes.md（代替文字の一覧）を生成する（T028、T030 に依存）。2026-12-20: 文字キー以外の表は、本ソフトのデータとして xtask/src/jis106.rs に書いた（kbd106.dll の書き出しや Microsoft のサンプルのソースは使わない）。`cargo xtask check-docs` で docs/substitutes.md の一致を確かめる
- [x] T032 [P] [US1] kbd/kbdmorote.c・kbd/kbdmorote.def・kbd/kbdmorote.rc にレイアウト DLL の骨格を手で書く: `KbdLayerDescriptor`、`aVkToBits`（独自の修飾ビット）、`CharModifiers`・`aModification`（英数では L / R を英数の列に割り当てる。かなでは修飾なしと Shift を NICOLA の通常面の列に割り当てる）、文字キー以外の VK は `kbd106.dll` と同じにする。`kbd.h` と Microsoft の keyboard layout samples を参考にし、Mk-2 のソースは流用しない（T016 に依存）
- [x] T033 [US1] xtask/src/build_kbd.rs に `cargo xtask build-kbd` を作る: `cc` クレートで MSVC を見つけ、x64 の kbdmorote.dll を target/kbd/ にビルドする（T011 で WOW64 用が要ると決まった場合は x86 版も）。T026 を通す（T031、T032 に依存）。2026-12-20: x64 版だけ。rc.exe と link.exe には、cc が cl.exe 用に整えた環境変数を渡す
- [x] T034 [US1] crates/morote-core/src/session.rs に `Session` を作る: `Judge` と `Encoder` をまとめ、`new`・`on_input`・`on_timer`・`next_deadline` を実装する（この段階では状態は `Active` だけ）。T025 を通す（research.md R-14、data-model.md §8）（T029、T030 に依存）
- [x] T035 [P] [US1] crates/morote/src/backend.rs に入出力の方式のトレイト `InputBackend` を作る: 方式を開く（失敗の理由を「DLL がない」「ドライバがない」などで返す）、ループ全体を動かす `run`（`Session` と設定のチャネルを受け取り、終了の理由を返す）。Interception の型を出さない（research.md R-14）。2026-12-20: 開けなかった理由は「DLL がない」「関数がない」「ドライバが読み込まれていない」の 3 つで、それぞれに対処の案内を付けた（FR-027）。停止の要求は `RunContext::stop` で渡す
- [x] T036 [P] [US1] crates/morote/src/interception.rs に Interception の連携を作る: `LoadLibraryW` / `GetProcAddress` で research.md R-06 の 7 関数を読み込み、コンテキストを `Drop` で破棄する安全な包み、`RawStroke` と Interception のストロークの相互変換を作る。`unsafe` には SAFETY のコメントを付ける。2026-12-20: DLL は実行ファイルと同じフォルダから `LoadLibraryExW`（依存先は DLL のフォルダと System32 だけから探す）で読み込む。E1 付きなどエンジンが扱えないストロークは変換せずに素通しにする（T038）。本物の DLL での確認は `MOROTE_INTERCEPTION_DLL` を入れて `--ignored` で動かす
- [x] T037 [P] [US1] crates/morote/src/layout_install.rs にレイアウトの導入・削除・検出を作る: research.md R-05 のとおり（DLL を System32 に置く、元の `LayerDriver JPN` を `HKLM\SOFTWARE\Morote` の `OriginalLayerDriver` に保存（導入済みなら上書きしない）、削除時に戻して DLL を `MOVEFILE_DELAY_UNTIL_REBOOT` で消す、`MapVirtualKeyExW` で有効かを検出する）。T015 で `OverrideKeyboard*` の変更が要ると決まった場合はそれも行う。管理者権限がなければ終了コード 5。2026-12-20: `OverrideKeyboard*` も設定し、元の値を保存して削除のときに戻す（R-05）。判断の部分は `Store` 越しにレジストリを読み書きし、メモリ上の偽物で自動テストする。本物のレジストリへの書き込みは T040 で確かめる
- [x] T038 [US1] crates/morote/src/interception.rs に Interception 版の `InputBackend` を作る: 起動時に `timeBeginPeriod(1)`、全キーボードにフィルタを設定し、`Session::next_deadline` までの時間（切り上げ。なければ無限）で `interception_wait_with_timeout` を待つ。受け取った直後の時刻をマイクロ秒で `Session::on_input` に、期限で `Session::on_timer` に渡し、返された `RawStroke` を直近に受け取ったキーボードに送る（research.md R-07。出力バッファは再利用する）（T034、T035、T036 に依存）。2026-12-20: Ctrl+C では停止の印を立て、次にストロークを受け取ったとき（Ctrl+C のキーを離したとき）にフィルタを外して戻る。期限がないときは無限に待つ（R-07）。E1 付きなどエンジンが扱えないストロークはそのまま送る
- [x] T039 [US1] crates/morote/src/resident.rs と crates/morote/src/main.rs に起動の手順とコマンドラインを作る: resident.rs は既定の設定で `Session` を作り、入出力の方式を選んで（MVP は Interception 版だけ）`run` する。main.rs は contracts/cli.md の `run`（引数なしも同じ）・`--config`・`layout install`・`layout uninstall` と終了コード 0〜5（T037、T038 に依存）。2026-12-20: Ctrl+C の処理は、ループが 2 秒以内に戻らなければ既定の処理（プロセスの終了）に任せる（終了すれば Interception のフィルタも外れる）。設定ファイル（T056）と設定の切替（T057）ができるまでは既定の設定で動く
- [x] T040 [US1] quickstart.md §3 の手順でビルド・導入し、シナリオ 2〜4 を実行して結果を specs/001-nicola-mvp/checklists/manual-results.md に記録する。2026-12-20: 結果は checklists/manual-results.md。最上段の記号の割り当てを追加した（spec.md の Session 2026-12-20）

**Checkpoint**: 親指シフトでかなが入力できる（緊急脱出は US2 で作るため、それまでは Ctrl+C か強制終了で止める）

---

## Phase 4: User Story 2 - 有効・無効を切り替え、異常時に脱出する（Priority: P1）

**Goal**: 切替のキー操作で素通しと変換を切り替えられ、緊急脱出で押されたままのキーを残さずに必ず通常の入力に戻れる

**Independent Test**: 切替のキー操作で素通しになり、もう一度で変換に戻ること、文字キーを押したまま緊急脱出すると常駐部が終了して押されたままのキーが残らないことを確かめる（quickstart.md シナリオ 1、9〜11）

### Tests for User Story 2 ⚠️

- [x] T041 [P] [US2] crates/morote-core/src/chord.rs の単体テストを書く: 緊急脱出（`LeftCtrl + RightCtrl + Esc`、固定）と切替（data-model.md §7 `Config.toggle.keys`）の同時押しの検出。押す順序によらないこと、余分なキーが混じったときの扱い、キーリピートで二重に検出しないこと、操作を成立させた最後のキーの押下と解放を握りつぶし、それより前に押したキーの解放は握りつぶさないこと（FR-024、data-model.md §8）
- [x] T042 [P] [US2] crates/morote-core/src/injected.rs の単体テストを書く: 送った押下と解放の記録（data-model.md §8 `Session.injected_down`）と、一括解放で記録中のキーの解放がすべて作られること
- [x] T043 [US2] crates/morote-core/tests/session.rs に状態のテストを加える: 切替で判定待ちのキーを確定してから `Bypassed` になり、以後はそのまま出力すること、もう一度で `Active` に戻ること、緊急脱出で一括解放のストロークと `Control::Exit` が返ること（設定の内容によらない。FR-024）、切替・緊急脱出の最後のキー（F12・Esc）が出力されないこと、`release_all` で `Failsafe` になり以後はそのまま出力すること（FR-025）、`Bypassed` に移るときに送ったまま解放していないキーが解放されること

### Implementation for User Story 2

- [x] T044 [US2] crates/morote-core/src/chord.rs にキー操作の検出と、操作に使ったキーの握りつぶしを作る（research.md R-11、data-model.md §8）。T041 を通す
- [x] T045 [US2] crates/morote-core/src/injected.rs に送った押下の記録と一括解放を作る（data-model.md §8 `Session.injected_down`）。T042 を通す
- [x] T046 [US2] crates/morote-core/src/session.rs に状態を加える: data-model.md §8 の `Active` / `Bypassed` / `Failsafe`、キー操作の検出、送った押下の記録、`release_all`、`Control::Exit`。T043 を通す（T044、T045 に依存）
- [x] T047 [US2] crates/morote/src/interception.rs と crates/morote/src/resident.rs に終了の処理を作る: `Control::Exit` を受けたら一括解放のストロークを送ってからフィルタを外し、コンテキストを破棄して終了コード 0 で終わる（FR-024）。`SetConsoleCtrlHandler` で Ctrl+C を受けたら `release_all` してから同じ手順で終わる。パニックフックで `release_all` のストロークを送って素通しにする（FR-025）（T046 に依存）。2026-12-21: パニックフックではなく、セッションの処理ごとに `catch_unwind` で受ける（`interception::guarded`）。途中まで作ったストロークは捨て、送ったキーを解放して `Failsafe` にする
- [x] T048 [US2] quickstart.md のシナリオ 1、9〜11 を実行し、結果を specs/001-nicola-mvp/checklists/manual-results.md に記録する（SC-005）。2026-12-21: すべて期待どおり

**Checkpoint**: 安全に止められる。ここから日常の入力で試してよい

---

## Phase 5: User Story 3 - 入力モードとずれずに入力する（Priority: P1）

**Goal**: 英数・かなをどの方法で切り替えても、出力が実際の入力モードに従う

**Independent Test**: 複数のアプリで入力モードをキー操作・マウス操作・ウィンドウ切替で変え、直後の打鍵が入力モードどおりになることを確かめる（quickstart.md シナリオ 4〜6）

### Tests for User Story 3 ⚠️

- [x] T049 [US3] crates/morote/tests/kbd_dll.rs に英数入力のテストを加える: かなロックなしでは修飾ビット L / R の有無によらず `jis` の英字・記号になること、Shift ありでは Shift 側になること、濁点・半濁点キーが英数で何も出さないこと（FR-012、FR-008）（T033 に依存）
- [x] T050 [P] [US3] crates/morote-core/tests/judge_table.rs に、判定が入力モードに依存しないことを示すテストを加える: 同じ入力列を何度流しても常に同じ出力になること（FR-011。`Judge` が入力モードを受け取らないことは API の形で保証する）

### Implementation for User Story 3

- [x] T051 [US3] T049 が失敗した場合に kbd/kbdmorote.c の `aModification` か xtask/src/gen_kbd.rs を直して T049 を通す。通っていれば、確認したことを specs/001-nicola-mvp/checklists/manual-results.md に記録する

- [ ] T052 [US3] SC-008 の手動検証: メモ帳・Edge・Word・Teams・Windows Terminal・エクスプローラーで、入力モードの切替（キー操作、マウス操作）とウィンドウ切替を各 100 回行い、直後の打鍵のモードずれが 0 件であることを確かめて specs/001-nicola-mvp/checklists/manual-results.md に記録する Teams は開発機に入っていないので、MVP の完成後に Teams のある PC で確かめる。T008 で後に回した S4 の Teams の分（Mk-2 で起きた「不審な挙動」が起きないか）も、ここで確かめる。2026-12-21: 開発機では行わず、別の PC で行うまで後に回す
- [x] T053 [US3] SC-010 の手動検証: 同じ 6 アプリで、NICOLA 配列表の全濁音・半濁音を含む文を入力し、未確定文字列の途中の確定と意図しない文字が 0 件であることを確かめて specs/001-nicola-mvp/checklists/manual-results.md に記録する。濁音で未確定文字列が確定する現象が起きるアプリ（開発機にはない）のある PC で行い、暫定の R-03 の候補 1 で確定が起きたら、候補 2・3 を試して方式を見直す（T010 から移した。2026-12-20）。2026-12-21: 開発機では行わず、別の PC で行うまで後に回す。2026-12-22: 確定が起きなくなっていると利用者から報告があり、候補 1 で確定した

**Checkpoint**: P1 のストーリーがすべてそろった（MVP の中核）

---

## Phase 6: User Story 4 - 設定ファイルを編集して即座に反映する（Priority: P2）

**Goal**: 設定ファイルを保存するだけで、再起動なしに 1 秒以内に反映される

**Independent Test**: 常駐部の動作中に判定時間や親指キーを変えて保存し、1 秒以内に新しい挙動になることを確かめる（quickstart.md シナリオ 7、8）

### Tests for User Story 4 ⚠️

- [x] T054 [P] [US4] crates/morote-core/tests/config.rs に設定の解析のテストを書く: `DEFAULT_CONFIG_TOML` が既定値になること、各項目の検証の境界（data-model.md §7 `Config.version`、`Config.judge.time_ms`、`Config.judge.sequential_factor`、`Config.thumb.left`、`Config.thumb.right`、`Config.toggle.keys`、`Config.log.debug`。`Config.toggle.keys` は緊急脱出のキーをすべて含む設定と、緊急脱出のキーの一部だけの設定がどちらも誤りになること）、項目の省略は既定値になること、知らない表・項目は誤りになること、物理キー名の誤り、BOM の有無、誤りに行番号・列番号と日本語の説明が付くこと（contracts/config-file.md の「規則」、FR-021）
- [x] T055 [P] [US4] crates/morote-core/tests/session.rs に設定の切替のテストを加える: 判定待ちのキーがあるときに `apply_config` すると、先に確定してから新しい判定時間・親指キーで判定すること、新しい切替のキー操作が効くこと（FR-022）

### Implementation for User Story 4

- [x] T056 [US4] crates/morote-core/src/config.rs に `parse_config` と `ConfigError` を作り、T054 を通す（contracts/engine-api.md）
- [x] T057 [US4] crates/morote-core/src/judge.rs と crates/morote-core/src/session.rs に設定の切替を作る: `Judge` は `flush` してから新しい `JudgeConfig`（data-model.md §5 `Judge.config`）にし、`Session::apply_config` はキー操作の検出にも新しい設定を渡す。T055 を通す
- [x] T058 [US4] crates/morote/src/watcher.rs に設定ファイルの監視を作る: research.md R-09 のとおり、`notify` でフォルダを監視し、通知が 100 ms 来なくなってから読み、解析できなければ 200 ms 後に読み直し、有効な設定だけをチャネルで送る。誤りは WARN で行番号と内容をログに記録する
- [x] T059 [US4] crates/morote/src/resident.rs と crates/morote/src/main.rs で設定を使う: 起動時に `%APPDATA%\Morote\config.toml`（`--config` で変更可）を読み、なければフォルダと既定のファイルを作る（FR-019）。起動時に誤りがあれば既定値で動く。動作中は、入出力の方式がチャネルの新しい設定を次に起きたときに `Session::apply_config` で反映する（T056〜T058 に依存）。2026-12-21: 新しい設定は、ループが起きたとき（ストロークの受信か期限）に反映する。内容が直前と同じなら送らない
- [x] T060 [US4] quickstart.md のシナリオ 7、8 を実行し、保存から反映までが 1 秒以内であること（SC-003）を specs/001-nicola-mvp/checklists/manual-results.md に記録する

**Checkpoint**: 判定時間と親指キーを利用者が調整できる

---

## Phase 7: User Story 5 - 状態とエラーを確認する（Priority: P3）

**Goal**: 起動・設定反映・エラーがログに残り、未導入のときは案内が出る。詳細レベルでは、キーを特定できない形で判定の状態遷移が記録される

**Independent Test**: 設定の正常な変更と誤った変更がログに記録されること、未導入の案内と終了コード、詳細ログにキー名・文字が出ないことを確かめる（quickstart.md シナリオ 12、13、15）

### Tests for User Story 5 ⚠️

- [x] T061 [P] [US5] crates/morote-core/tests/trace_privacy.rs に記録の検査を書く（SC-011）: 記録を集める `TraceSink` を渡し、NICOLA 配列表の全文字キーを単独打鍵・左右の同時打鍵・リピートで打鍵して、記録の `Debug` 文字列に位置コード・キー名・スキャンコード（16 進・10 進）・配列表の文字が 1 件も現れないことと、記録が空でないことを確かめる

### Implementation for User Story 5

- [x] T062 [US5] crates/morote-core/src/judge.rs に状態遷移の記録を加える: data-model.md §5 の遷移表の遷移ごとに data-model.md §10 `TraceEvent.Input`、`Transition`、`Decision`（適用した規則、t1・t2・t3、結果、面）、`Emit`、`RepeatStopped` を `TraceSink` に渡す。キーは `KeyKind` に変換してから入れる。T061 を通す
- [x] T063 [US5] crates/morote/src/logging.rs にログを作る: research.md R-10 のとおり、`%LOCALAPPDATA%\Morote\logs\` に日ごとのファイル（7 日分）、`non_blocking` で書き、コンソールから起動したときは標準エラー出力にも出す。`log.debug` が真のときは `TraceEvent` を DEBUG で書く `TraceSink` を、偽のときは `NoTrace` を渡す（data-model.md §7 `Config.log.debug`）。設定の再読み込みで切り替える
- [x] T064 [US5] crates/morote/src/resident.rs と crates/morote/src/main.rs に記録と起動時の確認を加える: data-model.md §9 の出来事（起動・終了（版と設定ファイルの場所）、設定の反映、回復不能なエラー）をログに記録し、`Session` が詳細レベルで `TraceEvent.Injected`（送ったまま解放していないキーの数）を記録するようにする（crates/morote-core/src/session.rs）。Interception 版は詳細レベルで `TraceEvent.Timing`（期限からの遅れ、処理時間）を記録する（crates/morote/src/interception.rs）。`interception.dll` がない・コンテキストを作れないときは案内を出して終了コード 3、独自レイアウトが有効でないときは終了コード 4（レジストリは導入済みで読み込まれていなければ「再起動が必要」と案内する）（FR-027、contracts/cli.md）（T063 に依存）
- [x] T065 [US5] quickstart.md のシナリオ 12、13、15 を実行し、結果を specs/001-nicola-mvp/checklists/manual-results.md に記録する

**Checkpoint**: すべてのユーザーストーリーがそろった

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: 文書、ライセンス、性能と安定性の確認

- [x] T066 [P] README.md に利用者向けの手順を書く: Interception の導入、`morote layout install`、Microsoft IME をかな入力にする設定、起動、切替と緊急脱出のキー操作、ログオン時に自動起動する手動の設定、削除の手順
- [x] T067 [P] THIRD-PARTY-NOTICES.md と licenses/interception/ に、Interception の LGPL-3.0 の本文・ソースの入手先と「非商用のみ無償で、商用利用には Interception の商用ライセンスが必要」という注意を置く（spec.md の Assumptions、憲章 技術的制約）
- [x] T068 [P] .github/workflows/ci.yml に、`cargo xtask gen-kbd` で生成した docs/substitutes.md がリポジトリ内のものと一致することの確認を加える
  - T066（2026-12-21）: README には概要を書き、くわしい手順は docs/install.md に置いた（ログオン時の自動起動の節を追加）。
  - T067（2026-12-21）: Interception は同梱しない（docs/versioning.md）ので、LGPL-3.0 の本文は置かず、THIRD-PARTY-NOTICES.md に入手先と利用条件の注意を書いた。
    代わりに、`morote.exe` に組み込まれる Rust のクレートのライセンスの本文を `cargo xtask notices` で生成して載せ、リリースの zip にも入れた。
  - T068（2026-12-21）: CI の `cargo xtask check-docs`（T026 の後に追加）が docs/substitutes.md を確かめている。THIRD-PARTY-NOTICES.md の確認も加えた。
- [ ] T069 SC-002 と SC-007 の確認: 単独打鍵と同時打鍵の確定の遅延を、詳細ログ（`log.debug = true`）の `TraceEvent.Timing` で測る。判定はそろった時点・期限の時刻で確定するので、遅延は「期限からの遅れ + 処理時間」になる。これを集計する小さなスクリプトを scripts/latency.py に作り、99 パーセンタイルが 5 ms 以内であること（SC-002）を確かめる。アイドル時の CPU 使用率（quickstart.md シナリオ 14）を確かめて specs/001-nicola-mvp/checklists/manual-results.md に記録する
- [ ] T070 SC-004 の確認: 30 分間の通常のタイピングで、取りこぼし・重複・押されたままのキーが 0 件であることを、詳細ログの `TraceEvent.Injected` の推移とあわせて確かめ、specs/001-nicola-mvp/checklists/manual-results.md に記録する
- [ ] T071 quickstart.md の全シナリオを通しで実行し、結果を specs/001-nicola-mvp/checklists/manual-results.md にまとめ、docs/handoff.md の状態を更新する。SC-006（既存の親指シフトソフトからの乗り換えが 15 分以内）は、開発者自身が親指の友 Mk-2 から乗り換えて判定時間・親指キーを調整し、普段どおり入力できるまでの時間を記録する

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup（Phase 1）**: 依存なし。T001 を最初に行う
- **Foundational（Phase 2）**: Setup の後。spike（T007〜T016）とエンジンの基本の型（T017〜T021）は並行してよい。T016 が終わるまで符号化・DLL・常駐部（T030 以降）に進まない
- **US1（Phase 3）**: Foundational の後。エンジンの `Session` と常駐部の土台（`InputBackend`、Interception 版、コマンドライン、導入）を作る
- **US2（Phase 4）**: エンジン側（chord・injected・session の状態）は US1 の `Session`（T034）の後。終了の処理は US1 の Interception 版（T038）の後。日常の入力で試す前に終える
- **US3（Phase 5）**: US1 のレイアウト DLL（T033）と US2 の後
- **US4（Phase 6）**: 設定の解析（T054・T056）は Foundational の後ならいつでもよい。設定の切替（T055・T057）は US1 の `Session`（T034）の後。常駐部側（T058〜T059）は US1 の後
- **US5（Phase 7）**: エンジン側（T061〜T062）は T029 の後ならいつでもよい。常駐部側（T063〜T064）は US1 の後
- **Polish（Phase 8）**: すべてのストーリーの後

### User Story Dependencies

- **US1（P1）**: Foundational のみに依存
- **US2（P1）**: US1 の `Session` と Interception 版に依存（どちらも拡張する）
- **US3（P1）**: US1 の DLL に依存。新しい実装はほぼなく、方式の正しさを確かめるストーリー
- **US4（P2）**: 設定の解析は独立。設定の切替は US1 の `Session` に依存。常駐部側は US1 に依存
- **US5（P3）**: エンジン側は US1 の判定（T029）に依存。常駐部側は US1 に依存

### Within Each User Story

- テストを先に書き、失敗することを確かめてから実装する（憲章 原則 III）
- エンジン（`morote-core`）→ レイアウト DLL → 常駐部 → 手動検証の順
- 同じファイルを変える作業項目（`judge.rs`、`session.rs`、`interception.rs`、`resident.rs`、`judge_table.rs`、`tests/session.rs`、`kbd_dll.rs`）は並行しない

### Parallel Opportunities

- Setup: T003〜T006
- Foundational: spike の T011・T012・T013・T014 と、エンジンの基本の型 T017〜T020
- US1: テスト T022〜T026、実装の T027・T032・T035・T036・T037
- US2: テスト T041・T042
- US4・US5 のエンジン側（T054〜T057、T061〜T062）は、US1 の常駐部の作業と並行できる
- Polish: T066〜T068

---

## Parallel Example: User Story 1

```text
# テストを並行して書く:
T022 crates/morote-core/tests/judge_table.rs
T023 crates/morote-core/tests/layout.rs
T024 crates/morote-core/tests/encoding.rs
T025 crates/morote-core/tests/session.rs
T026 crates/morote/tests/kbd_dll.rs

# 互いに依存しない実装を並行して進める:
T027 layouts/nicola.toml
T032 kbd/kbdmorote.c・.def・.rc
T035 crates/morote/src/backend.rs
T036 crates/morote/src/interception.rs
T037 crates/morote/src/layout_install.rs
```

---

## Implementation Strategy

### MVP First（US1 → US2 → US3）

1. Phase 1: Setup
2. Phase 2: Foundational。spike の結果で方式を確定する（不合格なら方式を見直す）
3. Phase 3: US1。メモ帳で親指シフトのかなが入力できることを確かめる
4. Phase 4: US2。安全に止められることを確かめてから、日常の入力で試す
5. Phase 5: US3。6 アプリでモードずれと濁音の確定がないことを確かめる
6. **ここで止めて評価する**: P1 のストーリーがそろえば、判定時間は既定値のままでも親指シフトの入力に使える

### Incremental Delivery

1. Setup + Foundational → 方式の確定
2. US1 + US2 + US3 → 使える最小限（MVP の中核）
3. US4 → 判定時間・親指キーを調整できる
4. US5 → ログと案内、詳細ログで誤判定を調べられる
5. Polish → 文書・ライセンス・性能の確認を終えて MVP の完成

---

## Notes

- [P] は別のファイルで、未完了の作業項目に依存しないもの
- [Story] は作業項目とユーザーストーリーの対応
- 作業項目ごと、または論理的なまとまりごとにコミットする
- 各 Checkpoint で止めて、そのストーリーを単独で確かめられる
- spike のコード（`spikes/`）は検証用で、製品のコードに流用しない。結果は research.md に残す
