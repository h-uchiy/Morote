# Contract: インストーラ（MSI）

**関係する要件**: FR-008、FR-011 | **決定**: [research.md](../research.md) R-01〜R-06

## ファイル

`morote-<Cargo の版>-windows-x64.msi`（例: `morote-0.1.0-alpha.6-windows-x64.msi`）。MSI の版は research.md R-06 の変換による。

## コマンドライン

| すること | コマンド |
|---|---|
| 画面ありで導入・更新 | `msiexec /i morote-….msi`（ダブルクリックと同じ） |
| 画面なしで導入・更新 | `msiexec /i morote-….msi /qn /norestart`（自動起動なしは `AUTOSTART=0` を足す） |
| 画面なしで削除 | `msiexec /x morote-….msi /qn /norestart`（または `/x {ProductCode}`） |
| ログを残す | `/l*v install.log` を足す |

## プロパティ

| 名前 | 値 | 既定 | 意味 |
|---|---|---|---|
| `AUTOSTART` | `1` / `0` | `1` | 導入した利用者のログオン時に、Morote を管理者として起動するタスクを登録する（新しく導入するときだけ。更新では変えない） |

## 終了コード（Windows Installer の標準）

| コード | 意味 |
|---|---|
| `0` | 成功。再起動は要らない |
| `3010` | 成功。再起動が要る（画面なしで `/norestart` のとき） |
| `1602` | 利用者が取り消した |
| `1603` | 失敗。変更は巻き戻した |
| `1638` | 同じか新しい版がすでに入っている（別の製品として。通常は `MajorUpgrade` で更新になる） |

- 新しい版が入っているときに古い版を導入すると、失敗（`1603`）とし、新しい版が入っている旨をログと画面に出す（US3-4）。

## 常駐部との約束

- 名前付きのイベント `Global\Morote.Stop`: 立つと、動いている Morote（CLI 版・アイコン版）は、押したままのキーを解放してから終わる。立てられるのは管理者とシステムだけ。
- ミューテックス `Global\Morote.Converter`（002 の R-05）: 手放されたら、Morote は終わっている。
