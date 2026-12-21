//! セッション（data-model.md §8、contracts/engine-api.md の「セッション」、research.md R-11、R-14）。
//!
//! 入出力の方式（常駐部の `InputBackend`）が使う唯一の入口。キー操作の検出、判定、符号化をまとめ、送るストロークを返す。
//! 送ったストロークを記録し、素通しに移るときと終了のときに、送ったまま解放していないキーをすべて解放する（憲章 原則 I）。

use crate::chord::{Chord, ChordDetector, Filter};
use crate::config::Config;
use crate::encoding::{Encoder, RawStroke};
use crate::injected::Injected;
use crate::judge::{Judge, Output};
use crate::key::{KeyEvent, Timestamp};
use crate::layout::Layout;
use crate::trace::{TraceEvent, TraceSink};

/// 入出力の方式への指示。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    /// 続ける
    Continue,
    /// 終了する（緊急脱出。FR-024）。送ったまま解放していないキーの解放は、出力に入れてある
    Exit,
}

/// セッションの状態（data-model.md §8）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionState {
    /// 変換している
    Active,
    /// すべて素通し（FR-023）
    Bypassed,
    /// エラーのため素通し（FR-025）。切替では戻らない
    Failsafe,
}

/// 判定より前の段から送るストロークへの変換までをまとめたもの。
pub struct Session {
    state: SessionState,
    chords: ChordDetector,
    judge: Judge,
    encoder: Encoder,
    injected: Injected,
    /// 判定の出力を受ける作業用のバッファ（キー処理の経路でメモリ確保を繰り返さないため。憲章 原則 V）
    outputs: Vec<Output>,
}

impl Session {
    pub fn new(config: &Config, layout: &Layout, trace: Box<dyn TraceSink>) -> Self {
        let mut judge = Judge::new(&config.judge_config(), layout, trace);
        judge.set_trace_enabled(config.log.debug);
        Self {
            state: SessionState::Active,
            chords: ChordDetector::new(&config.toggle.keys),
            judge,
            encoder: Encoder::new(layout),
            injected: Injected::default(),
            outputs: Vec::with_capacity(16),
        }
    }

    /// 入出力の方式が作った記録（`TraceEvent::Timing` など）を、判定と同じ記録先に渡す。
    pub fn trace(&mut self, event: TraceEvent) {
        self.judge.trace(event);
    }

    /// 今の状態。
    pub fn state(&self) -> SessionState {
        self.state
    }

    /// 受け取ったキーイベントを処理し、送るストロークを `out` に追加する（`out` の前の内容は消さない）。
    pub fn on_input(&mut self, event: KeyEvent, out: &mut Vec<RawStroke>) -> Control {
        let start = out.len();
        let toggle_enabled = self.state != SessionState::Failsafe;
        let control = match self.chords.on_event(&event, toggle_enabled) {
            Filter::Swallow => Control::Continue,
            Filter::Fired(Chord::Emergency) => {
                // 判定待ちのキーは確定しない（余分な文字を出さない）。送ったキーをすべて解放して終わる
                self.injected.release_all(out);
                return Control::Exit;
            }
            Filter::Fired(Chord::Toggle) => {
                self.switch(out);
                Control::Continue
            }
            Filter::Forward => {
                match self.state {
                    SessionState::Active => {
                        self.outputs.clear();
                        self.judge.on_event(event, &mut self.outputs);
                        self.encode(out);
                    }
                    SessionState::Bypassed | SessionState::Failsafe => out.push(RawStroke {
                        key: event.key,
                        action: event.action,
                    }),
                }
                Control::Continue
            }
        };
        self.record(&out[start..]);
        control
    }

    /// 変換と素通しを切り替える（メニューの「変換を止める・再開する」。specs/002-tray-resident/data-model.md §1）。
    /// 切替のキー操作と同じ処理で、`Active` なら判定待ちを確定し、送ったキーを解放して `Bypassed` に、
    /// `Bypassed` なら `Active` に戻る。`Failsafe` では何もしない。送るストロークを `out` に追加する。
    pub fn toggle(&mut self, out: &mut Vec<RawStroke>) {
        let start = out.len();
        self.switch(out);
        self.record(&out[start..]);
    }

    /// 期限が来たときに呼ぶ。`now` が期限より前なら何もしない。
    pub fn on_timer(&mut self, now: Timestamp, out: &mut Vec<RawStroke>) {
        if self.state != SessionState::Active {
            return;
        }
        let start = out.len();
        self.outputs.clear();
        self.judge.on_timer(now, &mut self.outputs);
        self.encode(out);
        self.record(&out[start..]);
    }

    /// 次に `on_timer` を呼ぶべき時刻。判定待ちがなければ `None`。
    pub fn next_deadline(&self) -> Option<Timestamp> {
        match self.state {
            SessionState::Active => self.judge.next_deadline(),
            _ => None,
        }
    }

    /// 新しい設定に切り替える（FR-022）。判定待ちのキーを先に確定して、そのストロークを `out` に追加する。
    /// 切替のキー操作も新しい設定にする。押下中のキーの状態は保つ。
    pub fn apply_config(&mut self, config: &Config, out: &mut Vec<RawStroke>) {
        let start = out.len();
        self.outputs.clear();
        self.judge
            .set_config(&config.judge_config(), &mut self.outputs);
        self.encode(out);
        self.chords.set_toggle(&config.toggle.keys);
        self.judge.set_trace_enabled(config.log.debug);
        self.record(&out[start..]);
    }

    /// 回復不能なエラーや、終了の要求（Ctrl+C など）のときに呼ぶ（FR-025）。
    /// 送ったまま解放していないキーの解放をすべて `out` に追加し、以後は素通しにする（`Failsafe`）。
    /// 判定待ちのキーは確定しない。
    pub fn release_all(&mut self, out: &mut Vec<RawStroke>) {
        self.injected.release_all(out);
        self.judge.reset();
        self.state = SessionState::Failsafe;
    }

    /// 切替の本体（`toggle` と切替のキー操作が使う）。送ったストロークの記録は呼び出し側で行う。
    fn switch(&mut self, out: &mut Vec<RawStroke>) {
        match self.state {
            SessionState::Active => self.leave_active(SessionState::Bypassed, out),
            SessionState::Bypassed => self.state = SessionState::Active,
            SessionState::Failsafe => {}
        }
    }

    /// `Active` から素通しに移る: 判定待ちのキーを確定してから、送ったキーをすべて解放する。
    fn leave_active(&mut self, to: SessionState, out: &mut Vec<RawStroke>) {
        self.outputs.clear();
        self.judge.flush(&mut self.outputs);
        let start = out.len();
        self.encode(out);
        self.injected.record_all(&out[start..]);
        self.injected.release_all(out);
        self.judge.reset();
        self.state = to;
    }

    fn encode(&self, out: &mut Vec<RawStroke>) {
        for output in &self.outputs {
            self.encoder.encode(output, out);
        }
    }

    fn record(&mut self, strokes: &[RawStroke]) {
        if strokes.is_empty() {
            return;
        }
        self.injected.record_all(strokes);
        let count = u16::try_from(self.injected.count()).unwrap_or(u16::MAX);
        self.judge.trace(TraceEvent::Injected { count });
    }
}

/// どのキーが押されたかを出さない（FR-026。キーロガーにしない）。
impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("state", &self.state)
            .field("judge", &self.judge)
            .field("injected", &self.injected)
            .finish_non_exhaustive()
    }
}
