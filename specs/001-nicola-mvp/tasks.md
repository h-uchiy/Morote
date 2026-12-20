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

plan.md の「Source Code」のとおり。エンジンは `crates/kasane-core/`、常駐部は `crates/kasane/`、
レイアウト DLL は `kbd/`、配列表は `layouts/nicola.toml`、ビルド補助は `xtask/`。実機検証の使い捨てのコードは `spikes/` に置く。

---

## Phase 1: Setup（共通の準備）

**Purpose**: 開発環境とリポジトリの骨格を作る

- [ ] T001 開発環境を整える: rustup で Rust stable（`x86_64-pc-windows-msvc`）を入れ、Visual Studio 2022 の「C++ によるデスクトップ開発」と Windows SDK を入れて `Include\<版>\um\kbd.h` があることを確かめ、Interception を導入して再起動する（specs/001-nicola-mvp/quickstart.md §1）。確かめた版と場所を docs/handoff.md に記録する
- [ ] T002 ワークスペースを作る: Cargo.toml（members = `crates/kasane-core`、`crates/kasane`、`xtask`、edition 2024、`[workspace.lints]` で clippy の警告を設定）、rust-toolchain.toml（stable）、.gitignore（`target/`、`kbd/generated/`）
- [ ] T003 [P] エンジンのクレートを作る: crates/kasane-core/Cargo.toml（依存は `serde`、`toml`、`thiserror` だけ。OS に依存するクレートを入れない。原則 II）と crates/kasane-core/src/lib.rs（`key`、`jis`、`layout`、`judge`、`encoding`、`config`、`trace` の空のモジュール）
- [ ] T004 [P] 常駐部のクレートを作る: crates/kasane/Cargo.toml（`kasane-core`、`clap`（derive）、`anyhow`、`notify`、`tracing`、`tracing-subscriber`、`tracing-appender`。`windows-sys` は `[target.'cfg(windows)'.dependencies]`）と crates/kasane/src/main.rs（Windows 以外では「Windows 専用」と表示して終了するだけにし、Linux の CI でもワークスペースがビルドできるようにする）
- [ ] T005 [P] ビルド補助を作る: xtask/Cargo.toml、xtask/src/main.rs（サブコマンド `gen-kbd`・`build-kbd` の空の入口）、.cargo/config.toml（`xtask` の別名）
- [ ] T006 [P] CI を作る: .github/workflows/ci.yml（Linux: `cargo fmt --check`、`cargo clippy --workspace -- -D warnings`、`cargo test -p kasane-core`。Windows: `cargo build --workspace`、`cargo clippy --workspace -- -D warnings`）

---

## Phase 2: Foundational（すべてのストーリーの前提）

**Purpose**: 方式の前提を実機で確かめ（spike）、エンジンの基本の型を作る

**⚠️ CRITICAL**: T014 で S1・S2・S5 のいずれかが不合格なら、方式（research.md R-02・R-03・R-05）を見直してから先に進む。
エンジンの基本の型（T015〜T019）は OS に依存しないので、spike と並行して進めてよい。

### 実機検証（spike、research.md R-12）

- [ ] T007 S1: spikes/kbd-min/ に最小の検証用レイアウト DLL（C、`kbd.h`。独自の修飾ビット 1 つと、かなの列だけを持つ）と、`LayerDriver JPN` を書き換えて元に戻す spikes/kbd-min/install.ps1 を作る。Windows 11 で読み込まれるか（メモリ整合性（HVCI）が有効な場合を含む）、`OverrideKeyboard*` の変更が要るか、かなロックが Microsoft IME のかな入力モードに連動するかを確かめる。Mk-2 のソースは流用しない
- [ ] T008 S2・S4: spikes/inject/（Rust、`interception.dll` を実行時に読み込む）で「仮想修飾キー押下 → 文字キー押下 → 仮想修飾キー解放」を送り、3 面とも意図した文字になるかを、メモ帳・Edge・Word・Teams・Windows Terminal・エクスプローラーで確かめる。Teams で Mk-2 に起きる「不審な挙動」の内容も調べる（T007 に依存）
- [ ] T009 S3: spikes/inject/ を使い、キー操作・言語バーのクリック・ウィンドウ切替で入力モードを変えた直後の打鍵が入力モードどおりになるかを、各操作 20 回程度で確かめる（T008 に依存）
- [ ] T010 S5: Mk-2 で濁音の入力時に未確定文字列が確定することを再現し、research.md R-03 の候補 1〜3 を spikes/kbd-min/ で試して、確定が起きない方式を選ぶ（T008 に依存）
- [ ] T011 [P] S6: 32 ビットのアプリで、spikes/kbd-min/ の DLL による入力が 64 ビットのアプリと同じになるかを確かめ、WOW64 用の DLL が要るかを決める（T007 に依存）
- [ ] T012 [P] S7: spikes/inject/ に計測を加え、`timeBeginPeriod(1)` のもとで `interception_wait_with_timeout` の期限の遅れを 1,000 回以上測り、99 パーセンタイルが 5 ms 以内かを確かめる（Interception だけに依存）
- [ ] T013 S1〜S7 の結果を specs/001-nicola-mvp/research.md の R-12 に追記し、R-02・R-03・R-04・R-05・R-07 の「暫定」を確定する
- [ ] T014 specs/001-nicola-mvp/contracts/kbd-encoding.md の仮想修飾キーのスキャンコード・VK・修飾ビットと、濁点・半濁点キーの方式を確定値に改める（T013 に依存）

### エンジンの基本の型

- [ ] T015 [P] crates/kasane-core/src/key.rs に物理キーとキーイベントの型を作る: `PhysicalKey`（data-model.md §1 `PhysicalKey.code`、`PhysicalKey.extended`）、名前とスキャンコードの対応表（位置コード `E01`〜`B11` と `Muhenkan`・`Henkan`・`LeftCtrl`・`RightCtrl`・`Esc`・`F1`〜`F12` など。この 1 か所にだけ定義する）、文字キーか・修飾キー（Shift・Ctrl・Alt・Windows）かの判定、`KeyEvent`（data-model.md §2 `KeyEvent.key`、`KeyEvent.action`、`KeyEvent.time`）。名前とスキャンコードの往復の単体テストを先に書く
- [ ] T016 [P] crates/kasane-core/src/jis.rs に JIS 配列（OADG 109A）の表を作る: 文字キーごとの英数（Shift なし・あり）とかな（Shift なし・あり）。レイアウト DLL の英数の列と修飾なしの列の唯一の定義になる（FR-012、FR-013、SC-009）
- [ ] T017 [P] crates/kasane-core/src/trace.rs に記録の型を作る: `KeyKind`（data-model.md §10 キーの種類）、`PendingState`、`TraceEvent`（data-model.md §10 `TraceEvent.Input`、`Transition`、`Decision`、`Emit`、`RepeatStopped`、`Injected`。`PhysicalKey` と文字を持つフィールドを置かない）、`TraceSink` トレイト、`NoTrace`（contracts/engine-api.md）
- [ ] T018 [P] crates/kasane-core/src/config.rs に設定の型と既定値を作る: `Config` と `JudgeConfig`（data-model.md §7 `Config.version`、`Config.judge.time_ms`、`Config.judge.sequential_factor`、`Config.thumb.left`、`Config.thumb.right`、`Config.toggle.keys`、`Config.log.debug`）、`Default` の実装、`DEFAULT_CONFIG_TOML`（contracts/config-file.md の既定の内容）。解析は US4 で作る
- [ ] T019 crates/kasane-core/tests/common/mod.rs に判定テストの補助関数を作る: contracts/engine-api.md の「テストの形式」の表（時刻・入力・期待する出力）を読み、`Judge` に流して出力を比べる（T015 に依存）

**Checkpoint**: 方式の前提が確定し、エンジンの基本の型がそろった

---

## Phase 3: User Story 1 - 親指シフトで日本語を入力する（Priority: P1）🎯 MVP

**Goal**: NICOLA 配列表どおりに、単独打鍵・同時打鍵でかなが入力される

**Independent Test**: 独自レイアウトを導入して常駐部を起動し、IME をかな入力にしたメモ帳で、配列表どおりに単独打鍵・同時打鍵したかなが入力されることを確かめる（quickstart.md シナリオ 2〜4）

### Tests for User Story 1 ⚠️

> 実装より前に書き、失敗することを確かめる

- [ ] T020 [P] [US1] crates/kasane-core/tests/judge_table.rs に判定の表形式テストを書く: data-model.md §5 の遷移表の各行に少なくとも 1 件、US1 の受け入れシナリオ 1〜9、FR-001〜FR-010（判定時間ちょうどの境界、t1 = t2 × n の境界、FR-004 で差が等しい場合、連続シフトをしない FR-007、判定待ちのキーのリピートを無視する、同時打鍵の親指キーを離した後のリピートを止める、`consumed` の親指キーの解放を出さない、確定前に来た解放の順序、修飾キー・変換対象外のキーでの確定）。`next_deadline` の値も確かめる
- [ ] T021 [P] [US1] crates/kasane-core/tests/layout.rs に配列表のテストを書く（SC-001）: NICOLA 規格書と 2018.11 の訂正から書き起こした期待値の表で、全文字キー × 3 面のかな入力の出力を `char_of` で照合する。英数入力では面によらず JIS の英字になること、代替文字が `substitutes` どおりであることも確かめる
- [ ] T022 [P] [US1] crates/kasane-core/tests/encoding.rs に符号化のテストを書く: contracts/kbd-encoding.md の「文字キー 1 打鍵のストローク列」（3 面、濁音・半濁音の後に濁点・半濁点キーを送る、解放は文字キーだけ、リピートの繰り返し、`Pass` はそのまま）を、全文字キー × 全面で確かめる
- [ ] T023 [P] [US1] crates/kasane/tests/kbd_dll.rs にレイアウト DLL の結合テストを書く（`#[cfg(windows)]`）: ビルドした DLL を `LoadLibraryW` で読み込み、`KbdLayerDescriptor` の表をたどって、かなロックあり × 修飾ビット N / L / R の文字が `char_of` と一致すること、修飾ビットなしの列が `jis` の表と一致すること（SC-009）を全文字キーで確かめる

### Implementation for User Story 1

- [ ] T024 [P] [US1] layouts/nicola.toml に NICOLA 配列表を書く: contracts/layout-definition.md の形式で、全文字キー × 3 面、2018.11 の訂正（B01 単独 =「．」、B10 単独 =「・」、D12 単独 =「゛」・シフト =「゜」）を反映し、OS のレイアウトで出せない記号の代替を `substitutes` に書く（FR-015）。規格書は http://nicola.sunicom.co.jp/spec/kikaku.htm（HTTPS は証明書エラーになる）
- [ ] T025 [US1] crates/kasane-core/src/layout.rs に配列表の読み込みを作る: `include_str!` で layouts/nicola.toml を読み、data-model.md §6 `Layout.faces`、`Layout.entries`、`Layout.substitutes` の規則（contracts/layout-definition.md の「規則」）を検証する。`nicola()`、`char_of()`、全角ひらがな → 半角カタカナと濁音・半濁音の分解を作り、T021 を通す（T015、T016、T024 に依存）
- [ ] T026 [US1] crates/kasane-core/src/judge.rs に判定の状態機械を作る: data-model.md §4 `Output`、§5 `Judge.pending`（最大 2 キー）、`Judge.held`、`Judge.modifiers` と遷移表のとおりに `new`・`on_event`・`on_timer`・`next_deadline`・`flush` を実装し（contracts/engine-api.md）、T020 を通す。出力バッファは呼び出し側のものを使い、キー処理の経路でメモリ確保を繰り返さない（T015、T017、T018、T019 に依存）
- [ ] T027 [US1] crates/kasane-core/src/encoding.rs に符号化を作る: T014 で確定した仮想修飾キー・濁点キーの値（この 1 か所にだけ定義する）、`RawStroke`、`Encoder::encode` を実装し、T022 を通す（T014、T025 に依存）
- [ ] T028 [US1] xtask/src/gen_kbd.rs に `cargo xtask gen-kbd` を作る: `layout`・`jis`・`encoding` から、レイアウト DLL のデータ表（kbd/generated/kbd_tables.h。contracts/kbd-encoding.md の「レイアウト DLL の列」のとおり）と docs/substitutes.md（代替文字の一覧）を生成する（T025、T027 に依存）
- [ ] T029 [P] [US1] kbd/kbdkasane.c・kbd/kbdkasane.def・kbd/kbdkasane.rc にレイアウト DLL の骨格を手で書く: `KbdLayerDescriptor`、`aVkToBits`（独自の修飾ビット）、`CharModifiers`・`aModification`（英数では N / L / R を英数の列に割り当てる）、文字キー以外の VK は `kbd106.dll` と同じにする。`kbd.h` と Microsoft の keyboard layout samples を参考にし、Mk-2 のソースは流用しない（T014 に依存）
- [ ] T030 [US1] xtask/src/build_kbd.rs に `cargo xtask build-kbd` を作る: `cc` クレートで MSVC を見つけ、x64 の kbdkasane.dll を target/kbd/ にビルドする（T011 で WOW64 用が要ると決まった場合は x86 版も）。T023 を通す（T028、T029 に依存）
- [ ] T031 [P] [US1] crates/kasane/src/interception.rs に Interception の連携を作る: `LoadLibraryW` / `GetProcAddress` で research.md R-06 の 7 関数を読み込み、コンテキストを `Drop` で破棄する安全な包み、`RawStroke` と Interception のストロークの相互変換を作る。`unsafe` には SAFETY のコメントを付ける
- [ ] T032 [P] [US1] crates/kasane/src/layout_install.rs にレイアウトの導入・削除・検出を作る: research.md R-05 のとおり（DLL を System32 に置く、元の `LayerDriver JPN` を `HKLM\SOFTWARE\Kasane` の `OriginalLayerDriver` に保存（導入済みなら上書きしない）、削除時に戻して DLL を `MOVEFILE_DELAY_UNTIL_REBOOT` で消す、`MapVirtualKeyExW` で有効かを検出する）。T013 で `OverrideKeyboard*` の変更が要ると決まった場合はそれも行う。管理者権限がなければ終了コード 5
- [ ] T033 [US1] crates/kasane/src/resident.rs にメインループを作る: 起動時に `timeBeginPeriod(1)`、全キーボードにフィルタを設定し、`next_deadline` までの時間（切り上げ。なければ無限）で `interception_wait_with_timeout` を待つ。受け取った直後の時刻をマイクロ秒で `on_event` に、期限で `on_timer` に渡し、`Encoder` で符号化して元のデバイスに送る（research.md R-07。出力バッファは再利用する）（T026、T027、T031 に依存）
- [ ] T034 [US1] crates/kasane/src/main.rs にコマンドラインを作る: contracts/cli.md の `run`（引数なしも同じ）・`--config`・`layout install`・`layout uninstall` と終了コード 0〜5（T032、T033 に依存）
- [ ] T035 [US1] quickstart.md §3 の手順でビルド・導入し、シナリオ 2〜4 を実行して結果を specs/001-nicola-mvp/checklists/manual-results.md に記録する

**Checkpoint**: 親指シフトでかなが入力できる（緊急脱出は US2 で作るため、それまでは Ctrl+C か強制終了で止める）

---

## Phase 4: User Story 2 - 有効・無効を切り替え、異常時に脱出する（Priority: P1）

**Goal**: 切替のキー操作で素通しと変換を切り替えられ、緊急脱出で押されたままのキーを残さずに必ず通常の入力に戻れる

**Independent Test**: 切替のキー操作で素通しになり、もう一度で変換に戻ること、文字キーを押したまま緊急脱出すると常駐部が終了して押されたままのキーが残らないことを確かめる（quickstart.md シナリオ 1、9〜11）

### Tests for User Story 2 ⚠️

- [ ] T036 [P] [US2] crates/kasane/src/chord.rs の単体テストを書く: 緊急脱出（`LeftCtrl + RightCtrl + Esc`、固定）と切替（data-model.md §7 `Config.toggle.keys`）の同時押しの検出。押す順序によらないこと、余分なキーが混じったときの扱い、キーリピートで二重に検出しないこと
- [ ] T037 [P] [US2] crates/kasane/src/injected.rs の単体テストを書く: 送った押下と解放の記録（data-model.md §8 `injected_down`）と、一括解放で記録中のキーの解放がすべて作られること

### Implementation for User Story 2

- [ ] T038 [US2] crates/kasane/src/chord.rs にキー操作の検出を作る（research.md R-11。エンジンより前の段で、押下中のキーの集合を見る）。T036 を通す
- [ ] T039 [US2] crates/kasane/src/injected.rs に送った押下の記録と一括解放を作る。T037 を通す
- [ ] T040 [US2] crates/kasane/src/resident.rs に状態と脱出を作る: data-model.md §8 の `Active` / `Bypassed` / `Failsafe`。切替では `flush` してから素通しにする。`Bypassed`・`Failsafe` に移るときと終了時に一括解放する。緊急脱出では一括解放 → フィルタを外す → コンテキストを破棄 → 終了コード 0（FR-024）。`SetConsoleCtrlHandler` で Ctrl+C も同じ処理にする。パニックフックで一括解放して `Failsafe` に移る（FR-025）（T038、T039 に依存）
- [ ] T041 [US2] quickstart.md のシナリオ 1、9〜11 を実行し、結果を specs/001-nicola-mvp/checklists/manual-results.md に記録する（SC-005）

**Checkpoint**: 安全に止められる。ここから日常の入力で試してよい

---

## Phase 5: User Story 3 - 入力モードとずれずに入力する（Priority: P1）

**Goal**: 英数・かなをどの方法で切り替えても、出力が実際の入力モードに従う

**Independent Test**: 複数のアプリで入力モードをキー操作・マウス操作・ウィンドウ切替で変え、直後の打鍵が入力モードどおりになることを確かめる（quickstart.md シナリオ 4〜6）

### Tests for User Story 3 ⚠️

- [ ] T042 [US3] crates/kasane/tests/kbd_dll.rs に英数入力のテストを加える: かなロックなしでは修飾ビット N / L / R の有無によらず `jis` の英字・記号になること、Shift ありでは Shift 側になること、濁点・半濁点キーが英数で何も出さないこと（FR-012、FR-008）。失敗したら kbd/kbdkasane.c の `aModification` か xtask/src/gen_kbd.rs を直す（T030 に依存）
- [ ] T043 [P] [US3] crates/kasane-core/tests/judge_table.rs に、判定が入力モードに依存しないことを示すテストを加える: `Judge` の公開の API が `InputMode` を受け取らず、同じ入力列から常に同じ出力になること（FR-011）

### Implementation for User Story 3

- [ ] T044 [US3] SC-008 の手動検証: メモ帳・Edge・Word・Teams・Windows Terminal・エクスプローラーで、入力モードの切替（キー操作、マウス操作）とウィンドウ切替を各 100 回行い、直後の打鍵のモードずれが 0 件であることを確かめて specs/001-nicola-mvp/checklists/manual-results.md に記録する
- [ ] T045 [US3] SC-010 の手動検証: 同じ 6 アプリで、NICOLA 配列表の全濁音・半濁音を含む文を入力し、未確定文字列の途中の確定と意図しない文字が 0 件であることを確かめて specs/001-nicola-mvp/checklists/manual-results.md に記録する

**Checkpoint**: P1 のストーリーがすべてそろった（MVP の中核）

---

## Phase 6: User Story 4 - 設定ファイルを編集して即座に反映する（Priority: P2）

**Goal**: 設定ファイルを保存するだけで、再起動なしに 1 秒以内に反映される

**Independent Test**: 常駐部の動作中に判定時間や親指キーを変えて保存し、1 秒以内に新しい挙動になることを確かめる（quickstart.md シナリオ 7、8）

### Tests for User Story 4 ⚠️

- [ ] T046 [P] [US4] crates/kasane-core/tests/config.rs に設定の解析のテストを書く: `DEFAULT_CONFIG_TOML` が既定値になること、各項目の検証の境界（data-model.md §7 `Config.version`、`Config.judge.time_ms`、`Config.judge.sequential_factor`、`Config.thumb.left`、`Config.thumb.right`、`Config.toggle.keys`、`Config.log.debug`）、項目の省略は既定値になること、知らない表・項目は誤りになること、物理キー名の誤り、BOM の有無、誤りに行番号・列番号と日本語の説明が付くこと（contracts/config-file.md の「規則」、FR-021）
- [ ] T047 [P] [US4] crates/kasane-core/tests/judge_table.rs に設定の切替のテストを加える: 判定待ちのキーがあるときに設定を切り替えると、先に確定してから新しい判定時間・親指キーで判定すること（FR-022）

### Implementation for User Story 4

- [ ] T048 [US4] crates/kasane-core/src/config.rs に `parse_config` と `ConfigError` を作り、T046 を通す（contracts/engine-api.md）
- [ ] T049 [US4] crates/kasane-core/src/judge.rs に設定の切替（`flush` してから新しい `JudgeConfig` にする）を作り、T047 を通す
- [ ] T050 [US4] crates/kasane/src/watcher.rs に設定ファイルの監視を作る: research.md R-09 のとおり、`notify` でフォルダを監視し、通知が 100 ms 来なくなってから読み、解析できなければ 200 ms 後に読み直し、有効な設定だけをチャネルで送る。誤りは WARN で行番号と内容をログに記録する
- [ ] T051 [US4] crates/kasane/src/resident.rs と crates/kasane/src/main.rs で設定を使う: 起動時に `%APPDATA%\Kasane\config.toml`（`--config` で変更可）を読み、なければフォルダと既定のファイルを作る（FR-019）。起動時に誤りがあれば既定値で動く。動作中はチャネルの新しい設定を、次に起きたときに反映し、切替のキー操作と親指キーの割り当てにも反映する（T048〜T050 に依存）
- [ ] T052 [US4] quickstart.md のシナリオ 7、8 を実行し、保存から反映までが 1 秒以内であること（SC-003）を specs/001-nicola-mvp/checklists/manual-results.md に記録する

**Checkpoint**: 判定時間と親指キーを利用者が調整できる

---

## Phase 7: User Story 5 - 状態とエラーを確認する（Priority: P3）

**Goal**: 起動・設定反映・エラーがログに残り、未導入のときは案内が出る。詳細レベルでは、キーを特定できない形で判定の状態遷移が記録される

**Independent Test**: 設定の正常な変更と誤った変更がログに記録されること、未導入の案内と終了コード、詳細ログにキー名・文字が出ないことを確かめる（quickstart.md シナリオ 12、13、15）

### Tests for User Story 5 ⚠️

- [ ] T053 [P] [US5] crates/kasane-core/tests/trace_privacy.rs に記録の検査を書く（SC-011）: 記録を集める `TraceSink` を渡し、NICOLA 配列表の全文字キーを単独打鍵・左右の同時打鍵・リピートで打鍵して、記録の `Debug` 文字列に位置コード・キー名・スキャンコード（16 進・10 進）・配列表の文字が 1 件も現れないことと、記録が空でないことを確かめる

### Implementation for User Story 5

- [ ] T054 [US5] crates/kasane-core/src/judge.rs に状態遷移の記録を加える: data-model.md §5 の遷移表の遷移ごとに data-model.md §10 `TraceEvent.Input`、`Transition`、`Decision`（適用した規則、t1・t2・t3、結果、面）、`Emit`、`RepeatStopped` を `TraceSink` に渡す。キーは `KeyKind` に変換してから入れる。T053 を通す
- [ ] T055 [US5] crates/kasane/src/logging.rs にログを作る: research.md R-10 のとおり、`%LOCALAPPDATA%\Kasane\logs\` に日ごとのファイル（7 日分）、`non_blocking` で書き、コンソールから起動したときは標準エラー出力にも出す。`log.debug` が真のときは `TraceEvent` を DEBUG で書く `TraceSink` を、偽のときは `NoTrace` を渡す（data-model.md §7 `Config.log.debug`）。設定の再読み込みで切り替える
- [ ] T056 [US5] crates/kasane/src/resident.rs と crates/kasane/src/main.rs に記録と起動時の確認を加える: data-model.md §9 の出来事（起動・終了（版と設定ファイルの場所）、設定の反映、回復不能なエラー）をログに記録し、詳細レベルでは `TraceEvent.Injected`（送ったまま解放していないキーの数）を記録する。`interception.dll` がない・コンテキストを作れないときは案内を出して終了コード 3、独自レイアウトが有効でないときは終了コード 4（レジストリは導入済みで読み込まれていなければ「再起動が必要」と案内する）（FR-027、contracts/cli.md）（T055 に依存）
- [ ] T057 [US5] quickstart.md のシナリオ 12、13、15 を実行し、結果を specs/001-nicola-mvp/checklists/manual-results.md に記録する

**Checkpoint**: すべてのユーザーストーリーがそろった

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: 文書、ライセンス、性能と安定性の確認

- [ ] T058 [P] README.md に利用者向けの手順を書く: Interception の導入、`kasane layout install`、Microsoft IME をかな入力にする設定、起動、切替と緊急脱出のキー操作、ログオン時に自動起動する手動の設定、削除の手順
- [ ] T059 [P] THIRD-PARTY-NOTICES.md と licenses/interception/ に、Interception の LGPL-3.0 の本文・ソースの入手先と「非商用のみ無償で、商用利用には Interception の商用ライセンスが必要」という注意を置く（spec.md の Assumptions、憲章 技術的制約）
- [ ] T060 [P] .github/workflows/ci.yml に、`cargo xtask gen-kbd` で生成した docs/substitutes.md がリポジトリ内のものと一致することの確認を加える
- [ ] T061 SC-002 と SC-007 の確認: 単独打鍵と同時打鍵の確定の遅延を T012 の計測方法で測り、アイドル時の CPU 使用率（quickstart.md シナリオ 14）を確かめて specs/001-nicola-mvp/checklists/manual-results.md に記録する
- [ ] T062 SC-004 の確認: 30 分間の通常のタイピングで、取りこぼし・重複・押されたままのキーが 0 件であることを、詳細ログの `TraceEvent.Injected` の推移とあわせて確かめ、specs/001-nicola-mvp/checklists/manual-results.md に記録する
- [ ] T063 quickstart.md の全シナリオを通しで実行し、結果を specs/001-nicola-mvp/checklists/manual-results.md にまとめ、docs/handoff.md の状態を更新する

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup（Phase 1）**: 依存なし。T001 を最初に行う
- **Foundational（Phase 2）**: Setup の後。spike（T007〜T014）とエンジンの基本の型（T015〜T019）は並行してよい。T014 が終わるまで符号化・DLL・常駐部（T027 以降）に進まない
- **US1（Phase 3）**: Foundational の後。常駐部の土台（Interception 連携、メインループ、コマンドライン、導入）を作る
- **US2（Phase 4）**: US1 のメインループ（T033）に依存する。日常の入力で試す前に終える
- **US3（Phase 5）**: US1 のレイアウト DLL（T030）と US2 の後
- **US4（Phase 6）**: エンジン側（T046〜T049）は Foundational の後ならいつでもよい。常駐部側（T050〜T051）は US1 の後
- **US5（Phase 7）**: エンジン側（T053〜T054）は T026 の後ならいつでもよい。常駐部側（T055〜T056）は US1 の後
- **Polish（Phase 8）**: すべてのストーリーの後

### User Story Dependencies

- **US1（P1）**: Foundational のみに依存
- **US2（P1）**: US1 の常駐部に依存（`resident.rs` を拡張する）
- **US3（P1）**: US1 の DLL に依存。新しい実装はほぼなく、方式の正しさを確かめるストーリー
- **US4（P2）**: エンジン側は独立。常駐部側は US1 に依存
- **US5（P3）**: エンジン側は US1 の判定（T026）に依存。常駐部側は US1 に依存

### Within Each User Story

- テストを先に書き、失敗することを確かめてから実装する（憲章 原則 III）
- エンジン（`kasane-core`）→ レイアウト DLL → 常駐部 → 手動検証の順
- 同じファイルを変える作業項目（`judge.rs`、`resident.rs`、`judge_table.rs`、`kbd_dll.rs`）は並行しない

### Parallel Opportunities

- Setup: T003〜T006
- Foundational: spike の T011・T012 と、エンジンの基本の型 T015〜T018
- US1: テスト T020〜T023、実装の T024・T029・T031・T032
- US2: テスト T036・T037
- US4・US5 のエンジン側（T046〜T049、T053〜T054）は、US1 の常駐部の作業と並行できる
- Polish: T058〜T060

---

## Parallel Example: User Story 1

```text
# テストを並行して書く:
T020 crates/kasane-core/tests/judge_table.rs
T021 crates/kasane-core/tests/layout.rs
T022 crates/kasane-core/tests/encoding.rs
T023 crates/kasane/tests/kbd_dll.rs

# 互いに依存しない実装を並行して進める:
T024 layouts/nicola.toml
T029 kbd/kbdkasane.c・.def・.rc
T031 crates/kasane/src/interception.rs
T032 crates/kasane/src/layout_install.rs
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
