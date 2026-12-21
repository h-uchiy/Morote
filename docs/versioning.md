# 版の付け方とリリースの手順

## 版の付け方

[Semantic Versioning 2.0.0](https://semver.org/lang/ja/) に従う（2026-12-21 に決定）。

- 版はワークスペースの `Cargo.toml`（`[workspace.package] version`）の 1 か所で決める。
  `morote.exe`（`morote --version`）とレイアウト DLL のバージョン情報（`cargo xtask gen-kbd` が生成する `kbd/generated/version.h`）は、ここから作る。
- MVP の間と、それに続く仕様が固まるまでは `0.x.y` とする。
  - **MINOR**（`0.x`）を上げる: 利用者の手直しが要る変更。設定ファイルの形式の互換性がない変更、配列の割り当ての変更、コマンドや終了コードの変更など。
  - **PATCH**（`0.x.y`）を上げる: 互換性を保った不具合の修正と、小さな改善。
- `1.0.0` は、MVP の受け入れ条件を満たし、設定ファイルの形式を保つと決めた時点で付ける。その後は MAJOR・MINOR・PATCH を通常どおりに使う。
- 試験版は、プレリリースの印を付ける（`0.1.0-alpha.1`、`0.1.0-beta.1`、`0.1.0-rc.1`）。GitHub でもプレリリースとして公開する。
- タグは `v` + 版（`v0.1.0-alpha.1`）。リリースのワークフローは、タグと `Cargo.toml` の版が一致しなければ失敗する。

### レイアウト DLL の変更

レイアウト DLL（`kbdmorote.dll`）が変わった版では、利用者が `morote layout install` を実行して再起動する必要がある。
リリースのワークフローは、前のタグから次のファイルが変わっていれば、リリースノートに「レイアウト DLL の変更あり」と書く:
`layouts/`、`kbd/`、`xtask/src/`、`crates/morote-core/src/encoding.rs`、`crates/morote-core/src/jis.rs`、`crates/morote-core/src/layout.rs`。
（DLL のバージョン情報は毎回変わるが、それだけでは再導入を求めない。）

## リリースの手順

1. `main` の CI が通っていることを確かめる。
2. `Cargo.toml` の版を上げ、`cargo build` で `Cargo.lock` を更新して、コミットする（`chore: 版を 0.1.0-alpha.1 にする` など）。
3. タグを付けて push する: `git tag v0.1.0-alpha.1` → `git push origin v0.1.0-alpha.1`。
4. GitHub Actions の Release ワークフローが、ビルド・テストの後に、下書きのリリースを作って zip と SHA-256 を置く。
5. 下書きの内容（リリースノート、zip の中身）を確かめてから、GitHub の画面で公開する。

タグを付ける前に試すには、GitHub の Actions の画面で Release ワークフローを手動で実行する（Run workflow）。
リリースは作らず、zip とリリースノートをワークフローの成果物として置く。

zip の中身: `morote.exe`（CLI）、`morotew.exe`（通知領域のアイコン版）、`kbdmorote.dll`、`導入手順.md`（[install.md](install.md)）、`README.md`、`LICENSE`、`THIRD-PARTY-NOTICES.md`。
依存のクレートを変えたら `cargo xtask notices` で `THIRD-PARTY-NOTICES.md` を作り直す（CI の `cargo xtask check-docs` が食い違いを見つける）。
Interception の DLL は同梱しない（Interception のライセンスのため。利用者が入手する）。
