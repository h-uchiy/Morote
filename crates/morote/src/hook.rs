//! キーボードフックの入出力の方式（specs/004-keyboard-hook）。
//!
//! Windows の低水準キーボードフック（`WH_KEYBOARD_LL`）でキー入力を受け取り、`SendInput` の走査コード指定で注入する。
//! Interception のドライバは使わない。文字への変換は、Interception の方式と同じく独自のキーボードレイアウトに任せる
//! （走査コードで注入するので、仮想キーはレイアウトが決める）。
//!
//! フックは `run` を呼んだスレッドで付け、そのスレッドでメッセージを回す（フックはメッセージを取り出す間に呼ばれる）。
//! フックとループは、スレッドローカルのポインタで状態（`Shared`）を共有する。
//!
//! Windows は、管理者として動いていないプロセスのフックに、管理者として実行中のアプリへのキー入力を渡さず、
//! そのアプリへの注入も通さない（UIPI）。安全なデスクトップ（ログオン画面、UAC の確認、Ctrl+Alt+Del の画面）では、フックは呼ばれない。

use std::cell::Cell;
use std::sync::atomic::Ordering;
use std::time::Instant;

use morote_core::encoding::RawStroke;
use morote_core::key::{KeyAction, KeyEvent, PhysicalKey, Timestamp};
use morote_core::session::{Control, Session};
use morote_core::trace::TraceEvent;
use windows_sys::Win32::Foundation::{GetLastError, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, SendInput,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
    LLKHF_INJECTED, LLKHF_UP, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_QUIT,
};

use crate::backend::{ExitReason, InputBackend, RunContext};
use crate::event_loop::{TimerResolution, Wake, guarded, timeout_ms};

/// 注入するキー入力に付ける印（`dwExtraInfo`。"MORO"）。ほかのアプリが自分の注入と見分けるため。
pub const MARKER: usize = 0x4D4F_524F;

/// フックが受け取ったキー入力（`KBDLLHOOKSTRUCT` の `scanCode` と `flags`）を、エンジンが扱える (物理キー, 押下/解放) にする。
/// 走査コードで表せないもの（走査コードが 0 か 0xFF より大きい）は `None`（変換せずに通す）。
pub fn to_key(scan_code: u32, flags: u32) -> Option<(PhysicalKey, KeyAction)> {
    let code = u16::try_from(scan_code)
        .ok()
        .filter(|&c| (1..=0xFF).contains(&c))?;
    let key = PhysicalKey {
        code,
        extended: flags & LLKHF_EXTENDED != 0,
    };
    let action = if flags & LLKHF_UP != 0 {
        KeyAction::Release
    } else {
        KeyAction::Press
    };
    Some((key, action))
}

/// 注入するストロークを `SendInput` の `INPUT` にする。走査コードで指定し、仮想キーは指定しない。
pub fn to_input(stroke: &RawStroke) -> INPUT {
    let mut flags = KEYEVENTF_SCANCODE;
    if stroke.key.extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if stroke.action == KeyAction::Release {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: stroke.key.code,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MARKER,
            },
        },
    }
}

/// 元のキー入力をそのまま通してよいか（004 の FR-004）。
///
/// エンジンの出力が「そのキー入力 1 つ」で、注入を待つストロークがない（`queued` が `false`）ときだけ通す。
/// それ以外は元を止めて出力を注入する（出力の順序を保つ。001 の FR-006）。
pub fn passes_original(
    key: PhysicalKey,
    action: KeyAction,
    output: &[RawStroke],
    queued: bool,
) -> bool {
    !queued && output == [RawStroke { key, action }]
}

/// フックとループが共有する状態。
struct Shared {
    /// `run` に渡されたセッション。`run` の間だけ有効で、`with_shared` の中でだけ使う
    session: *mut Session,
    start: Instant,
    /// エンジンの出力（キー入力 1 つ分）
    output: Vec<RawStroke>,
    /// 注入を待つストローク
    queue: Vec<RawStroke>,
    /// `SendInput` に渡す配列（使い回す）
    inputs: Vec<INPUT>,
    /// 緊急脱出のキー操作を受けた
    exit: bool,
}

impl Shared {
    fn now(&self) -> Timestamp {
        self.start.elapsed().as_micros() as Timestamp
    }

    fn session(&mut self) -> &mut Session {
        // SAFETY: session は run の間有効で、with_shared がポインタを抜いている間（ここ）しか使わない。
        unsafe { &mut *self.session }
    }

    /// フックが受け取ったキー入力をエンジンに渡す。元のキー入力を止めるなら `true`。
    fn on_key(&mut self, key: PhysicalKey, action: KeyAction) -> bool {
        if self.exit {
            // 緊急脱出の後、ループが戻るまでに届いたものは通す
            return false;
        }
        let time = self.now();
        let event = KeyEvent { key, action, time };
        let mut output = std::mem::take(&mut self.output);
        output.clear();
        let control = guarded(self.session(), &mut output, |s, raw| s.on_input(event, raw));
        if control == Control::Exit {
            self.exit = true;
        }
        let pass = passes_original(key, action, &output, !self.queue.is_empty());
        if !pass {
            self.queue.append(&mut output);
            self.flush();
        }
        output.clear();
        self.output = output;
        let processing = self.now().saturating_sub(time);
        self.session().trace(TraceEvent::Timing {
            lateness: None,
            processing,
        });
        !pass
    }

    /// 注入を待つストロークを、1 回の `SendInput` でまとめて注入する（ほかの入力が間に入らない）。
    fn flush(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        self.inputs.clear();
        self.inputs.extend(self.queue.iter().map(to_input));
        self.queue.clear();
        // SAFETY: inputs は有効な INPUT の配列。
        let sent = unsafe {
            SendInput(
                self.inputs.len() as u32,
                self.inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        if sent as usize != self.inputs.len() {
            tracing::warn!(
                sent,
                total = self.inputs.len(),
                "キー入力の一部を注入できませんでした"
            );
        }
    }
}

thread_local! {
    /// このスレッドで動いている `run` の共有の状態。使っている間は null にしておく。
    static SHARED: Cell<*mut Shared> = const { Cell::new(std::ptr::null_mut()) };
}

/// 共有の状態を使う。使っている間はポインタを抜いておき、入れ子で呼ばれたら（使っている最中にフックが呼ばれたら）`None`。
fn with_shared<R>(f: impl FnOnce(&mut Shared) -> R) -> Option<R> {
    struct Restore(*mut Shared);
    impl Drop for Restore {
        fn drop(&mut self) {
            SHARED.set(self.0);
        }
    }
    let p = SHARED.replace(std::ptr::null_mut());
    if p.is_null() {
        return None;
    }
    let _restore = Restore(p);
    // SAFETY: p は Registration が持つ有効な Box で、ポインタを抜いているので、ほかに参照はない。
    Some(f(unsafe { &mut *p }))
}

/// 共有の状態をスレッドローカルに置く。`Drop` で外して解放する。
struct Registration(*mut Shared);

impl Registration {
    fn new(shared: Shared) -> Self {
        let p = Box::into_raw(Box::new(shared));
        SHARED.set(p);
        Self(p)
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        SHARED.set(std::ptr::null_mut());
        // SAFETY: new で Box から作ったポインタで、ここで一度だけ戻す。フックは先に外している。
        drop(unsafe { Box::from_raw(self.0) });
    }
}

/// 付けたフック。`Drop` で外す。
struct Hook(HHOOK);

impl Hook {
    fn install() -> Result<Self, u32> {
        // SAFETY: 自分の実行ファイルのハンドルを得るだけ。
        let module = unsafe { GetModuleHandleW(std::ptr::null()) };
        // SAFETY: hook_proc は static な関数。スレッドを指定しない（低水準フックは全体にかかる）。
        let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), module, 0) };
        if hook.is_null() {
            // SAFETY: 直前の API の失敗の理由を読むだけ。
            return Err(unsafe { GetLastError() });
        }
        Ok(Self(hook))
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: install で付けたフックを、ここで一度だけ外す。
        unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// 低水準キーボードフック。注入されたキー入力と、走査コードで表せないキー入力は通す。
unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: HC_ACTION のとき、lparam は KBDLLHOOKSTRUCT を指す。
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if info.flags & LLKHF_INJECTED == 0
            && let Some((key, action)) = to_key(info.scanCode, info.flags)
            && with_shared(|s| s.on_key(key, action)) == Some(true)
        {
            return 1;
        }
    }
    // SAFETY: 受け取った引数をそのまま次に渡す。
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// キーボードフック版の入出力の方式。
#[derive(Debug, Default)]
pub struct HookBackend;

impl HookBackend {
    pub fn new() -> Self {
        Self
    }
}

impl InputBackend for HookBackend {
    fn name(&self) -> &'static str {
        "キーボードフック"
    }

    fn run(&mut self, session: &mut Session, context: RunContext<'_>) -> ExitReason {
        let _resolution = TimerResolution::begin();
        // 落とす順: フックを外してから、共有の状態を解放する
        let _registration = Registration::new(Shared {
            session: std::ptr::from_mut(session),
            start: Instant::now(),
            output: Vec::with_capacity(32),
            queue: Vec::with_capacity(32),
            inputs: Vec::with_capacity(32),
            exit: false,
        });
        let _hook = match Hook::install() {
            Ok(hook) => hook,
            Err(code) => {
                return ExitReason::Failed(format!(
                    "キーボードフックを付けられません（エラー {code}）"
                ));
            }
        };
        let mut wake = Wake::default();
        let mut msg = MSG::default();
        loop {
            // フックが呼ばれるのは、メッセージを取り出す間
            let mut quit = false;
            // SAFETY: このスレッドのメッセージを取り出して配る。
            while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
                if msg.message == WM_QUIT {
                    quit = true;
                }
                // SAFETY: PeekMessageW が埋めたメッセージ。
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            let step = with_shared(|s| {
                if s.exit {
                    s.flush();
                    tracing::info!("緊急脱出のキー操作を受けました。終了します");
                    return Err(ExitReason::EmergencyExit);
                }
                wake.report(s.session(), context.observer);
                if quit || context.stop.load(Ordering::SeqCst) {
                    // 送ったまま解放していないキーを解放してから終わる（FR-024 と同じ手順）
                    let mut queue = std::mem::take(&mut s.queue);
                    s.session().release_all(&mut queue);
                    s.queue = queue;
                    s.flush();
                    return Err(ExitReason::Stopped);
                }
                let mut queue = std::mem::take(&mut s.queue);
                wake.handle_requests(s.session(), &context, &mut queue);
                let time = s.now();
                let deadline = s.session().next_deadline();
                let due = deadline.is_some_and(|d| d <= time);
                if due {
                    guarded(s.session(), &mut queue, |session, raw| {
                        session.on_timer(time, raw);
                        Control::Continue
                    });
                }
                s.queue = queue;
                s.flush();
                if due {
                    let processing = s.now().saturating_sub(time);
                    s.session().trace(TraceEvent::Timing {
                        lateness: deadline.map(|d| time.saturating_sub(d)),
                        processing,
                    });
                }
                let deadline = s.session().next_deadline();
                Ok(timeout_ms(deadline, s.now()))
            });
            let timeout = match step {
                Some(Ok(timeout)) => timeout,
                Some(Err(reason)) => return reason,
                None => {
                    return ExitReason::Failed("キーボードフックの状態を使えません".into());
                }
            };
            // メッセージ（フックの呼び出しを含む）か、期限か、待ち時間の上限まで待つ
            // SAFETY: 待つハンドルはない。
            unsafe {
                MsgWaitForMultipleObjectsEx(
                    0,
                    std::ptr::null(),
                    timeout,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            };
        }
        // _hook の Drop でフックが外れ、キー入力は OS に通常どおり届く
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT_KEYBOARD, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{LLKHF_EXTENDED, LLKHF_UP};

    #[test]
    /// 走査コード・拡張キー・押下/解放を、物理キーと押下/解放にする。
    fn converts_hooked_keys() {
        assert_eq!(
            to_key(0x1E, 0),
            Some((PhysicalKey::new(0x1E), KeyAction::Press))
        );
        assert_eq!(
            to_key(0x1D, LLKHF_EXTENDED | LLKHF_UP),
            Some((PhysicalKey::extended(0x1D), KeyAction::Release))
        );
        // 無変換・変換（親指キーの既定）
        assert_eq!(
            to_key(0x7B, 0),
            Some((
                PhysicalKey::from_name("Muhenkan").unwrap(),
                KeyAction::Press
            ))
        );
        assert_eq!(
            to_key(0x79, LLKHF_UP),
            Some((
                PhysicalKey::from_name("Henkan").unwrap(),
                KeyAction::Release
            ))
        );
        // ほかの印（Alt を押している、など）は見ない
        assert_eq!(
            to_key(0x1E, 0x20 /* LLKHF_ALTDOWN */),
            Some((PhysicalKey::new(0x1E), KeyAction::Press))
        );
    }

    #[test]
    /// 走査コードで表せないキー入力は `None`（変換せずに通す）。
    fn rejects_keys_without_scan_code() {
        assert_eq!(to_key(0, 0), None);
        assert_eq!(to_key(0x100, 0), None);
        assert_eq!(to_key(0xE01D, 0), None);
    }

    #[test]
    /// 注入は走査コードで指定し、拡張キー・解放の印と、自分の印を付ける。仮想キーは指定しない（独自のレイアウトに任せる）。
    fn converts_strokes_to_scan_code_inputs() {
        let input = to_input(&RawStroke::press(PhysicalKey::new(0x74)));
        assert_eq!(input.r#type, INPUT_KEYBOARD);
        // SAFETY: キーボードの INPUT。
        let ki = unsafe { input.Anonymous.ki };
        assert_eq!(ki.wVk, 0);
        assert_eq!(ki.wScan, 0x74);
        assert_eq!(ki.dwFlags, KEYEVENTF_SCANCODE);
        assert_eq!(ki.time, 0);
        assert_eq!(ki.dwExtraInfo, MARKER);

        let input = to_input(&RawStroke::release(PhysicalKey::extended(0x1D)));
        // SAFETY: キーボードの INPUT。
        let ki = unsafe { input.Anonymous.ki };
        assert_eq!(ki.wScan, 0x1D);
        assert_eq!(
            ki.dwFlags,
            KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP
        );
    }

    #[test]
    /// 注入したものは、フックで受け取ったときと同じ物理キーと押下/解放に戻る。
    fn round_trips_strokes() {
        for key in [PhysicalKey::new(0x74), PhysicalKey::extended(0x1D)] {
            for action in [KeyAction::Press, KeyAction::Release] {
                // SAFETY: キーボードの INPUT。
                let ki = unsafe { to_input(&RawStroke { key, action }).Anonymous.ki };
                let mut flags = 0;
                if ki.dwFlags & KEYEVENTF_EXTENDEDKEY != 0 {
                    flags |= LLKHF_EXTENDED;
                }
                if ki.dwFlags & KEYEVENTF_KEYUP != 0 {
                    flags |= LLKHF_UP;
                }
                assert_eq!(to_key(u32::from(ki.wScan), flags), Some((key, action)));
            }
        }
    }

    #[test]
    /// 出力が同じキー入力 1 つで、注入を待つものがないときだけ、元のキー入力を通す（004 の FR-004）。
    fn passes_original_only_for_identical_single_output() {
        let a = PhysicalKey::new(0x1E);
        let b = PhysicalKey::new(0x30);
        let press = KeyAction::Press;
        let release = KeyAction::Release;
        assert!(passes_original(a, press, &[RawStroke::press(a)], false));
        assert!(passes_original(a, release, &[RawStroke::release(a)], false));
        // 注入を待つものがあれば、順序を保つため止める
        assert!(!passes_original(a, press, &[RawStroke::press(a)], true));
        // 判定待ち（何も出さない）
        assert!(!passes_original(a, press, &[], false));
        // 別のキー、押下/解放の違い、複数
        assert!(!passes_original(a, press, &[RawStroke::press(b)], false));
        assert!(!passes_original(a, press, &[RawStroke::release(a)], false));
        assert!(!passes_original(
            a,
            press,
            &[RawStroke::press(b), RawStroke::press(a)],
            false
        ));
    }
}
