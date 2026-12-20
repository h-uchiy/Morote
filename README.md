# Kasane

Windows 11 向け、同時打鍵（親指シフト系）レイアウト前提のキー配列変換ソフト。MVP は NICOLA 配列に対応する。

- 常駐部: Rust + Interception（ドライバレベル）
- GUI: WinUI 3（設定ファイルを編集する独立プログラム、MVP 対象外）
- 開発プロセス: [GitHub Spec Kit](https://github.com/github/spec-kit) による仕様駆動開発

## ダウンロード

[Releases](https://github.com/h-uchiy/Kasane/releases) から zip を入手してください。導入の手順は [docs/install.md](docs/install.md) にあります
（Interception は同梱していないので、別に入手してください）。

## ドキュメント

- 導入と使い方: [docs/install.md](docs/install.md)
- 版の付け方とリリースの手順: [docs/versioning.md](docs/versioning.md)
- 憲章: [.specify/memory/constitution.md](.specify/memory/constitution.md)
- MVP 仕様: [specs/001-nicola-mvp/spec.md](specs/001-nicola-mvp/spec.md)

## Spec Kit の流れ

`/speckit-constitution` → `/speckit-specify` → `/speckit-clarify` → `/speckit-plan`
→ `/speckit-tasks` → `/speckit-analyze` → `/speckit-implement`
