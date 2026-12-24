---

description: "親指キーをシフト専用にする の作業項目"
---

# Tasks: 親指キーをシフト専用にする

**Input**: `specs/003-dedicated-thumb-shift/` の設計文書（plan.md、spec.md、quickstart.md）

**Tests**: 憲章 原則 III（テストファースト）により、テストを実装より前に書き、実装前に失敗することを確かめる。

## Format: `[ID] [P?] [Story] Description`

- **[P]**: 並行して進められる
- **[Story]**: どのユーザーストーリーの作業項目か（US1〜US3）

---

## Phase 1: Foundational（設定の項目）

- [x] T001 crates/morote-core/tests/config.rs に、`thumb.single_stroke` と `judge.unlimited` の解析のテストを書く: 既定値（`true`、`"off"`）、3 つの値、知らない値の誤り、`"off"` 以外と `single_stroke = true`（省略を含む）の組み合わせの誤り（`judge.unlimited` の位置を指す）、`DEFAULT_CONFIG_TOML` と `Config::default` の一致
- [x] T002 crates/morote-core/src/config.rs に、`ThumbSettings.single_stroke`、`JudgeSettings.unlimited`、`Unlimited`、`JudgeConfig` の 2 項目、解析と検証、既定の内容（`DEFAULT_CONFIG_TOML`）の説明を足して T001 を通す（plan.md「設計」の「設定」）
- [x] T003 crates/morote-core/src/trace.rs に `Rule::Continuous` を足し、常駐部の記録の表示（crates/morote/src/logging.rs など）があれば足す

## Phase 2: User Story 1 - 親指キーをシフト専用にする (P1)

- [x] T004 [US1] crates/morote-core/tests/judge_table.rs に、単独打鍵を届けない設定の表形式テストを書く: すぐ離す・期限・別の親指キー・3 打鍵の振り分け（M → C → M2 で後の親指キーと組む）・修飾キーによる確定で何も届かない、リピートも届かない、同時打鍵は変わらない、期限の後の文字キーは通常面（連続シフトなし）、修飾キーを押しながらの親指キーは素通し（SC-001）
- [x] T005 [US1] crates/morote-core/src/judge.rs の親指キーの単独打鍵の確定で、`thumb_single_stroke = false` なら `Pass` を出さずに `consumed` にして T004 を通す（plan.md「判定」の 1）

## Phase 3: 親指キーを押している間ずっとシフト（Phase 7 で削除）

- [x] T006 [US2] judge_table.rs に `unlimited = ThumbFirst` の表形式テストを書く: 期限の後の文字キーは押した時点でシフト面（10 秒後も。SC-002）、続けて 3 つ、リピートと親指キーを離したときの停止、左右を両方押したとき後から押したほう、後から押したほうを離すと残ったほう、C1 → M → C2 で M が C1 と組んだ後の C2 もシフト面、文字キーが先で判定時間を過ぎたら 001 のとおり、修飾キー・変換対象外のキーは素通しでその後また連続シフト
- [x] T007 [US2] judge.rs の文字キーの判定の始め方（「C 待ち」へ移る箇所）に連続シフトを足して T006 を通す（plan.md「判定」の 2）

## Phase 4: 文字キーが先のときも無限（Phase 7 で `judge.repeat` に置き換え）

- [x] T008 [US3] judge_table.rs に `unlimited = Both` の表形式テストを書く: 「C 待ち」に期限がない、10 秒後の親指キーと組む（SC-003）、離した時点で通常面、リピートを届けない、別の文字キーで確定、判定時間のうちは 001 の規則（3 打鍵、逐次打鍵）、`flush` で確定する
- [x] T009 [US3] judge.rs の「C 待ち」の期限と親指キーの押下に、文字キーが先の無期限を足して T008 を通す（plan.md「判定」の 3）

## Phase 5: Polish

- [x] T010 judge_table.rs の押下と解放の対のテスト（`every_output_press_is_released`）を、4 つの設定（既定、単独打鍵を届けない、`ThumbFirst`、`Both`）で回す（SC-005）。session.rs に、動作中に方式を切り替えても押下と解放が対になるテストを足す
- [x] T011 [P] 001 の data-model.md §5・§7 と contracts/config-file.md に、003 の項目と規則を追記する（003 の plan.md へのリンク）。001 の spec.md の FR-007・FR-009 に、003 で設定により変えられることを注記する
- [x] T012 [P] docs/install.md の設定の表に 2 項目を足し、親指キーをシフト専用にする手順（IME で変換・無変換を割り当てる例）を書く
- [x] T013 `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` を通す
- [ ] T014 quickstart.md のシナリオ 1〜12（11a を含む）を実機で行い、specs/003-dedicated-thumb-shift/checklists/manual-results.md に記録する

## Phase 6: 文字キーが先のときだけ無限（2026-12-24 に追加。Phase 7 で `judge.repeat` に置き換え）

- [x] T015 [US3] tests/config.rs と tests/judge_table.rs に `"char_first"` のテストを書く: 単独打鍵を届ける設定でも誤りにならない、文字キーの判定待ちに期限がない、10 秒後の親指キーと組み変換・無変換は届かない、親指キーが先は 001 のまま（単独打鍵は届く、連続シフトなし）、押下と解放の対の乱数のテストに `CharFirst` の 2 つの設定を足す
- [x] T016 [US3] config.rs に `Unlimited::CharFirst` と `thumb_first()`・`char_first()` を足し、組み合わせの検証を「`thumb_first` か `both` のときだけ `single_stroke = false` が要る」に改める。judge.rs の条件を `thumb_first()`・`char_first()` で書き直して T015 を通す
- [x] T017 [P] 001 の data-model.md §7・contracts/config-file.md、docs/install.md、quickstart.md（シナリオ 10a）を直す

## Phase 7: 連続シフトの削除と、リピートの設定への置き換え（2026-12-24 に追加。spec.md の Clarifications）

v0.1.0-alpha.3 で「おこ」が「おご」になった（連続シフトの誤判定）。Phase 3・Phase 6 の `judge.unlimited` を、次のとおり置き換える。spec.md・plan.md は書き直した。

- [x] T018 tests/config.rs・tests/judge_table.rs・tests/session.rs を書き直す: `judge.repeat` の解析（既定 `true`、`thumb.single_stroke` と独立）、`judge.unlimited` の案内付きの誤り、リピートさせない設定の表形式テスト（期限なし、10 秒後の親指キー、離したときの確定、単独打鍵・同時打鍵のリピートを届けない、素通しのキーのリピートは届ける、親指キーが先は 001 のまま）、「おこ」が「おご」にならないこと（SC-007）、押下と解放の対の乱数のテストの設定、動作中の切り替え
- [x] T019 config.rs の `Unlimited` を `judge.repeat`（`JudgeConfig.char_repeat`）に置き換え、`judge.unlimited` を案内付きの誤りにする。judge.rs から連続シフト（`start_char`・`shifting_thumb`）を消し、文字キーの期限と C 待ちでの親指キーの押下を `char_repeat` で切り替え、文字キーとして確定した打鍵のリピートを止める。trace.rs の `Rule::Continuous` を `Rule::LateThumb` に改める。T018 を通す
- [x] T020 [P] 001 の data-model.md §7・contracts/config-file.md、docs/install.md、quickstart.md（シナリオ 5〜11a）を直す

