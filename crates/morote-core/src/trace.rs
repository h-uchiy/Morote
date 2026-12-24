//! 判定の状態遷移の記録（data-model.md §10、FR-026、SC-011）。
//!
//! 誤判定や暴走の調査のための記録である。本ソフトをキーロガーにしないため、
//! 記録の型は物理キー（`PhysicalKey`）も文字も持たない。キーは種類（`KeyKind`）に変換してから入れる。
//! 記録の出力先はエンジンが知らない。常駐部が `TraceSink` を実装して渡す（憲章 原則 VII 依存性逆転）。

use crate::key::Timestamp;
use crate::layout::FaceId;

/// キーの種類（data-model.md §10）。物理キーから種類への変換は一方向で、種類から物理キーは復元できない。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum KeyKind {
    /// 配列表の文字キー
    Char,
    /// 設定で左の親指キーにした物理キー
    LeftThumb,
    /// 設定で右の親指キーにした物理キー
    RightThumb,
    /// Shift・Ctrl・Alt・Windows キー
    Modifier,
    /// それ以外のキー
    Other,
}

/// 入力の種類。リピートは、押下中のキーの押下が続いたものをエンジンが判断する。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum InputAction {
    Press,
    Release,
    Repeat,
}

/// 判定待ちの状態の名前（data-model.md §5）。キーそのものは持たない。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PendingState {
    /// 待ちなし
    Idle,
    /// 文字キー C の判定待ち
    Char,
    /// 文字キー C → 親指キー M の判定待ち
    CharThumb,
    /// 親指キー M の判定待ち
    Thumb,
    /// 親指キー M → 文字キー C の判定待ち
    ThumbChar,
}

/// 判定に適用した規則（data-model.md §10 `TraceEvent.Decision.rule`）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Rule {
    /// 期限の到来（FR-002、本文 5.2・5.3）
    Deadline,
    /// 判定待ちのキーの解放（FR-002、本文 5.3・5.5）
    Released,
    /// 別の文字キーの押下（FR-002、本文 5.3）
    NextChar,
    /// 別の親指キーの押下（本文 5.2）
    NextThumb,
    /// 3 打鍵の振り分け（FR-004、本文 5.4.2）
    ThreeKeys,
    /// 逐次打鍵の判定 t1 > t2 × n（FR-005、本文 5.5.2）
    Overlap,
    /// 修飾キー・変換対象外のキー・設定の切替・無効化による確定（FR-008、FR-022）
    Forced,
    /// 文字キーを押してから判定時間を過ぎた後に押した親指キーとの同時打鍵（リピートさせない設定。specs/003-dedicated-thumb-shift の FR-004）
    LateThumb,
}

/// 判定結果の種類。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Verdict {
    /// 単独打鍵
    Single,
    /// 同時打鍵
    Simultaneous,
    /// 逐次打鍵（同時打鍵ではないと判定した）
    Sequential,
}

/// 出力の種類。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum OutputKind {
    /// 判定結果（物理キー + 面）
    Stroke,
    /// 変換しないキーイベントの素通し
    Pass,
}

/// 判定の状態遷移の記録（data-model.md §10）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TraceEvent {
    /// 入力（`TraceEvent.Input`）
    Input {
        kind: KeyKind,
        action: InputAction,
        time: Timestamp,
    },
    /// 判定待ちの状態の変化（`TraceEvent.Transition`）
    Transition {
        from: PendingState,
        to: PendingState,
        deadline: Option<Timestamp>,
    },
    /// 判定（`TraceEvent.Decision`）。t1・t2・t3 はマイクロ秒
    Decision {
        rule: Rule,
        t1: Option<u64>,
        t2: Option<u64>,
        t3: Option<u64>,
        verdict: Verdict,
        face: FaceId,
    },
    /// 出力（`TraceEvent.Emit`）
    Emit {
        kind: KeyKind,
        output: OutputKind,
        action: InputAction,
        strokes: u8,
    },
    /// 同時打鍵の親指キーが離されたため、文字キーのリピートを止めた（`TraceEvent.RepeatStopped`）
    RepeatStopped { kind: KeyKind },
    /// 送ったまま解放していないキーの数（`TraceEvent.Injected`）
    Injected { count: u16 },
    /// 入出力の方式が記録する遅延（`TraceEvent.Timing`、SC-002 の確認用）。マイクロ秒
    Timing {
        /// 期限で起きたときの遅れ（実際に起きた時刻 − 期限）。キーの受信で起きたときは `None`
        lateness: Option<u64>,
        /// 受け取ってから送り終えるまでの処理時間
        processing: u64,
    },
}

/// 記録を受け取る。
///
/// 契約: `record` は呼び出し元をブロックしてはならない（キー処理の経路で呼ばれるため。憲章 原則 V）。
pub trait TraceSink {
    fn record(&mut self, event: &TraceEvent);

    /// 詳細レベル（設定の `log.debug`）を切り替える。起動時と設定の反映のたびに `Session` が呼ぶ。
    /// 既定の実装は何もしない（常に記録する）。
    fn set_enabled(&mut self, _enabled: bool) {}
}

/// 何もしない実装。詳細レベルが無効のときとテストで使う。
#[derive(Clone, Copy, Default, Debug)]
pub struct NoTrace;

impl TraceSink for NoTrace {
    fn record(&mut self, _event: &TraceEvent) {}
}
