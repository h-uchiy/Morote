# Contract: 設定ファイル

**関係する要件**: FR-003、FR-005、FR-017〜FR-023 | **データ**: [data-model.md §7](../data-model.md#7-設定config)

利用者と将来の GUI に対する、常駐部の公開の約束である（憲章 原則 IV）。

- 既存の項目の意味・型・既定値を変えるとき、項目を削除するときは `version` を上げる。
- 省略できる表や項目を足すだけのときは `version` を上げない。既存の設定ファイルは、足した項目を既定値として、そのまま使える
  （例: 将来、入出力の方式を選ぶ `[input]` の表を足す場合。[research.md R-14](../research.md#r-14-入出力の方式を差し替えられる設計開放閉鎖の原則)）。

## 所在

- `%APPDATA%\Morote\config.toml`
- 起動時にファイルがなければ、下の既定の内容で作る（FR-019）。フォルダもなければ作る。

## 形式（version 1）

文字コードは UTF-8（BOM の有無は問わない）、形式は TOML。

```toml
# Morote 設定ファイル
version = 1

[judge]
# 同時打鍵の判定時間（ミリ秒）。50〜200。
time_ms = 50
# 逐次打鍵の判定の係数 n（NICOLA 規格書 本文 5.5.2）。1.0〜10.0。
# 文字キー → 親指キー → 文字キーの解放 の順のとき、t1 > t2 × n なら逐次打鍵とする。
sequential_factor = 1.86
# 判定時間を過ぎても同時打鍵とみなす方式。
#   "off"         : NICOLA 規格書どおり。
#   "thumb_first" : 親指キーを押している間は、後から押した文字キーをすべてシフト面にする。
#                   thumb.single_stroke = false のときだけ使える。
#   "char_first"  : 文字キーを押している間に押した親指キーと、何秒たっていても組む。
#                   単独打鍵の文字は、文字キーを離すか次のキーを押したときに入力され、リピートしない。
#   "both"        : "thumb_first" と "char_first" の両方。thumb.single_stroke = false のときだけ使える。
unlimited = "off"

[thumb]
# 親指キーに使う物理キー。文字キー以外の物理キー名。
left = "Muhenkan"
right = "Henkan"
# false にすると、親指キーを単独で打鍵しても何も届けない（親指キーをシフト専用にする）。
# 変換・無変換は、IME の設定でスペースキーなどに割り当てて使う。
single_stroke = true

[toggle]
# 変換の有効・無効を切り替えるキー操作。同時に押す物理キー名を 2〜4 個。
keys = ["LeftCtrl", "RightCtrl", "F12"]

[log]
# true にすると、判定エンジンの状態遷移を詳細レベルで記録する（誤判定や暴走の調査用）。
# どのキーが押されたかと入力した文字は記録しない。記録するのはキーの種類（文字キー、親指キーなど）だけである。
debug = false
```

## 規則

| 規則 | 誤りのとき |
|---|---|
| `version` は必須で、`1` であること | 誤り。知らない版はすべて誤りとする |
| 各項目は省略できる。省略した項目は既定値を使う | — |
| 知らない表や項目があってはならない | 誤り（綴りの誤りに気付けるようにする） |
| 値の範囲は [data-model.md §7](../data-model.md#7-設定config) の「検証」のとおり | 誤り |
| 物理キー名は [data-model.md §1](../data-model.md#1-物理キーphysicalkey) の名前であること | 誤り |

- 誤りがあれば設定全体を採用しない。直前の有効な設定（起動時なら既定値）で動作を続け、
  行番号・列番号と内容をログに記録する（FR-021）。
- 緊急脱出のキー操作（`LeftCtrl + RightCtrl + Esc`）は設定できない。設定ファイルの状態によらず常に有効である（FR-024）。
- `toggle.keys` は緊急脱出のキー操作と重なってはならない。緊急脱出のキーをすべて含む設定（例: `["LeftCtrl", "RightCtrl", "Esc", "F12"]`）と、
  緊急脱出のキーの一部だけの設定（例: `["LeftCtrl", "RightCtrl"]`）は誤りである（FR-023）。
- `judge.unlimited` を `"thumb_first"` か `"both"` にするときは `thumb.single_stroke = false` でなければならない。そうでない設定は誤りで、`judge.unlimited` の位置を報告する
  （[003 の FR-004](../../003-dedicated-thumb-shift/spec.md)。`judge.unlimited` と `thumb.single_stroke` は 003 で足した省略できる項目で、`version` は 1 のまま）。
- 切替・緊急脱出のキー操作を成立させた最後のキー（既定では `F12`、`Esc`）は、アプリに届かない（FR-024）。

## 反映

- 保存から 1 秒以内に、再起動なしで反映する（FR-020）。手順は [research.md R-09](../research.md#r-09-設定ファイルfr-017022) のとおり。
- 反映の成功・失敗はログに記録する。
