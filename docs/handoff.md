# 引き継ぎメモ（2026-12-14 時点）

クラウドセッションからローカル（UM790Pro）の Claude Code へ作業を引き継ぐためのメモ。
決定事項の正本は憲章と仕様であり、本メモはその要約と、仕様に書いていない調査メモである。

## 現在の状態

- 憲章: `.specify/memory/constitution.md`（v1.1.0、原則 I〜VIII）
- MVP 仕様: `specs/001-nicola-mvp/spec.md`（Clarifications 済み、`[NEEDS CLARIFICATION]` なし）
- 品質チェックリスト: `specs/001-nicola-mvp/checklists/requirements.md`（全項目合格）
- Spec Kit の進捗: constitution → specify → clarify（対話で実施）まで完了。**次は `/speckit-plan`**。
- Spec Kit のスクリプトは Python 版（`.specify/scripts/python/`）。Windows では `python` で実行できる。

## 確定した主な決定事項

- 変換は IME オン かつ 入力モードがひらがな/カタカナのときのみ（FR-009）
- 出力はローマ字入力前提のキー入力列。かな入力方式は将来（FR-008）
- 対象キーボードは JIS 配列のみ。US 配列は将来
- IME 状態は自前で保持せず判定時に問い合わせる。切替キー直後は再取得、取得失敗時は直前値（FR-010〜012）
- 親指キー単独打鍵で IME を明示的にオン/オフ（左: IME オン時にオフ、右: IME オフ時にオン）（FR-013〜015）
- ドキュメント・コメントは日本語、識別子は英語（憲章 原則 VIII）

## plan で扱う予定の技術メモ（未検証）

- Interception は IME 状態を取得できない。IME 状態は Win32 API で別途取得する。
- 取得方法の第一候補: `GetGUIThreadInfo` でフォーカスウィンドウ →
  `ImmGetDefaultIMEWnd` → `SendMessageTimeout(WM_IME_CONTROL, IMC_GETOPENSTATUS / IMC_GETCONVERSIONMODE)`。
  設定は `IMC_SETOPENSTATUS` / `IMC_SETCONVERSIONMODE`。
- TSF のコンパートメントは他プロセスから読めないため不採用。
- 管理者権限のウィンドウには UIPI により問い合わせが届かない可能性がある（常駐部の権限をどうするか要検討）。
- Rust ワークスペースは「純粋なエンジンのクレート」と「Interception / Win32 連携の常駐部」に分ける（原則 II, VII）。
- 設定ファイル形式は TOML を想定。

## plan の最初に行う検証（spike）

Windows 実機で次を確認する小さなプログラムを作る:

1. Windows 11 の新しい Microsoft IME で、上記方法により オン/オフ と 入力モード が正しく取れるか
2. メモ帳 / Edge / Word / Windows Terminal / エクスプローラーで結果が揃うか
3. 管理者権限で動くウィンドウでの挙動
4. 1 回の問い合わせにかかる時間（SC-002 の 5ms 以内に収まるか）
5. `IMC_SETOPENSTATUS` によるオン/オフ設定が各アプリで効くか（SC-009）
