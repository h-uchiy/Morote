# Morote の導入と使い方

Morote は、Windows 11 で NICOLA 配列（親指シフト）を入力するための常駐ソフトです。
キー入力を Interception のドライバで受け取り、同時打鍵を判定して、独自のキーボードレイアウトで文字にします。

> MVP の試験版です。おかしくなったら、**左 Ctrl + 右 Ctrl + Esc**（緊急脱出）で終了できます。
> それでも止まらなくなったら、タスクマネージャーで `morote.exe` を終了させてください（終了すればキー入力は元に戻ります）。

## 必要なもの

- Windows 11（x64）、日本語 106/109 キーボード
- Microsoft IME（かな入力）
- [Interception](https://github.com/oblitum/Interception/releases)（Morote には同梱していません。Interception のライセンスに従って入手してください）

## 導入

1. **Interception のドライバを導入する。** 配布物を展開し、管理者の PowerShell で `command line installer\install-interception.exe /install` を実行して、Windows を再起動します。
2. **Morote を置く。** zip を展開したフォルダ（以下、Morote のフォルダ）に、Interception の配布物の `library\x64\interception.dll` をコピーします。
   Morote のフォルダには `morote.exe`、`kbdmorote.dll`、`interception.dll` がそろいます。
3. **ほかの配列変換ソフトを止める。** 紅皿などのキーフック型のソフトや、親指の友 Mk-2 のように独自のレイアウトを導入するソフトは、止めるか外してください。
   別のレイアウトが導入されたままだと、それが「元の値」として保存され、Morote を削除したときにそれに戻ります。
4. **独自のレイアウトを導入する。** 管理者の PowerShell で、Morote のフォルダの `morote.exe layout install` を実行し、Windows を再起動します。
5. **IME を「かな入力」にする。** タスクバーの「あ」を右クリックし、「かな入力」をオンにします。

## 使い方

コンソールで `morote.exe run`（または引数なしの `morote.exe`）を実行します。「変換を始めました」と表示されたら、NICOLA 配列で入力できます。

- **左 Ctrl + 右 Ctrl + F12** で、変換を止めて（素通し）、もう一度押すと再開します。
- **左 Ctrl + 右 Ctrl + Esc**（緊急脱出）で終了します。起動したコンソールで Ctrl+C を押しても終了します。
- 切替と緊急脱出の最後のキー（F12、Esc）は、アプリには届きません。
- Morote が止まっているときも、かな入力では NICOLA の単独打鍵の文字が出ます（親指シフトの面は出ません）。英数入力は通常の JIS 配列です。

## 設定

設定ファイルは `%APPDATA%\Morote\config.toml` です（初めて起動したときに作ります）。メモ帳などで編集して保存すると、再起動しなくても反映されます。

| 項目 | 意味 | 既定値 |
|---|---|---|
| `judge.time_ms` | 同時打鍵の判定時間（ミリ秒、50〜200） | 50 |
| `judge.sequential_factor` | 逐次打鍵の判定の係数（1.0〜10.0） | 1.86 |
| `thumb.left`、`thumb.right` | 親指キーに使うキー | `Muhenkan`、`Henkan` |
| `toggle.keys` | 変換の切替のキー操作（2〜4 個） | `["LeftCtrl", "RightCtrl", "F12"]` |
| `log.debug` | 判定の詳しい記録を残すか | `false` |

- 書き方に誤りがあると、その変更は使わず、直前の設定のまま動きます（誤りの行番号はログに出ます）。
- 緊急脱出（左 Ctrl + 右 Ctrl + Esc）は変えられません。切替のキー操作を緊急脱出と重なるようにすることもできません。

## ログ

ログは `%LOCALAPPDATA%\Morote\logs\` に日ごとのファイルで残ります（7 日分）。コンソールから起動したときは、コンソールにも出ます。

- 起動と終了、設定の反映、設定の誤り、エラーを記録します。
- `log.debug = true` にすると、同時打鍵の判定の詳しい記録（キーの種類、押した・離した時刻、判定の結果）も残ります。誤判定を調べるときに使ってください。
- どのキーを押したか、どの文字を入力したかは、どの設定でも記録しません。

## うまくいかないとき

| 症状 | 確かめること |
|---|---|
| かなではなく英字が出るアプリがある | そのアプリで IME がローマ字入力になっていないか |
| 親指シフトの「/」が「・」になる | IME の設定（「全般」→「記号」）を「「」／」などにする |
| 起動すると「Interception」の案内が出て終わる（終了コード 3） | 導入の 1・2（ドライバの導入と再起動、`interception.dll` の置き場所） |
| 起動すると「再起動」の案内が出て終わる（終了コード 4） | 導入の 4 の後に再起動したか |
| 「管理者権限が必要」と出る（終了コード 5） | `layout install`・`layout uninstall` は管理者の PowerShell で実行する |

## 更新

新しい版の zip を展開し、`interception.dll` を同じようにコピーします。
リリースノートに「レイアウト DLL の変更あり」と書かれている版では、管理者の PowerShell で `morote.exe layout install` を実行し、Windows を再起動してください。

## 削除

1. 管理者の PowerShell で `morote.exe layout uninstall` を実行し、Windows を再起動します（導入前のレイアウトに戻ります）。
2. Morote のフォルダを削除します。
3. Interception も不要なら、`install-interception.exe /uninstall` を実行して再起動します。

## 注意

- `morote.exe` と `kbdmorote.dll` には電子署名がありません。ダウンロードして実行するときに、Windows の警告が出ることがあります。
- Morote は、押したキーや入力した文字を記録しません。
