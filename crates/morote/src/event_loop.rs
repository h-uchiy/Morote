//! 入出力の方式に依存しない、イベントループの部品（specs/004-keyboard-hook の plan.md）。
//!
//! Interception の方式（`interception.rs`）とキーボードフックの方式（`hook.rs`）で共有する:
//! エンジンのパニックの扱い（`guarded`）、待ちの精度（`TimerResolution`）、待ち時間（`timeout_ms`）、
//! 設定・要求の処理と状態の知らせ（`Wake`）。

use morote_core::encoding::RawStroke;
use morote_core::key::Timestamp;
use morote_core::session::{Control, Session, SessionState};

use crate::backend::{Command, RunContext, StateObserver};

/// 待ちの精度を約 1 ms にする（`timeBeginPeriod(1)`。R-07）。戻すのは `Drop`。
pub(crate) struct TimerResolution;

impl TimerResolution {
    pub(crate) fn begin() -> Self {
        // SAFETY: 引数は 1 ms。対になる timeEndPeriod は Drop で呼ぶ。
        unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) };
        Self
    }
}

impl Drop for TimerResolution {
    fn drop(&mut self) {
        // SAFETY: begin で呼んだ timeBeginPeriod(1) と対にする。
        unsafe { windows_sys::Win32::Media::timeEndPeriod(1) };
    }
}

/// セッションの処理を 1 つ行う。状態が変わればログに出す。
///
/// エンジンがパニックしたら（回復不能なエラー。FR-025）、途中まで作ったストロークを捨て、
/// 送ったまま解放していないキーをすべて解放して、以後は素通しにする（`Failsafe`）。
pub(crate) fn guarded(
    session: &mut Session,
    raw: &mut Vec<RawStroke>,
    work: impl FnOnce(&mut Session, &mut Vec<RawStroke>) -> Control,
) -> Control {
    let before = session.state();
    let start = raw.len();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(session, raw)));
    let control = match result {
        Ok(control) => control,
        Err(_) => {
            raw.truncate(start);
            session.release_all(raw);
            tracing::error!(
                "判定エンジンで回復不能なエラーが起きました。押下中のキーを解放し、素通しにしました（再起動してください）"
            );
            Control::Continue
        }
    };
    let after = session.state();
    if after != before {
        match after {
            SessionState::Active => tracing::info!("変換を再開しました"),
            SessionState::Bypassed => {
                tracing::info!("変換を止めました（素通し）。もう一度切替のキー操作で再開します")
            }
            SessionState::Failsafe => {}
        }
    }
    control
}

/// 待ち時間の上限（ミリ秒。specs/002-tray-resident/research.md R-04）。
///
/// 待ちは、キーの受信か時間切れでしか起きない。停止の印や画面からの要求を、キーを押さなくても
/// この時間のうちに反映するため、期限がなくても上限で起きる。起きて要求を確かめるだけなので、負荷はほぼない。
pub(crate) const MAX_WAIT_MS: u32 = 200;

/// 期限までの待ち時間（ミリ秒、切り上げ）。期限がないか遠ければ、上限（`MAX_WAIT_MS`）。
pub(crate) fn timeout_ms(deadline: Option<Timestamp>, now: Timestamp) -> u32 {
    match deadline {
        None => MAX_WAIT_MS,
        Some(d) if d <= now => 0,
        Some(d) => {
            u32::try_from((d - now).div_ceil(1000)).map_or(MAX_WAIT_MS, |ms| ms.min(MAX_WAIT_MS))
        }
    }
}

/// 起きたときの処理のうち、方式に依存しない部分（設定の反映、画面からの要求、状態の知らせ）。
#[derive(Debug, Default)]
pub(crate) struct Wake {
    /// 最後に観察者に知らせた状態。まだ知らせていなければ `None`
    reported: Option<SessionState>,
}

impl Wake {
    /// 届いた新しい設定と要求を、届いた順にすべて処理し、送るストロークを `raw` に追加する。
    /// 新しい設定は、判定待ちのキーを確定してから反映する（FR-022、001 の research.md R-09）。
    pub(crate) fn handle_requests(
        &mut self,
        session: &mut Session,
        context: &RunContext<'_>,
        raw: &mut Vec<RawStroke>,
    ) {
        while let Ok(config) = context.configs.try_recv() {
            guarded(session, raw, |s, raw| {
                s.apply_config(&config, raw);
                Control::Continue
            });
        }
        while let Ok(command) = context.commands.try_recv() {
            match command {
                Command::Toggle => guarded(session, raw, |s, raw| {
                    s.toggle(raw);
                    Control::Continue
                }),
            };
        }
    }

    /// 状態が前に知らせたときと違えば（初回は必ず）、観察者に知らせる。
    pub(crate) fn report(&mut self, session: &Session, observer: &dyn StateObserver) {
        let state = session.state();
        if self.reported != Some(state) {
            self.reported = Some(state);
            observer.on_state(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use morote_core::config::Config;
    use morote_core::key::{KeyAction, KeyEvent, PhysicalKey};
    use morote_core::layout::nicola;
    use morote_core::trace::NoTrace;
    use std::sync::atomic::AtomicBool;

    #[test]
    /// エンジンがパニックしたら、途中のストロークを捨て、送ったキーを解放して素通しにする（FR-025）。
    fn panic_releases_keys_and_enters_failsafe() {
        let shift = PhysicalKey::from_name("LeftShift").unwrap();
        let mut session = Session::new(&Config::default(), nicola(), Box::new(NoTrace));
        let mut raw = Vec::new();
        let event = KeyEvent {
            key: shift,
            action: KeyAction::Press,
            time: 0,
        };
        guarded(&mut session, &mut raw, |s, raw| s.on_input(event, raw));
        assert_eq!(raw, [RawStroke::press(shift)]);
        raw.clear();
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {})); // テストの出力にパニックの表示を出さない
        let control = guarded(&mut session, &mut raw, |_, raw| {
            raw.push(RawStroke::press(PhysicalKey::from_name("C01").unwrap()));
            panic!("テスト用");
        });
        std::panic::set_hook(previous);
        assert_eq!(control, Control::Continue);
        assert_eq!(raw, [RawStroke::release(shift)], "途中のストロークは捨てる");
        assert_eq!(session.state(), SessionState::Failsafe);
    }

    /// 呼ばれた状態を記録する観察者。
    #[derive(Debug, Default)]
    struct Recorder(std::cell::RefCell<Vec<SessionState>>);

    impl StateObserver for Recorder {
        fn on_state(&self, state: SessionState) {
            self.0.borrow_mut().push(state);
        }
    }

    #[test]
    /// 起きたときの処理: 開始時に今の状態を知らせ、`Command::Toggle` で切り替わったら新しい状態を知らせる。
    /// 状態が変わらなければ知らせない（specs/002-tray-resident/data-model.md §2・§3）。
    fn wake_handles_toggle_and_reports_changes() {
        let mut session = Session::new(&Config::default(), nicola(), Box::new(NoTrace));
        let (_config_sender, configs) = std::sync::mpsc::channel::<Config>();
        let (command_sender, commands) = std::sync::mpsc::channel::<Command>();
        let recorder = Recorder::default();
        let stop = AtomicBool::new(false);
        let context = RunContext {
            configs: &configs,
            commands: &commands,
            observer: &recorder,
            stop: &stop,
        };
        let mut wake = Wake::default();
        let mut raw = Vec::new();
        wake.report(&session, context.observer);
        assert_eq!(*recorder.0.borrow(), [SessionState::Active], "開始時");
        // 何も届いていなければ、何もせず、知らせもしない
        wake.handle_requests(&mut session, &context, &mut raw);
        wake.report(&session, context.observer);
        assert_eq!(recorder.0.borrow().len(), 1);
        assert!(raw.is_empty());
        // 押したままのキーがあれば、切り替えるときに解放する
        let shift = PhysicalKey::from_name("LeftShift").unwrap();
        let event = KeyEvent {
            key: shift,
            action: KeyAction::Press,
            time: 0,
        };
        guarded(&mut session, &mut raw, |s, raw| s.on_input(event, raw));
        raw.clear();
        command_sender.send(Command::Toggle).unwrap();
        wake.handle_requests(&mut session, &context, &mut raw);
        wake.report(&session, context.observer);
        assert_eq!(session.state(), SessionState::Bypassed);
        assert_eq!(raw, [RawStroke::release(shift)]);
        assert_eq!(
            *recorder.0.borrow(),
            [SessionState::Active, SessionState::Bypassed]
        );
        // 2 つ届けば、届いた順に処理する（止めて、再開する）。終わりの状態が同じなら知らせない
        raw.clear();
        command_sender.send(Command::Toggle).unwrap();
        command_sender.send(Command::Toggle).unwrap();
        wake.handle_requests(&mut session, &context, &mut raw);
        wake.report(&session, context.observer);
        assert_eq!(session.state(), SessionState::Bypassed);
        assert_eq!(recorder.0.borrow().len(), 2);
        // 設定の再読み込みで状態が変わらなければ、知らせない
        _config_sender.send(Config::default()).unwrap();
        wake.handle_requests(&mut session, &context, &mut raw);
        wake.report(&session, context.observer);
        assert_eq!(recorder.0.borrow().len(), 2);
    }

    #[test]
    /// エンジンのエラーで `Failsafe` になったことも知らせる。
    fn wake_reports_failsafe() {
        let mut session = Session::new(&Config::default(), nicola(), Box::new(NoTrace));
        let recorder = Recorder::default();
        let mut wake = Wake::default();
        wake.report(&session, &recorder);
        let mut raw = Vec::new();
        session.release_all(&mut raw);
        wake.report(&session, &recorder);
        assert_eq!(
            *recorder.0.borrow(),
            [SessionState::Active, SessionState::Failsafe]
        );
    }

    #[test]
    /// 期限までの待ち時間は切り上げ。期限を過ぎていれば 0、期限がなければ上限。
    fn timeout_rounds_up() {
        assert_eq!(timeout_ms(None, 0), MAX_WAIT_MS);
        assert_eq!(timeout_ms(Some(50_000), 0), 50);
        assert_eq!(timeout_ms(Some(50_001), 0), 51);
        assert_eq!(timeout_ms(Some(10), 20), 0);
        // 期限が遠くても、上限で起きる（specs/002-tray-resident/research.md R-04）
        assert_eq!(timeout_ms(Some(10_000_000), 0), MAX_WAIT_MS);
    }
}
