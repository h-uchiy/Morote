# Morote

Windows 11 向け、同時打鍵（親指シフト系）レイアウト前提のキー配列変換ソフト。MVP は NICOLA 配列に対応する。

- 常駐部: Rust + Windows のキーボードフック（既定）または Interception（ドライバレベル。設定 `input.method = "interception"`）
- GUI: WinUI 3（設定ファイルを編集する独立プログラム、MVP 対象外）
- 開発プロセス: [GitHub Spec Kit](https://github.com/github/spec-kit) による仕様駆動開発

## 使い方の概要

くわしい手順と、うまくいかないときの対処は [docs/install.md](docs/install.md) にあります。

1. **入手する。** [Releases](https://github.com/h-uchiy/Morote/releases) から zip を入手し、`C:\Program Files\Morote` など、管理者でなければ書き換えられない場所に展開します。
   既定ではキー入力を Windows のキーボードフックで受け取るので、ほかに入手するものはありません
   （[Interception](https://github.com/oblitum/Interception/releases) のドライバで受け取る方式も選べます。[手順](docs/install.md#interception-を使う)。
   Interception は同梱していません。非商用は無償で、商用で使うには Interception の商用ライセンスが必要です）。
2. **独自のレイアウトを導入する。** 管理者の PowerShell で `morote.exe layout install` を実行し、再起動します。
3. **IME を「かな入力」にする。** タスクバーの「あ」を右クリックし、「かな入力」をオンにします。
4. **起動する。** `morotew.exe` をダブルクリックすると、通知領域にアイコンを出して常駐します。
   アイコンの色で状態（青: 変換中、灰色: 停止中、橙: エラーのため停止中）が分かり、右クリックのメニューで停止・再開・終了ができます。
   コンソールで動かすときは `morote.exe run` を実行します。
   - **左 Ctrl + 右 Ctrl + F12**: 変換を止める（素通し）・再開する
   - **左 Ctrl + 右 Ctrl + Esc**: 緊急脱出（終了）
5. **ログオン時に自動で起動する**（任意）: `morotew.exe` をスタートアップのフォルダかタスク スケジューラに登録します。管理者として実行中のアプリにも効かせるには、タスク スケジューラで「最上位の特権で実行する」にします（[手順](docs/install.md#ログオン時に自動で起動する)）。
6. **削除する。** 管理者の PowerShell で `morote.exe layout uninstall` を実行して再起動し、フォルダを削除します。

## ドキュメント

- 導入と使い方: [docs/install.md](docs/install.md)
- 版の付け方とリリースの手順: [docs/versioning.md](docs/versioning.md)
- 第三者のライセンス: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)
- 憲章: [.specify/memory/constitution.md](.specify/memory/constitution.md)
- MVP 仕様: [specs/001-nicola-mvp/spec.md](specs/001-nicola-mvp/spec.md)

## Spec Kit の流れ

`/speckit-constitution` → `/speckit-specify` → `/speckit-clarify` → `/speckit-plan`
→ `/speckit-tasks` → `/speckit-analyze` → `/speckit-implement`
