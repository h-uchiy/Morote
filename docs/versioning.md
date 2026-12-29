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

### インストーラ（MSI）の版

Windows Installer の版（`ProductVersion`）は `major.minor.build` の 3 つの数で、プレリリースの印を持たず、4 つ目の数を比べない。
そこで `cargo xtask build-msi` は、Cargo の版から `build = patch × 1000 + 段階` で作る（specs/005-installer/research.md R-06）。

| Cargo の版 | 段階 | MSI の版 |
|---|---|---|
| `0.1.0-alpha.6` | `alpha.n` → `n` | `0.1.6` |
| `0.1.0-beta.1` | `beta.n` → `300 + n` | `0.1.301` |
| `0.1.0-rc.2` | `rc.n` → `600 + n` | `0.1.602` |
| `0.1.0` | 正式版 → `999` | `0.1.999` |
| `0.1.2` | | `0.1.2999` |

- n は 1〜299、patch は 64 まで、major と minor は 255 まで（それを超える版では `build-msi` が失敗する）。
- この変換で、Cargo の版の順と MSI の版の順が一致する。更新は `MajorUpgrade`（版ごとに ProductCode を変え、UpgradeCode は固定）。
- アプリの一覧に出る版は MSI の版なので、Cargo の版はコメント（`ARPCOMMENTS`、例: `版 0.1.0-alpha.7`）に出す。

### ファイルの版

`morote.exe` と `morotew.exe` には、ビルドのときに版の情報（`VERSIONINFO`）を埋め込む（`crates/morote/build.rs`）。

- ファイルの版の数（`FILEVERSION`、`PRODUCTVERSION`）は、MSI の版と同じ変換の `major.minor.build.0`（例: `0.1.7.0`）。
- 文字の版（`FileVersion`、`ProductVersion`）は Cargo の版そのもの（例: `0.1.0-alpha.7`）。プレリリースでは `VS_FF_PRERELEASE` を立てる。
- レイアウト DLL（`kbdmorote.dll`）の版も同じ変換の数で作る（`cargo xtask gen-kbd` が書く `version.h`）。

### レイアウト DLL の変更

レイアウト DLL（`kbdmorote.dll`）が変わった版では、利用者がサインアウトしてサインインし直す必要がある
（インストーラ版は、インストーラが導入し直して終わりの画面で案内する。zip 版は、利用者が `morote layout install` を実行する）。
リリースのワークフローは、前のタグから次のファイルが変わっていれば、リリースノートに「レイアウト DLL の変更あり」と書く:
`layouts/`、`kbd/`、`xtask/src/`、`crates/morote-core/src/encoding.rs`、`crates/morote-core/src/jis.rs`、`crates/morote-core/src/layout.rs`。
（DLL のバージョン情報は毎回変わるが、それだけでは再導入を求めない。）

## リリースの手順

1. `main` の CI が通っていることを確かめる。
2. `Cargo.toml` の版を上げ、`cargo build` で `Cargo.lock` を更新して、コミットする（`chore: 版を 0.1.0-alpha.1 にする` など）。
3. タグを付けて push する: `git tag v0.1.0-alpha.1` → `git push origin v0.1.0-alpha.1`。
4. GitHub Actions の Release ワークフローが、ビルド・テストと MSI の結合テスト（実際に導入・削除する）の後に、下書きのリリースを作って zip と MSI と、それぞれの SHA-256 を置く。
5. 下書きの内容（リリースノート、zip の中身）を確かめてから、GitHub の画面で公開する。

タグを付ける前に試すには、GitHub の Actions の画面で Release ワークフローを手動で実行する（Run workflow）。
リリースは作らず、zip と MSI とリリースノートをワークフローの成果物として置く。MSI の結合テストだけを動かすには、MSI test ワークフローを手動で実行する。

MSI は手元でも `cargo xtask build-msi` で作れる（.NET SDK と、WiX の OSMF の EULA への同意が要る。specs/005-installer/research.md R-01。
同意は `installer/Morote.wixproj` の `AcceptEula` に書いてある）。できるのは `target/msi/morote-<版>-windows-x64.msi`。
手元の PC で導入を試すと、独自のレイアウトと自動起動のタスクが入る（削除で戻る）。

MSI の中身は zip と同じファイル（`導入手順.md` を含む）からコンソール版の `morote.exe` を除いたものと、スタートメニューの項目（「Morote」と「Morote の導入手順」）。カスタムアクションの DLL（`morote_msica.dll`）は MSI の中だけにあり、導入されない。

zip の中身: `morote.exe`（CLI）、`morotew.exe`（通知領域のアイコン版）、`kbdmorote.dll`、`導入手順.md`（[install.md](install.md)）、`README.md`、`LICENSE`、`THIRD-PARTY-NOTICES.md`。
依存のクレートを変えたら `cargo xtask notices` で `THIRD-PARTY-NOTICES.md` を作り直す（CI の `cargo xtask check-docs` が食い違いを見つける）。
Interception の DLL は同梱しない（Interception のライセンスのため。利用者が入手する）。
