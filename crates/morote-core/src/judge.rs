//! 同時打鍵の判定（data-model.md §4、§5、contracts/engine-api.md の「判定」）。
//!
//! NICOLA 規格書 本文 5 の判定を、判定待ちのキー（最大 2 つ）を持つ状態機械として実装する。
//! 時刻は呼び出し側から受け取り、自分では時計を読まない（憲章 原則 II）。
//! 出力は呼び出し側のバッファに追加し、キー処理の経路でメモリ確保を繰り返さない（憲章 原則 V）。

use crate::config::{JudgeConfig, Unlimited};
use crate::key::{KeyAction, KeyEvent, PhysicalKey, Timestamp};
use crate::layout::{FaceId, Layout, Role};
use crate::trace::{
    InputAction, KeyKind, OutputKind, PendingState, Rule, TraceEvent, TraceSink, Verdict,
};

/// エンジンの出力（data-model.md §4 `Output`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Output {
    /// 判定結果。物理キー `key` がこの面で押された（離された）
    Stroke {
        key: PhysicalKey,
        face: FaceId,
        action: KeyAction,
    },
    /// 変換しないキーイベントをそのまま届ける
    Pass(KeyEvent),
}

/// 判定待ちの状態（data-model.md §5 `Judge.pending`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pending {
    /// 待ちなし
    Idle,
    /// C 待ち
    Char { c: PhysicalKey, tc: Timestamp },
    /// C→M 待ち
    CharThumb {
        c: PhysicalKey,
        tc: Timestamp,
        m: PhysicalKey,
        tm: Timestamp,
        face: FaceId,
    },
    /// M 待ち
    Thumb {
        m: PhysicalKey,
        tm: Timestamp,
        face: FaceId,
    },
    /// M→C 待ち
    ThumbChar {
        m: PhysicalKey,
        tm: Timestamp,
        face: FaceId,
        c: PhysicalKey,
        tc: Timestamp,
    },
}

/// 押下中のキーと、その押下をどう出力したか（data-model.md §5 `Judge.held`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Held {
    /// 判定待ち（まだ何も出力していない）
    Pending,
    /// 文字キーとして、この面で出力した。`partner` は同時打鍵に使った親指キー
    Char {
        face: FaceId,
        partner: Option<PhysicalKey>,
        repeat_stopped: bool,
    },
    /// 同時打鍵に使った親指キー（解放を届けない）
    Consumed,
    /// 素通しで出力した（単独打鍵の親指キーを含む）
    Passed,
}

/// 押下中のキーの数の目安。これを超えるとバッファを広げる（めったに起きない）。
const HELD_CAPACITY: usize = 16;

/// 判定エンジン（data-model.md §5 `Judge`）。
pub struct Judge {
    /// 判定時間 T（マイクロ秒）
    time_us: u64,
    /// 係数 n の 1000 倍（t1 > t2 × n の比較を整数で正確に行うため）
    factor_milli: u64,
    left_thumb: PhysicalKey,
    right_thumb: PhysicalKey,
    /// 親指キーの単独打鍵を届けるか（specs/003-dedicated-thumb-shift の FR-001）
    thumb_single_stroke: bool,
    /// 判定時間を過ぎても同時打鍵とみなす方式（specs/003-dedicated-thumb-shift の FR-003）
    unlimited: Unlimited,
    normal_face: FaceId,
    left_face: FaceId,
    right_face: FaceId,
    pending: Pending,
    held: Vec<(PhysicalKey, Held)>,
    trace: Box<dyn TraceSink>,
}

impl std::fmt::Debug for Judge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // 押下中のキーは打鍵の内容なので表示しない（FR-026）。
        f.debug_struct("Judge")
            .field("time_us", &self.time_us)
            .field("state", &self.state_name())
            .field("held", &self.held.len())
            .finish_non_exhaustive()
    }
}

impl Judge {
    /// 設定と配列表から判定器を作る。状態遷移は `trace` に渡す。
    ///
    /// 配列表に左右の親指キーの面がなければ panic する（同梱の NICOLA 配列表にはある）。
    pub fn new(config: &JudgeConfig, layout: &Layout, trace: Box<dyn TraceSink>) -> Self {
        Self {
            time_us: config.time_us,
            factor_milli: (config.sequential_factor * 1000.0).round() as u64,
            left_thumb: config.left_thumb,
            right_thumb: config.right_thumb,
            thumb_single_stroke: config.thumb_single_stroke,
            unlimited: config.unlimited,
            normal_face: layout.normal_face(),
            left_face: layout
                .face_for(Role::LeftThumb)
                .expect("配列表に左親指の面がある"),
            right_face: layout
                .face_for(Role::RightThumb)
                .expect("配列表に右親指の面がある"),
            pending: Pending::Idle,
            held: Vec::with_capacity(HELD_CAPACITY),
            trace,
        }
    }

    /// キーイベントを 1 つ処理し、確定した出力を `out` に追加する。
    /// 事前条件: `event.time` は前回の呼び出しの時刻以上である。
    pub fn on_event(&mut self, event: KeyEvent, out: &mut Vec<Output>) {
        // 期限を過ぎた判定待ちを先に確定する。期限ちょうどのイベントは判定時間内として扱う。
        while let Some(deadline) = self.next_deadline() {
            if deadline >= event.time {
                break;
            }
            self.decide_pending(Rule::Deadline, out);
        }
        match event.action {
            KeyAction::Press => self.on_press(event, out),
            KeyAction::Release => self.on_release(event, out),
        }
    }

    /// 期限が来たときに呼ぶ。`now` が期限より前なら何もしない。
    pub fn on_timer(&mut self, now: Timestamp, out: &mut Vec<Output>) {
        while let Some(deadline) = self.next_deadline() {
            if deadline > now {
                break;
            }
            self.decide_pending(Rule::Deadline, out);
        }
    }

    /// 次に `on_timer` を呼ぶべき時刻。判定待ちがなければ `None`。
    pub fn next_deadline(&self) -> Option<Timestamp> {
        match self.pending {
            Pending::Idle => None,
            // 003 の plan.md「判定」の 3: どちらが先でも無限なら、文字キーの判定待ちに期限はない。
            Pending::Char { .. } if self.unlimited == Unlimited::Both => None,
            Pending::Char { tc, .. } => Some(tc + self.time_us),
            Pending::CharThumb { tc, tm, .. } => Some(tm + (tm - tc)),
            Pending::Thumb { tm, .. } => Some(tm + self.time_us),
            Pending::ThumbChar { tm, tc, .. } => Some(tc + (tc - tm)),
        }
    }

    /// 判定待ちのキーをすべて確定する（設定の切替、無効化、終了の前に呼ぶ）。
    pub fn flush(&mut self, out: &mut Vec<Output>) {
        self.decide_pending(Rule::Forced, out);
    }

    /// 新しい設定に切り替える（FR-022）。判定待ちのキーを先に確定し、その出力を `out` に追加する。
    /// 押下中のキー（確定済み）の状態は保つので、切り替える前に押したキーの解放も対になる。
    pub fn set_config(&mut self, config: &JudgeConfig, out: &mut Vec<Output>) {
        self.flush(out);
        self.time_us = config.time_us;
        self.factor_milli = (config.sequential_factor * 1000.0).round() as u64;
        self.left_thumb = config.left_thumb;
        self.right_thumb = config.right_thumb;
        self.thumb_single_stroke = config.thumb_single_stroke;
        self.unlimited = config.unlimited;
    }

    /// 判定待ちと押下中のキーの状態をすべて捨てる。`flush` と、送ったキーの一括解放の後に呼ぶ
    /// （素通しに移るとき。素通しの間のキーイベントは判定を通らないので、古い状態を残さない）。
    pub fn reset(&mut self) {
        self.pending = Pending::Idle;
        self.held.clear();
    }

    fn on_press(&mut self, event: KeyEvent, out: &mut Vec<Output>) {
        let key = event.key;
        let kind = self.kind(key);
        if let Some(held) = self.held(key) {
            self.record(TraceEvent::Input {
                kind,
                action: InputAction::Repeat,
                time: event.time,
            });
            self.on_repeat(event, kind, held, out);
            return;
        }
        self.record(TraceEvent::Input {
            kind,
            action: InputAction::Press,
            time: event.time,
        });

        if kind == KeyKind::Modifier || kind == KeyKind::Other || self.modifier_held() {
            // 修飾キー・変換対象外のキーは、判定待ちを確定してから素通しにする（FR-008）。
            // 修飾キーの押下中は、すべて素通しにする。
            self.decide_pending(Rule::Forced, out);
            self.pass(event, kind, Held::Passed, out);
            return;
        }

        let t = event.time;
        if let Some(face) = self.thumb_face(key) {
            match self.pending {
                Pending::Idle => {
                    self.wait_thumb(key, t, face);
                }
                Pending::Char { c, tc } if t - tc > self.time_us => {
                    // 判定時間を過ぎて C 待ちが残っているのは、どちらが先でも無限のときだけ（003 の FR-007）。
                    self.confirm_char_with(
                        c,
                        face,
                        key,
                        Rule::Continuous,
                        (Some(t - tc), None),
                        out,
                    );
                    self.set_pending(Pending::Idle);
                }
                Pending::Char { c, tc } => {
                    self.set_held(key, Held::Pending);
                    self.set_pending(Pending::CharThumb {
                        c,
                        tc,
                        m: key,
                        tm: t,
                        face,
                    });
                }
                Pending::CharThumb {
                    c, m, face: mface, ..
                } => {
                    // 別の親指キー: C は先の親指キーとの同時打鍵とし、新しい親指キーの判定に移る。
                    self.confirm_char(
                        c,
                        mface,
                        Some(m),
                        Rule::NextThumb,
                        Verdict::Simultaneous,
                        None,
                        out,
                    );
                    self.consume(m);
                    self.wait_thumb(key, t, face);
                }
                Pending::Thumb { m, tm, .. } => {
                    // 本文 5.2: 先の親指キーは単独打鍵。
                    self.confirm_thumb_single(m, tm, Rule::NextThumb, out);
                    self.wait_thumb(key, t, face);
                }
                Pending::ThumbChar {
                    m,
                    tm,
                    face: mface,
                    c,
                    tc,
                } => {
                    // FR-004 の後半: 文字キーは押下時刻の差が小さい親指キーと組む（等しければ先の親指キー）。
                    let d1 = tc - tm;
                    let d2 = t - tc;
                    let times = (Some(d1), Some(d2));
                    if d1 <= d2 {
                        self.confirm_char_with(c, mface, m, Rule::ThreeKeys, times, out);
                        self.wait_thumb(key, t, face);
                    } else {
                        self.confirm_thumb_single(m, tm, Rule::ThreeKeys, out);
                        self.set_held(key, Held::Pending);
                        self.confirm_char_with(c, face, key, Rule::ThreeKeys, times, out);
                        self.set_pending(Pending::Idle);
                    }
                }
            }
            return;
        }

        // 文字キー
        match self.pending {
            Pending::Idle => self.start_char(key, t, out),
            Pending::Char { c, .. } => {
                // 本文 5.3 図 3: 別の文字キーの押下で、先の文字キーは単独打鍵。
                self.confirm_char(
                    c,
                    self.normal_face,
                    None,
                    Rule::NextChar,
                    Verdict::Single,
                    None,
                    out,
                );
                self.start_char(key, t, out);
            }
            Pending::CharThumb { c, tc, m, tm, face } => {
                // 本文 5.4.2: 親指キーは押下時刻がより近い文字キーと組む（t1 ≦ t3 なら先の文字キー）。
                let t1 = tm - tc;
                let t3 = t - tm;
                let times = (Some(t1), Some(t3));
                if t1 <= t3 {
                    self.confirm_char_with(c, face, m, Rule::ThreeKeys, times, out);
                    self.start_char(key, t, out);
                } else {
                    self.confirm_char(
                        c,
                        self.normal_face,
                        None,
                        Rule::ThreeKeys,
                        Verdict::Single,
                        Some(times),
                        out,
                    );
                    self.set_held(key, Held::Pending);
                    self.confirm_char_with(key, face, m, Rule::ThreeKeys, times, out);
                    self.set_pending(Pending::Idle);
                }
            }
            Pending::Thumb { m, tm, face } => {
                self.set_held(key, Held::Pending);
                self.set_pending(Pending::ThumbChar {
                    m,
                    tm,
                    face,
                    c: key,
                    tc: t,
                });
            }
            Pending::ThumbChar { m, face, c, .. } => {
                self.confirm_char_with(c, face, m, Rule::NextChar, (None, None), out);
                self.start_char(key, t, out);
            }
        }
    }

    /// 押下中のキーの押下がもう一度来た（リピート。FR-010、参考 7）。
    fn on_repeat(&mut self, event: KeyEvent, kind: KeyKind, held: Held, out: &mut Vec<Output>) {
        match held {
            // 判定待ちのキーのリピートは無視する。同時打鍵に使った親指キーのリピートも届けない。
            Held::Pending | Held::Consumed => {}
            Held::Char {
                face,
                repeat_stopped,
                ..
            } => {
                if repeat_stopped {
                    return;
                }
                out.push(Output::Stroke {
                    key: event.key,
                    face,
                    action: KeyAction::Press,
                });
                self.record_emit(kind, OutputKind::Stroke, InputAction::Repeat);
            }
            Held::Passed => {
                out.push(Output::Pass(event));
                self.record_emit(kind, OutputKind::Pass, InputAction::Repeat);
            }
        }
    }

    fn on_release(&mut self, event: KeyEvent, out: &mut Vec<Output>) {
        let key = event.key;
        let kind = self.kind(key);
        self.record(TraceEvent::Input {
            kind,
            action: InputAction::Release,
            time: event.time,
        });
        let Some(held) = self.held(key) else {
            // 押下を受け取っていないキーの解放は、そのまま出力する（押下と解放の対を保つ。憲章 原則 I）。
            out.push(Output::Pass(event));
            self.record_emit(kind, OutputKind::Pass, InputAction::Release);
            return;
        };
        if held == Held::Pending {
            // 判定待ちのキーの解放で確定する。確定の出力の直後に、このキーの解放を出力する。
            self.decide_on_release(key, event.time, out);
        }
        let held = self
            .held(key)
            .expect("確定後も押下中のキーとして残っている");
        self.remove_held(key);
        match held {
            Held::Char { face, .. } => {
                out.push(Output::Stroke {
                    key,
                    face,
                    action: KeyAction::Release,
                });
                self.record_emit(kind, OutputKind::Stroke, InputAction::Release);
            }
            Held::Passed => {
                out.push(Output::Pass(event));
                self.record_emit(kind, OutputKind::Pass, InputAction::Release);
            }
            Held::Consumed => self.stop_repeats_of(key),
            Held::Pending => {
                // 逐次打鍵（C→M 待ちで C を離した）では親指キーが判定待ちに残るが、離したのは C なのでここには来ない。
                unreachable!("解放したキーは確定済み")
            }
        }
    }

    /// 判定待ちのキー `key` が時刻 `t` に離された。
    fn decide_on_release(&mut self, key: PhysicalKey, t: Timestamp, out: &mut Vec<Output>) {
        match self.pending {
            Pending::Idle => {}
            Pending::Char { c, .. } => {
                // 本文 5.3 図 2
                self.confirm_char(
                    c,
                    self.normal_face,
                    None,
                    Rule::Released,
                    Verdict::Single,
                    None,
                    out,
                );
                self.set_pending(Pending::Idle);
            }
            Pending::CharThumb { c, tc, m, tm, face } => {
                if key == c {
                    // 本文 5.5.2: t1 > t2 × n なら逐次打鍵、そうでなければ同時打鍵。
                    let t1 = tm - tc;
                    let t2 = t - tm;
                    if t1 * 1000 > t2 * self.factor_milli {
                        self.confirm_char(
                            c,
                            self.normal_face,
                            None,
                            Rule::Overlap,
                            Verdict::Sequential,
                            Some((Some(t1), Some(t2))),
                            out,
                        );
                        // 親指キーはその後の判定に回る（期限は M 押下 + T のまま）。
                        self.set_pending(Pending::Thumb { m, tm, face });
                    } else {
                        self.confirm_char_with(
                            c,
                            face,
                            m,
                            Rule::Overlap,
                            (Some(t1), Some(t2)),
                            out,
                        );
                        self.set_pending(Pending::Idle);
                    }
                } else {
                    // 親指キーを先に離した: 同時打鍵とする（期限が来た場合と同じ）。
                    self.confirm_char_with(c, face, m, Rule::Released, (None, None), out);
                    self.set_pending(Pending::Idle);
                }
            }
            Pending::Thumb { m, tm, .. } => {
                // 本文 5.5: 文字キーが押されないまま離された親指キーは単独打鍵。
                self.confirm_thumb_single(m, tm, Rule::Released, out);
                self.set_pending(Pending::Idle);
            }
            Pending::ThumbChar { m, face, c, .. } => {
                self.confirm_char_with(c, face, m, Rule::Released, (None, None), out);
                self.set_pending(Pending::Idle);
            }
        }
    }

    /// 判定待ちを「期限が来た」ときの規則で確定する。`rule` は記録に使う。
    fn decide_pending(&mut self, rule: Rule, out: &mut Vec<Output>) {
        match self.pending {
            Pending::Idle => return,
            Pending::Char { c, .. } => {
                self.confirm_char(c, self.normal_face, None, rule, Verdict::Single, None, out);
            }
            Pending::CharThumb { c, m, face, .. } | Pending::ThumbChar { c, m, face, .. } => {
                self.confirm_char_with(c, face, m, rule, (None, None), out);
            }
            Pending::Thumb { m, tm, .. } => self.confirm_thumb_single(m, tm, rule, out),
        }
        self.set_pending(Pending::Idle);
    }

    /// 文字キー `c` の判定を始める。押し続けている親指キーがあり、無限の方式なら、その面ですぐ確定する
    /// （連続シフト。003 の plan.md「判定」の 2）。そうでなければ「C 待ち」へ。
    fn start_char(&mut self, c: PhysicalKey, tc: Timestamp, out: &mut Vec<Output>) {
        let Some((m, face)) = self.shifting_thumb() else {
            self.wait_char(c, tc);
            return;
        };
        self.set_pending(Pending::Idle);
        self.confirm_char(
            c,
            face,
            Some(m),
            Rule::Continuous,
            Verdict::Simultaneous,
            None,
            out,
        );
    }

    /// 連続シフトに使う親指キーとその面。無限の方式で、判定を終えて押し続けている親指キー（`Consumed`）のうち、
    /// 後から押したほう（`held` で後ろにあるほう）。
    fn shifting_thumb(&self) -> Option<(PhysicalKey, FaceId)> {
        if self.unlimited == Unlimited::Off {
            return None;
        }
        self.held.iter().rev().find_map(|&(key, held)| match held {
            Held::Consumed => self.thumb_face(key).map(|face| (key, face)),
            _ => None,
        })
    }

    fn wait_char(&mut self, c: PhysicalKey, tc: Timestamp) {
        self.set_held(c, Held::Pending);
        self.set_pending(Pending::Char { c, tc });
    }

    fn wait_thumb(&mut self, m: PhysicalKey, tm: Timestamp, face: FaceId) {
        self.set_held(m, Held::Pending);
        self.set_pending(Pending::Thumb { m, tm, face });
    }

    /// 文字キー `c` を親指キー `m` との同時打鍵として確定する。`m` は解放を届けない。
    fn confirm_char_with(
        &mut self,
        c: PhysicalKey,
        face: FaceId,
        m: PhysicalKey,
        rule: Rule,
        times: (Option<u64>, Option<u64>),
        out: &mut Vec<Output>,
    ) {
        self.confirm_char(
            c,
            face,
            Some(m),
            rule,
            Verdict::Simultaneous,
            Some(times),
            out,
        );
        self.consume(m);
    }

    #[allow(clippy::too_many_arguments)]
    fn confirm_char(
        &mut self,
        c: PhysicalKey,
        face: FaceId,
        partner: Option<PhysicalKey>,
        rule: Rule,
        verdict: Verdict,
        times: Option<(Option<u64>, Option<u64>)>,
        out: &mut Vec<Output>,
    ) {
        let (t1, t2_or_t3) = times.unwrap_or((None, None));
        let (t2, t3) = match rule {
            Rule::ThreeKeys => (None, t2_or_t3),
            _ => (t2_or_t3, None),
        };
        self.record(TraceEvent::Decision {
            rule,
            t1,
            t2,
            t3,
            verdict,
            face,
        });
        self.set_held(
            c,
            Held::Char {
                face,
                partner,
                repeat_stopped: false,
            },
        );
        out.push(Output::Stroke {
            key: c,
            face,
            action: KeyAction::Press,
        });
        self.record_emit(KeyKind::Char, OutputKind::Stroke, InputAction::Press);
    }

    /// 親指キー `m` を単独打鍵として確定し、押下を素通しで出力する（FR-009）。
    /// 単独打鍵を届けない設定（003）では何も出力せず、`m` を同時打鍵に使った親指キーと同じに扱う。
    fn confirm_thumb_single(
        &mut self,
        m: PhysicalKey,
        tm: Timestamp,
        rule: Rule,
        out: &mut Vec<Output>,
    ) {
        self.record(TraceEvent::Decision {
            rule,
            t1: None,
            t2: None,
            t3: None,
            verdict: Verdict::Single,
            face: self.normal_face,
        });
        if !self.thumb_single_stroke {
            // 003 の FR-002: 単独打鍵を届けない。解放もリピートも届けない（押下と解放の対は保たれる）。
            self.consume(m);
            return;
        }
        let kind = self.kind(m);
        self.pass(
            KeyEvent {
                key: m,
                action: KeyAction::Press,
                time: tm,
            },
            kind,
            Held::Passed,
            out,
        );
    }

    fn pass(&mut self, event: KeyEvent, kind: KeyKind, held: Held, out: &mut Vec<Output>) {
        self.set_held(event.key, held);
        out.push(Output::Pass(event));
        self.record_emit(kind, OutputKind::Pass, InputAction::Press);
    }

    fn consume(&mut self, m: PhysicalKey) {
        self.set_held(m, Held::Consumed);
    }

    /// 同時打鍵に使った親指キー `m` が離された: その相手の文字キーのリピートを止める（FR-010）。
    fn stop_repeats_of(&mut self, m: PhysicalKey) {
        let mut stopped = false;
        for (_, held) in &mut self.held {
            if let Held::Char {
                partner: Some(partner),
                repeat_stopped,
                ..
            } = held
                && *partner == m
                && !*repeat_stopped
            {
                *repeat_stopped = true;
                stopped = true;
            }
        }
        if stopped {
            self.record(TraceEvent::RepeatStopped {
                kind: KeyKind::Char,
            });
        }
    }

    fn set_pending(&mut self, pending: Pending) {
        let from = self.state_name();
        self.pending = pending;
        let to = self.state_name();
        let deadline = self.next_deadline();
        self.record(TraceEvent::Transition { from, to, deadline });
    }

    fn state_name(&self) -> PendingState {
        match self.pending {
            Pending::Idle => PendingState::Idle,
            Pending::Char { .. } => PendingState::Char,
            Pending::CharThumb { .. } => PendingState::CharThumb,
            Pending::Thumb { .. } => PendingState::Thumb,
            Pending::ThumbChar { .. } => PendingState::ThumbChar,
        }
    }

    fn held(&self, key: PhysicalKey) -> Option<Held> {
        self.held.iter().find(|(k, _)| *k == key).map(|(_, h)| *h)
    }

    fn set_held(&mut self, key: PhysicalKey, held: Held) {
        match self.held.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = held,
            None => self.held.push((key, held)),
        }
    }

    fn remove_held(&mut self, key: PhysicalKey) {
        self.held.retain(|(k, _)| *k != key);
    }

    fn modifier_held(&self) -> bool {
        self.held.iter().any(|(k, _)| k.is_modifier())
    }

    /// 親指キーなら、その面。
    fn thumb_face(&self, key: PhysicalKey) -> Option<FaceId> {
        if key == self.left_thumb {
            Some(self.left_face)
        } else if key == self.right_thumb {
            Some(self.right_face)
        } else {
            None
        }
    }

    /// キーの種類（data-model.md §10 `KeyKind`）。
    fn kind(&self, key: PhysicalKey) -> KeyKind {
        if key == self.left_thumb {
            KeyKind::LeftThumb
        } else if key == self.right_thumb {
            KeyKind::RightThumb
        } else if key.is_modifier() {
            KeyKind::Modifier
        } else if key.is_char_key() {
            KeyKind::Char
        } else {
            KeyKind::Other
        }
    }

    fn record_emit(&mut self, kind: KeyKind, output: OutputKind, action: InputAction) {
        self.record(TraceEvent::Emit {
            kind,
            output,
            action,
            strokes: 1,
        });
    }

    fn record(&mut self, event: TraceEvent) {
        self.trace.record(&event);
    }

    /// 記録の詳細レベル（設定の `log.debug`）を記録先に伝える。
    pub fn set_trace_enabled(&mut self, enabled: bool) {
        self.trace.set_enabled(enabled);
    }

    /// 判定の外で作った記録（`Session` の `Injected` など）を、判定と同じ記録先に渡す。
    pub fn trace(&mut self, event: TraceEvent) {
        self.record(event);
    }
}
