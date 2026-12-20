//! セッション（data-model.md §8、contracts/engine-api.md の「セッション」、research.md R-14）。
//!
//! 入出力の方式（常駐部の `InputBackend`）が使う唯一の入口。判定と符号化をまとめ、送るストロークを返す。
//! この段階では状態は `Active` だけ（切替・緊急脱出・一括解放は tasks.md の US2 の作業で足す）。

use crate::config::Config;
use crate::encoding::{Encoder, RawStroke};
use crate::judge::{Judge, Output};
use crate::key::{KeyEvent, Timestamp};
use crate::layout::Layout;
use crate::trace::TraceSink;

/// 入出力の方式への指示。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    /// 続ける
    Continue,
    /// 終了する（緊急脱出。FR-024）
    Exit,
}

/// 判定より前の段から送るストロークへの変換までをまとめたもの。
pub struct Session {
    judge: Judge,
    encoder: Encoder,
    /// 判定の出力を受ける作業用のバッファ（キー処理の経路でメモリ確保を繰り返さないため。憲章 原則 V）
    outputs: Vec<Output>,
}

impl Session {
    pub fn new(config: &Config, layout: &Layout, trace: Box<dyn TraceSink>) -> Self {
        Self {
            judge: Judge::new(&config.judge_config(), layout, trace),
            encoder: Encoder::new(layout),
            outputs: Vec::with_capacity(16),
        }
    }

    /// 受け取ったキーイベントを処理し、送るストロークを `out` に追加する。
    pub fn on_input(&mut self, event: KeyEvent, out: &mut Vec<RawStroke>) -> Control {
        self.outputs.clear();
        self.judge.on_event(event, &mut self.outputs);
        self.encode(out);
        Control::Continue
    }

    /// 期限が来たときに呼ぶ。`now` が期限より前なら何もしない。
    pub fn on_timer(&mut self, now: Timestamp, out: &mut Vec<RawStroke>) {
        self.outputs.clear();
        self.judge.on_timer(now, &mut self.outputs);
        self.encode(out);
    }

    /// 次に `on_timer` を呼ぶべき時刻。判定待ちがなければ `None`。
    pub fn next_deadline(&self) -> Option<Timestamp> {
        self.judge.next_deadline()
    }

    fn encode(&self, out: &mut Vec<RawStroke>) {
        for output in &self.outputs {
            self.encoder.encode(output, out);
        }
    }
}

/// どのキーが押されたかを出さない（FR-026。キーロガーにしない）。
impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("judge", &self.judge)
            .finish_non_exhaustive()
    }
}
