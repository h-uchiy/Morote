# Contract の変更: コマンドライン（`morote.exe`）

**関係する要件**: FR-002、FR-020〜FR-023

CLI の契約の正本は [001 の contracts/cli.md](../../001-nicola-mvp/contracts/cli.md) である。本フィーチャーでは次のとおり改める（tasks で正本を直す）。

## 変えること

- **実行ファイル**: 「実行ファイルは `morote.exe` の 1 つ」を、「CLI は `morote.exe`。通知領域のアイコンで常駐する `morotew.exe` もある（[contracts/tray.md](./tray.md)）」に改める。
- **`morote run`**: 起動時の確認の最初に「ほかの Morote（CLI 版またはアイコン版）が変換を動かしていないこと」を加える。
  動いていれば、「すでに動いています」の案内を標準エラー出力とログに出して、終了コード 6 で終わる。
- **終了コード**: 次を足す。

| コード | 意味 |
|---|---|
| 6 | ほかの Morote がすでに変換を動かしている |

- **`Ctrl+C` での終了**: キーを押さなくても、200 ms 以内に終わる（research.md R-04）。

## 変えないこと

- `morote layout install` / `uninstall` は、変換が動いているかどうかに関係なく実行できる（FR-023）。
- 0〜5 の終了コードと、その意味。
