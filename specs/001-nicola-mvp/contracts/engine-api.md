# Contract: エンジンの API（`morote-core`）

**関係する原則**: 憲章 原則 II（純粋なエンジン）、III（表形式テスト）、VII（依存性逆転）| **データ**: [data-model.md](../data-model.md)

常駐部（`morote`）と自動テストが使う、エンジンの公開の約束である。シグネチャは目安で、実装時に細部を詰める。

## 判定（`Judge`）

```rust
impl Judge {
    /// 設定と配列表から判定器を作る。状態遷移は `trace` に渡す。
    pub fn new(config: &JudgeConfig, layout: &Layout, trace: Box<dyn TraceSink>) -> Self;

    /// キーイベントを 1 つ処理し、確定した出力を `out` に追加する。
    /// 事前条件: `event.time` は前回の呼び出しの時刻以上である。
    pub fn on_event(&mut self, event: KeyEvent, out: &mut Vec<Output>);

    /// 期限が来たときに呼ぶ。`now` が期限より前なら何もしない。
    pub fn on_timer(&mut self, now: Timestamp, out: &mut Vec<Output>);

    /// 次に `on_timer` を呼ぶべき時刻。判定待ちがなければ `None`。
    pub fn next_deadline(&self) -> Option<Timestamp>;

    /// 判定待ちのキーをすべて確定する（設定の切替、無効化、終了の前に呼ぶ）。
    pub fn flush(&mut self, out: &mut Vec<Output>);
}
```

- **事後条件**:
  - 出力は入力の押下順に並ぶ（FR-006）。
  - 押下を出力したキーは、必ず後で解放を出力する。
- エンジンは現在時刻を自分で取得しない（原則 II）。
- `out` は呼び出し側が再利用するバッファで、キー処理の経路でメモリ確保を繰り返さないためのもの（原則 V）。

## 状態遷移の記録（`trace` モジュール）

```rust
/// 判定の状態遷移の記録を受け取る。実装は常駐部が用意する（DEBUG ログへの書き出し、または何もしない）。
pub trait TraceSink {
    fn record(&mut self, event: &TraceEvent);

    /// 詳細レベル（設定の `log.debug`）を切り替える。`Session` が起動時と設定の反映のたびに呼ぶ。既定の実装は何もしない。
    fn set_enabled(&mut self, _enabled: bool) {}
}

/// 何もしない実装。詳細レベルが無効のときとテストで使う。
pub struct NoTrace;
```

- `TraceEvent` と `KeyKind` は [data-model.md §10](../data-model.md#10-判定の状態遷移の記録traceevent) のとおり。
  物理キーと文字を持たない（FR-026、SC-011）。
- **契約**: `record` は呼び出し元をブロックしてはならない（キー処理の経路で呼ばれるため。原則 V）。

## 符号化（`Encoder`）

```rust
impl Encoder {
    pub fn new(layout: &Layout) -> Self;

    /// 出力を、Interception で送るストローク列に変換する（contracts/kbd-encoding.md）。
    pub fn encode(&self, output: &Output, out: &mut Vec<RawStroke>);
}
```

- `RawStroke` はスキャンコード、押下/解放、`E0` の有無だけを持つ。Interception の型には依存しない。
  Interception の型への変換は常駐部が行う（依存の向きは常駐部 → エンジン）。

## セッション（`Session`）

入出力の方式によらない処理をまとめた、常駐部の入出力の方式（`InputBackend`）が使う唯一の入口である
（[research.md R-14](../research.md#r-14-入出力の方式を差し替えられる設計開放閉鎖の原則)、[data-model.md §8](../data-model.md#8-セッションの状態session)）。

```rust
impl Session {
    pub fn new(config: &Config, layout: &Layout, trace: Box<dyn TraceSink>) -> Self;

    /// 受け取ったキーイベントを処理し、送るストロークを `out` に追加する。
    /// 緊急脱出のキー操作を検出したら、一括解放のストロークを追加して `Control::Exit` を返す。
    pub fn on_input(&mut self, event: KeyEvent, out: &mut Vec<RawStroke>) -> Control;

    /// 期限が来たときに呼ぶ。
    pub fn on_timer(&mut self, now: Timestamp, out: &mut Vec<RawStroke>);

    /// 次に `on_timer` を呼ぶべき時刻。
    pub fn next_deadline(&self) -> Option<Timestamp>;

    /// 変換と素通しを切り替える（切替のキー操作と同じ処理。メニューの操作が呼ぶ。specs/002-tray-resident/data-model.md §1）。
    /// `Active` なら判定待ちを確定し、送ったキーを解放して `Bypassed` に。`Bypassed` なら `Active` に。`Failsafe` では何もしない。
    pub fn toggle(&mut self, out: &mut Vec<RawStroke>);

    /// 新しい設定に切り替える。判定待ちのキーを先に確定する（FR-022）。
    pub fn apply_config(&mut self, config: &Config, out: &mut Vec<RawStroke>);

    /// 送ったまま解放していないキーの解放をすべて出力し、`Failsafe` に移る（回復不能なエラー、Ctrl+C、終了の前）。
    pub fn release_all(&mut self, out: &mut Vec<RawStroke>);

    /// 今の状態（入出力の方式がログに出すため）。
    pub fn state(&self) -> SessionState;

    /// 入出力の方式が作った記録（`TraceEvent::Timing`）を、判定と同じ記録先に渡す。
    pub fn trace(&mut self, event: TraceEvent);
}

pub enum Control { Continue, Exit }
pub enum SessionState { Active, Bypassed, Failsafe }
```

- 緊急脱出では、判定待ちのキーは確定しない（余分な文字を出さない）。切替で素通しに移るときは、判定待ちのキーを確定してから解放する。
- `Failsafe` でも緊急脱出は働く。切替は働かず、切替のキーもそのまま届ける。

- 入出力の方式は `Session` の中身（判定、キー操作、状態）を知らない。方式を足しても `Session` は変えない（開放閉鎖の原則）。
- どのキーボードから来たか（Interception のデバイス番号など）は `Session` に渡さない。送り先の決め方は方式の側の責務である。

## 設定（`config` モジュール）

```rust
/// 設定ファイルの文字列を解析・検証する。ファイルの読み込みは呼び出し側が行う。
pub fn parse_config(text: &str) -> Result<Config, ConfigError>;

/// 既定の設定ファイルの内容（contracts/config-file.md の内容）。
pub const DEFAULT_CONFIG_TOML: &str;
```

- `ConfigError` は行番号・列番号と、利用者向けの日本語の説明を持つ（FR-021）。

## 配列表（`layout` モジュール）

```rust
/// 同梱の配列表（layouts/nicola.toml）を読み込む。
pub fn nicola() -> &'static Layout;

/// (物理キー, 面, 入力モード) → 出る文字。テストとレイアウト DLL の生成に使う。
pub fn char_of(layout: &Layout, key: PhysicalKey, face: FaceId, mode: InputMode) -> Option<KanaOutput>;
```

- `InputMode` はテストと生成のためだけの型で、`Judge` は持たない（FR-011）。

## テストの形式

判定のテストは、入力イベント列と期待する出力列の表として書く（原則 III）。例:

```text
# 判定時間 T = 50ms, n = 1.86
#  時刻(ms)  入力              →  出力
   0        Press C01
  20        Press Muhenkan                         （t1 = 20、期限 = 20 + 20 = 40）
  40        (期限)             →  Stroke(C01, left, Press)
  60        Release C01        →  Stroke(C01, left, Release)
  80        Release Muhenkan   →  （なし。同時打鍵に使った親指キー）
```

テストの記述用に、この表を読む小さな補助関数を `tests/` に置く。
