//! Interception との連携（tasks.md T036、research.md R-06）。
//!
//! `interception.dll` は、実行ファイルと同じフォルダから実行時に読み込む（通常のインポートで DLL がないと、
//! プロセスが起動前に止まって案内を出せないため。FR-027）。必要な 7 関数だけを `interception.h` に合わせて宣言する。
//! コンテキストは `Drop` で必ず破棄する。破棄するとフィルタが外れ、キー入力は OS に通常どおり届く。
//!
//! Interception 版の `InputBackend`（イベントループ）は `InterceptionBackend`（tasks.md T038）。

use std::ffi::{CStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Instant;

use morote_core::encoding::RawStroke;
use morote_core::key::{KeyAction, KeyEvent, PhysicalKey, Timestamp};
use morote_core::session::{Control, Session, SessionState};
use morote_core::trace::TraceEvent;
use windows_sys::Win32::Foundation::{GetLastError, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};

use crate::backend::{Command, ExitReason, InputBackend, OpenError, RunContext, StateObserver};

/// `interception.h` の `InterceptionKeyState`。
pub const KEY_UP: u16 = 0x01;
pub const KEY_E0: u16 = 0x02;
/// 押下・解放・E0 以外のビット（E1、ターミナルサービスの印など）
const KEY_OTHER_FLAGS: u16 = !(KEY_UP | KEY_E0);

/// `INTERCEPTION_FILTER_KEY_ALL`
pub const FILTER_KEY_ALL: u16 = 0xFFFF;
/// `INTERCEPTION_INFINITE`
pub const INFINITE: u32 = 0xFFFF_FFFF;

/// デバイス番号（Interception では 1 以上。キーボードは 1〜10）。
pub type Device = i32;

/// `InterceptionKeyStroke`。
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct KeyStroke {
    pub code: u16,
    pub state: u16,
    pub information: u32,
}

/// `InterceptionStroke`（`InterceptionMouseStroke` と同じ大きさの領域）。キーボードでは先頭の `KeyStroke` だけを使う。
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Stroke {
    key: KeyStroke,
    _rest: [u32; 3],
}

const _: () = assert!(std::mem::size_of::<KeyStroke>() == 8);
const _: () = assert!(std::mem::size_of::<Stroke>() == 20);

type RawContext = *mut c_void;
type Predicate = unsafe extern "C" fn(Device) -> i32;

/// 受け取ったストロークを、エンジンが扱える (物理キー, 押下/解放) にする。
/// E1 付き（Pause）や、ターミナルサービスの印などの付いたストロークは `None`（変換せずにそのまま送る）。
pub fn to_key(stroke: &KeyStroke) -> Option<(PhysicalKey, KeyAction)> {
    if stroke.state & KEY_OTHER_FLAGS != 0 {
        return None;
    }
    let key = PhysicalKey {
        code: stroke.code,
        extended: stroke.state & KEY_E0 != 0,
    };
    let action = if stroke.state & KEY_UP != 0 {
        KeyAction::Release
    } else {
        KeyAction::Press
    };
    Some((key, action))
}

/// 送るストロークを Interception のストロークにする。
pub fn from_raw(stroke: &RawStroke) -> KeyStroke {
    let mut state = 0;
    if stroke.action == KeyAction::Release {
        state |= KEY_UP;
    }
    if stroke.key.extended {
        state |= KEY_E0;
    }
    KeyStroke {
        code: stroke.key.code,
        state,
        information: 0,
    }
}

/// `interception.dll` の関数。
struct Api {
    create_context: unsafe extern "C" fn() -> RawContext,
    destroy_context: unsafe extern "C" fn(RawContext),
    set_filter: unsafe extern "C" fn(RawContext, Predicate, u16),
    wait_with_timeout: unsafe extern "C" fn(RawContext, u32) -> Device,
    send: unsafe extern "C" fn(RawContext, Device, *const Stroke, u32) -> i32,
    receive: unsafe extern "C" fn(RawContext, Device, *mut Stroke, u32) -> i32,
    is_keyboard: Predicate,
}

/// 読み込んだ `interception.dll`。DLL は解放しない（プロセスの終わりまで使う）。
pub struct Library {
    api: Api,
    path: PathBuf,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// 既定の場所: 実行ファイルと同じフォルダの interception.dll。
pub fn default_library_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("interception.dll"))
}

impl Library {
    /// `path` の DLL を読み込み、必要な関数を引く。
    pub fn load(path: &Path) -> Result<Self, OpenError> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: wide は NUL で終わる UTF-16 の絶対パス。DLL の依存先は、その DLL のフォルダと System32 だけから探す
        // （検索の経路に置かれた別の DLL を読み込まないため）。
        let module = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if module.is_null() {
            // SAFETY: 直前の API の失敗の理由を読むだけ。
            let code = unsafe { GetLastError() };
            return Err(OpenError::LibraryNotFound {
                path: path.to_path_buf(),
                code,
            });
        }
        let get = |name: &'static CStr| proc(module, name, path);
        // SAFETY: 各関数の型は interception.h の宣言（呼び出し規約は既定の cdecl）に合わせている。
        let api = unsafe {
            Api {
                create_context: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "C" fn() -> RawContext,
                >(get(c"interception_create_context")?),
                destroy_context: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "C" fn(RawContext),
                >(get(c"interception_destroy_context")?),
                set_filter: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "C" fn(RawContext, Predicate, u16),
                >(get(c"interception_set_filter")?),
                wait_with_timeout: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "C" fn(RawContext, u32) -> Device,
                >(get(c"interception_wait_with_timeout")?),
                send: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "C" fn(RawContext, Device, *const Stroke, u32) -> i32,
                >(get(c"interception_send")?),
                receive: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "C" fn(RawContext, Device, *mut Stroke, u32) -> i32,
                >(get(c"interception_receive")?),
                is_keyboard: std::mem::transmute::<unsafe extern "system" fn() -> isize, Predicate>(
                    get(c"interception_is_keyboard")?,
                ),
            }
        };
        Ok(Self {
            api,
            path: path.to_path_buf(),
        })
    }

    /// コンテキストを作る。作れなければ、ドライバが読み込まれていない。
    pub fn create_context(&self) -> Result<Context<'_>, OpenError> {
        // SAFETY: 引数のない関数。
        let raw = unsafe { (self.api.create_context)() };
        if raw.is_null() {
            return Err(OpenError::DriverNotLoaded);
        }
        Ok(Context { library: self, raw })
    }
}

fn proc(
    module: HMODULE,
    name: &'static CStr,
    path: &Path,
) -> Result<unsafe extern "system" fn() -> isize, OpenError> {
    // SAFETY: module は LoadLibraryExW が返した有効なハンドル、name は NUL で終わる。
    unsafe { GetProcAddress(module, name.as_ptr().cast()) }.ok_or_else(|| {
        OpenError::MissingFunction {
            path: path.to_path_buf(),
            name: name.to_str().unwrap_or("?"),
        }
    })
}

/// Interception のコンテキスト。`Drop` で破棄し、フィルタを外す。
pub struct Context<'a> {
    library: &'a Library,
    raw: RawContext,
}

impl std::fmt::Debug for Context<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context").finish_non_exhaustive()
    }
}

impl Context<'_> {
    fn api(&self) -> &Api {
        &self.library.api
    }

    /// 全キーボードの全キーイベントを受け取るようにする。
    pub fn filter_all_keyboards(&self) {
        // SAFETY: raw は有効なコンテキスト。is_keyboard は DLL の関数で、デバイス番号を受け取るだけ。
        unsafe { (self.api().set_filter)(self.raw, self.api().is_keyboard, FILTER_KEY_ALL) };
    }

    /// ストロークが届くまで最大 `timeout_ms` ミリ秒（`INFINITE` なら無期限）待つ。届いたデバイス番号、期限なら `None`。
    pub fn wait(&self, timeout_ms: u32) -> Option<Device> {
        // SAFETY: raw は有効なコンテキスト。
        let device = unsafe { (self.api().wait_with_timeout)(self.raw, timeout_ms) };
        (device > 0).then_some(device)
    }

    /// `device` からキーボードのストロークを 1 つ受け取る。キーボードでないか、受け取れなければ `None`。
    pub fn receive(&self, device: Device) -> Option<KeyStroke> {
        // SAFETY: is_keyboard はデバイス番号を調べるだけ。
        if unsafe { (self.api().is_keyboard)(device) } == 0 {
            return None;
        }
        let mut stroke = Stroke::default();
        // SAFETY: stroke は 1 個分の書き込み可能な領域。
        let n = unsafe { (self.api().receive)(self.raw, device, &mut stroke, 1) };
        (n > 0).then_some(stroke.key)
    }

    /// `device` から、ストロークを 1 つずつ順に送る。送れた数を返す。
    ///
    /// 複数のストロークを 1 回の `interception_send` で送ると、Windows に届くのは最初の 1 つだけだった
    /// （research.md R-06）ので、必ず 1 回に 1 つずつ送る。
    pub fn send(&self, device: Device, strokes: &[KeyStroke]) -> usize {
        let mut sent = 0;
        for key in strokes {
            let stroke = Stroke {
                key: *key,
                ..Stroke::default()
            };
            // SAFETY: stroke は 1 個分の読み取り可能な領域。
            if unsafe { (self.api().send)(self.raw, device, &stroke, 1) } == 1 {
                sent += 1;
            }
        }
        sent
    }
}

impl Drop for Context<'_> {
    fn drop(&mut self) {
        // SAFETY: raw は create_context が返したもので、ここで一度だけ破棄する。
        unsafe { (self.api().destroy_context)(self.raw) };
    }
}

/// Interception 版の入出力の方式（tasks.md T038、research.md R-06・R-07）。
#[derive(Debug)]
pub struct InterceptionBackend {
    library: Library,
}

impl InterceptionBackend {
    /// DLL を読み込み、ドライバが読み込まれていること（コンテキストを作れること）を確かめる（FR-027）。
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let library = Library::load(path)?;
        drop(library.create_context()?);
        Ok(Self { library })
    }
}

/// 待ちの精度を約 1 ms にする（`timeBeginPeriod(1)`。R-07）。戻すのは `Drop`。
struct TimerResolution;

impl TimerResolution {
    fn begin() -> Self {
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
fn guarded(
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
/// Interception の待ちは、キーの受信か時間切れでしか起きない。停止の印や画面からの要求を、キーを押さなくても
/// この時間のうちに反映するため、期限がなくても上限で起きる。起きて要求を確かめるだけなので、負荷はほぼない。
const MAX_WAIT_MS: u32 = 200;

/// 期限までの待ち時間（ミリ秒、切り上げ）。期限がないか遠ければ、上限（`MAX_WAIT_MS`）。
fn timeout_ms(deadline: Option<Timestamp>, now: Timestamp) -> u32 {
    match deadline {
        None => MAX_WAIT_MS,
        Some(d) if d <= now => 0,
        Some(d) => {
            u32::try_from((d - now).div_ceil(1000)).map_or(MAX_WAIT_MS, |ms| ms.min(MAX_WAIT_MS))
        }
    }
}

/// 起きたときの処理のうち、Interception に依存しない部分（設定の反映、画面からの要求、状態の知らせ）。
#[derive(Debug, Default)]
struct Wake {
    /// 最後に観察者に知らせた状態。まだ知らせていなければ `None`
    reported: Option<SessionState>,
}

impl Wake {
    /// 届いた新しい設定と要求を、届いた順にすべて処理し、送るストロークを `raw` に追加する。
    /// 新しい設定は、判定待ちのキーを確定してから反映する（FR-022、001 の research.md R-09）。
    fn handle_requests(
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
    fn report(&mut self, session: &Session, observer: &dyn StateObserver) {
        let state = session.state();
        if self.reported != Some(state) {
            self.reported = Some(state);
            observer.on_state(state);
        }
    }
}

impl InputBackend for InterceptionBackend {
    fn name(&self) -> &'static str {
        "Interception"
    }

    fn run(&mut self, session: &mut Session, context: RunContext<'_>) -> ExitReason {
        let _resolution = TimerResolution::begin();
        let ctx = match self.library.create_context() {
            Ok(ctx) => ctx,
            Err(e) => return ExitReason::Failed(e.to_string()),
        };
        ctx.filter_all_keyboards();
        let start = Instant::now();
        let now = || start.elapsed().as_micros() as Timestamp;
        // 送り先: 直近にストロークを受け取ったキーボード（R-06）
        let mut last_device: Option<Device> = None;
        // キー処理の経路でメモリ確保を繰り返さないよう、バッファは使い回す（憲章 原則 V）
        let mut raw: Vec<RawStroke> = Vec::with_capacity(32);
        let mut strokes: Vec<KeyStroke> = Vec::with_capacity(32);
        let send =
            |device: Option<Device>, raw: &mut Vec<RawStroke>, strokes: &mut Vec<KeyStroke>| {
                strokes.clear();
                strokes.extend(raw.iter().map(from_raw));
                raw.clear();
                if strokes.is_empty() {
                    return;
                }
                let Some(device) = device else {
                    tracing::warn!(
                        count = strokes.len(),
                        "送り先のキーボードがないため、ストロークを送れませんでした"
                    );
                    return;
                };
                let sent = ctx.send(device, strokes);
                if sent != strokes.len() {
                    tracing::warn!(
                        sent,
                        total = strokes.len(),
                        "ストロークの一部を送れませんでした"
                    );
                }
            };
        let mut wake = Wake::default();
        loop {
            // 状態が変わっていれば、待つ前に知らせる（初回は今の状態）
            wake.report(session, context.observer);
            // 停止の要求は、ストロークを受け取るか、期限か待ち時間の上限で目を覚ましたときに見る
            if context.stop.load(Ordering::SeqCst) {
                // 送ったまま解放していないキーを解放してから終わる（FR-024 と同じ手順）
                raw.clear();
                session.release_all(&mut raw);
                send(last_device, &mut raw, &mut strokes);
                return ExitReason::Stopped;
            }
            let deadline = session.next_deadline();
            let woke = ctx.wait(timeout_ms(deadline, now()));
            wake.handle_requests(session, &context, &mut raw);
            send(last_device, &mut raw, &mut strokes);
            match woke {
                None => {
                    let time = now();
                    // 待ち時間の上限で起きただけなら、期限の処理はしない（記録も作らない）
                    if !deadline.is_some_and(|d| d <= time) {
                        continue;
                    }
                    guarded(session, &mut raw, |s, raw| {
                        s.on_timer(time, raw);
                        Control::Continue
                    });
                    send(last_device, &mut raw, &mut strokes);
                    session.trace(TraceEvent::Timing {
                        lateness: deadline.map(|d| time.saturating_sub(d)),
                        processing: now().saturating_sub(time),
                    });
                }
                Some(device) => {
                    let Some(stroke) = ctx.receive(device) else {
                        continue;
                    };
                    let time = now();
                    last_device = Some(device);
                    match to_key(&stroke) {
                        Some((key, action)) => {
                            let event = KeyEvent { key, action, time };
                            let control =
                                guarded(session, &mut raw, |s, raw| s.on_input(event, raw));
                            send(last_device, &mut raw, &mut strokes);
                            session.trace(TraceEvent::Timing {
                                lateness: None,
                                processing: now().saturating_sub(time),
                            });
                            if control == Control::Exit {
                                tracing::info!("緊急脱出のキー操作を受けました。終了します");
                                return ExitReason::EmergencyExit;
                            }
                        }
                        None => {
                            // E1 付き（Pause）など、エンジンが扱えないストロークはそのまま送る
                            ctx.send(device, std::slice::from_ref(&stroke));
                        }
                    }
                }
            }
        }
        // ctx の Drop でフィルタが外れ、キー入力は OS に通常どおり届く
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use morote_core::config::Config;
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

    fn stroke(code: u16, state: u16) -> KeyStroke {
        KeyStroke {
            code,
            state,
            information: 0,
        }
    }

    #[test]
    /// 押下・解放と E0 の有無を、物理キーと押下/解放にする。
    fn converts_received_strokes() {
        assert_eq!(
            to_key(&stroke(0x1E, 0)),
            Some((PhysicalKey::new(0x1E), KeyAction::Press))
        );
        assert_eq!(
            to_key(&stroke(0x1D, KEY_UP | KEY_E0)),
            Some((PhysicalKey::extended(0x1D), KeyAction::Release))
        );
    }

    #[test]
    /// E1 付きなど、エンジンが扱えないストロークは `None`。
    fn rejects_unsupported_flags() {
        assert_eq!(to_key(&stroke(0x1D, 0x04)) /* E1 */, None);
        assert_eq!(to_key(&stroke(0x1E, 0x08)), None);
    }

    #[test]
    /// 送るストロークは、受け取ったときと同じ形に戻る。
    fn round_trips_raw_strokes() {
        for key in [PhysicalKey::new(0x74), PhysicalKey::extended(0x1D)] {
            for action in [KeyAction::Press, KeyAction::Release] {
                let raw = RawStroke { key, action };
                assert_eq!(to_key(&from_raw(&raw)), Some((key, action)));
            }
        }
    }

    #[test]
    #[ignore = "Interception のドライバと DLL が要る。MOROTE_INTERCEPTION_DLL に DLL のパスを入れて --ignored で動かす"]
    /// 本物の interception.dll を読み込み、コンテキストを作って破棄できる。フィルタは設定しないので、キー入力には影響しない。
    fn loads_real_library() {
        let path = PathBuf::from(
            std::env::var("MOROTE_INTERCEPTION_DLL").expect("MOROTE_INTERCEPTION_DLL がない"),
        );
        let library = Library::load(&path).unwrap();
        let context = library.create_context().unwrap();
        // 何も受け取らない設定のまま、期限 0 で待つと、すぐに戻る
        assert_eq!(context.wait(0), None);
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

    #[test]
    /// DLL がないときは、その旨のエラーになる。
    fn missing_library_is_reported() {
        let path = std::env::temp_dir()
            .join("morote-no-such-dir")
            .join("interception.dll");
        match Library::load(&path) {
            Err(OpenError::LibraryNotFound { path: p, .. }) => assert_eq!(p, path),
            other => panic!("{other:?}"),
        }
    }
}
