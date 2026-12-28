//! 通知領域のアイコンで常駐する（specs/002-tray-resident/contracts/tray.md、research.md R-02、R-03、R-07、R-10、R-11、R-13）。
//!
//! 2 つのスレッドで動く。
//! - 画面のスレッド（呼び出したスレッド）: 隠したトップレベルのウィンドウとメッセージループ。アイコン、メニュー、通知、メッセージボックス。
//! - 変換のスレッド: `resident::convert`（CLI 版と同じループ）。
//!
//! 画面 → 変換は、要求のチャネル（`Command`）と停止の印（`STOP`）で伝える。変換 → 画面は、ウィンドウへのメッセージ（`PostMessageW`）だけで、
//! 変換のスレッドは画面を待たない（憲章 原則 V）。
//! ウィンドウのプロシージャの中では、メニューやメッセージボックスの間（中でメッセージが処理される）に画面の状態を借りたままにしない。

pub mod icon;

use std::cell::RefCell;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use morote_core::session::SessionState;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, GetSystemMetricsForDpi,
    SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_ERROR, NIIF_WARNING, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFY_ICON_INFOTIP_FLAGS, NOTIFYICON_VERSION_4,
    NOTIFYICONDATAW, Shell_NotifyIconW, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CW_USEDEFAULT, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, ENDSESSION_CLOSEAPP, GetMessageW, HICON,
    KillTimer, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND,
    MB_TOPMOST, MESSAGEBOX_STYLE, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, MessageBoxW,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SM_CXSMICON,
    SW_SHOWNORMAL, SetForegroundWindow, SetTimer, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx,
    TranslateMessage, WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_ENDSESSION, WM_NULL, WM_QUERYENDSESSION, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW,
    WS_OVERLAPPEDWINDOW,
};

use crate::backend::{Command, ExitReason, StateObserver};
use crate::logging;
use crate::resident::{self, Prepared, StartupError, StartupErrorKind, exit};

/// アイコンからの知らせ（`NOTIFYICONDATAW::uCallbackMessage`）。
const WM_TRAY: u32 = WM_APP + 1;
/// 変換のスレッドからの、状態の変化（`wParam` は `state_code`）。
const WM_STATE: u32 = WM_APP + 2;
/// 変換のスレッドが戻った。
const WM_CONVERTER_DONE: u32 = WM_APP + 3;
/// 設定ファイルに誤りがあった（説明は `CONFIG_ERROR` に入れてある）。
const WM_CONFIG_ERROR: u32 = WM_APP + 4;
/// インストーラの停止の要求（`Global\Morote.Stop`。specs/005-installer/research.md R-05）。
const WM_INSTALLER_STOP: u32 = WM_APP + 5;

/// 通知領域のアイコンの番号（このウィンドウの中で 1 つ）。
const ICON_ID: u32 = 1;
/// メニューの項目。
const ID_TOGGLE: usize = 1;
const ID_OPEN_CONFIG: usize = 2;
const ID_OPEN_LOGS: usize = 3;
const ID_EXIT: usize = 4;
const ID_ABOUT: usize = 5;
/// 「終了」の後、変換のスレッドが戻るのを待つ上限のタイマー。
const EXIT_TIMER: usize = 1;
const EXIT_TIMEOUT_MS: u32 = 3000;
/// アイコンを登録できなかったとき（ログオンの直後でエクスプローラーが応答しきれないときなど）に、登録し直すタイマー。
const ICON_RETRY_TIMER: usize = 2;
const ICON_RETRY_MS: u32 = 2000;
/// 登録し直す回数の上限（2 分）。その後は、エクスプローラーが起動し直したとき（`TaskbarCreated`）に登録する。
const ICON_RETRY_LIMIT: u32 = 60;
/// Windows の終了・サインアウトと、画面の異常のときに、変換のスレッドが戻るのを待つ上限（research.md R-11）。
const END_WAIT: Duration = Duration::from_secs(2);

/// 停止の印。変換のスレッドはこれを見て、送ったキーを解放してから戻る。
static STOP: AtomicBool = AtomicBool::new(false);
/// 監視のスレッドから画面のスレッドに渡す、設定ファイルの誤りの説明（最後のもの）。
static CONFIG_ERROR: Mutex<Option<String>> = Mutex::new(None);

thread_local! {
    /// 画面の状態。画面のスレッドだけが使う。
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

/// 画面の状態。
#[derive(Debug)]
struct Tray {
    hwnd: HWND,
    state: SessionState,
    icons: Icons,
    commands: Sender<Command>,
    converter: Option<JoinHandle<ExitReason>>,
    /// 変換のスレッドが戻った理由。まだ戻っていなければ `None`
    reason: Option<ExitReason>,
    /// エクスプローラーが起動し直したときに届くメッセージ（FR-008）
    taskbar_created: u32,
    icon_added: bool,
    /// アイコンを登録し直した回数（登録できたら 0 に戻す）。
    icon_retries: u32,
    /// 入力の方式の名前（「バージョン情報」に出す）。
    backend: &'static str,
}

/// 状態ごとのアイコン（画面の拡大率に合わせた大きさ）。
#[derive(Debug)]
struct Icons {
    size: u32,
    handles: [HICON; 3],
}

impl Icons {
    fn new(size: u32) -> Self {
        let handles = [
            SessionState::Active,
            SessionState::Bypassed,
            SessionState::Failsafe,
        ]
        .map(|state| icon::create_icon(state, size).unwrap_or(std::ptr::null_mut()));
        Self { size, handles }
    }

    fn get(&self, state: SessionState) -> HICON {
        self.handles[state_code(state)]
    }
}

impl Drop for Icons {
    fn drop(&mut self) {
        for handle in self.handles {
            if !handle.is_null() {
                // SAFETY: create_icon で作ったアイコンで、ここでだけ壊す。
                unsafe { DestroyIcon(handle) };
            }
        }
    }
}

/// 状態の番号（メッセージで渡す）。
fn state_code(state: SessionState) -> usize {
    match state {
        SessionState::Active => 0,
        SessionState::Bypassed => 1,
        SessionState::Failsafe => 2,
    }
}

fn state_of(code: usize) -> SessionState {
    match code {
        0 => SessionState::Active,
        1 => SessionState::Bypassed,
        _ => SessionState::Failsafe,
    }
}

/// マウスを重ねたときの文字（data-model.md §5）。
fn tooltip(state: SessionState) -> &'static str {
    match state {
        SessionState::Active => "Morote: 変換中",
        SessionState::Bypassed => "Morote: 停止中（素通し）",
        SessionState::Failsafe => "Morote: エラーのため停止中（素通し）",
    }
}

/// エラーのため素通しになったときの通知の文（data-model.md §6）。
const FAILSAFE_NOTICE: &str =
    "内部のエラーのため、変換を止めて素通しにしました。終了して起動し直してください";

/// 設定ファイルの誤りの通知の文（data-model.md §6）。打鍵の内容を含まない（FR-018）。
fn config_error_notice(detail: &str) -> String {
    format!("設定ファイルに誤りがあります。直前の設定のまま動きます: {detail}")
}

/// 状態の観察者（data-model.md §3）。ウィンドウにメッセージを置くだけで、待たない。
#[derive(Debug)]
struct WindowObserver {
    /// ウィンドウのハンドル（スレッドをまたいで渡すため、数として持つ）
    hwnd: isize,
}

impl StateObserver for WindowObserver {
    fn on_state(&self, state: SessionState) {
        // SAFETY: メッセージを置くだけ。ウィンドウがなくなっていれば失敗するだけ。
        unsafe { PostMessageW(self.hwnd as HWND, WM_STATE, state_code(state), 0) };
    }
}

/// 0 で終わる UTF-16。
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// 固定長の欄に、入るだけ写す（最後は 0）。
fn copy_into(dst: &mut [u16], s: &str) {
    let max = dst.len() - 1;
    let mut n = 0;
    for (d, c) in dst.iter_mut().zip(s.encode_utf16()).take(max) {
        *d = c;
        n += 1;
    }
    dst[n] = 0;
}

/// メッセージボックスを出し、閉じられるまで待つ。
fn message_box(text: &str, style: MESSAGEBOX_STYLE) {
    let text = wide(text);
    let caption = wide("Morote");
    // SAFETY: 文字列は 0 で終わり、呼び出しの間有効。
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK | style | MB_SETFOREGROUND | MB_TOPMOST,
        )
    };
}

/// 起動の失敗を知らせる（contracts/tray.md の「起動」、data-model.md §4）。
fn show_startup_error(e: &StartupError) {
    let style = match e.kind {
        StartupErrorKind::AlreadyRunning => MB_ICONWARNING,
        _ => MB_ICONERROR,
    };
    message_box(&e.message, style);
}

/// `morotew.exe` の本体。ログを始め、準備をし、アイコンを出して変換を動かす。終了コードを返す（CLI と同じ値）。
pub fn run() -> ExitCode {
    // 戻るときに落として、残りのログを書き出す
    let logging = logging::init_tray();
    // 画面の拡大率に合わせて描く（アイコンの大きさ、メッセージボックス）
    // SAFETY: 引数は定義済みの値。ウィンドウを作る前に呼ぶ。
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    // 案内を出している間は、キー入力を受け取らない（準備はキー入力の受け取りを始めない）
    let code = match resident::prepare(None, logging.dir.as_deref()) {
        Err(e) => {
            tracing::error!("{}", e.log);
            show_startup_error(&e);
            e.kind.exit_code()
        }
        Ok(prepared) => run_tray(prepared),
    };
    tracing::info!(code, "終了しました");
    ExitCode::from(code)
}

/// ウィンドウとアイコンを作り、変換のスレッドを動かして、メッセージループを回す。
fn run_tray(prepared: Prepared) -> u8 {
    let Some(hwnd) = create_window() else {
        tracing::error!("ウィンドウを作れません");
        message_box(
            "通知領域のアイコンを作れませんでした。morote.exe run を使ってください",
            MB_ICONERROR,
        );
        return exit::UNEXPECTED;
    };
    let notice = prepared.notice().map(str::to_owned);
    let backend = prepared.backend_name();
    let (commands, receiver) = channel::<Command>();
    let observer = WindowObserver {
        hwnd: hwnd as isize,
    };
    let converter = std::thread::Builder::new()
        .name("converter".into())
        .spawn(move || {
            let hwnd = observer.hwnd;
            let on_config_error = Box::new(move |detail: &str| {
                if let Ok(mut pending) = CONFIG_ERROR.lock() {
                    *pending = Some(detail.to_owned());
                }
                // SAFETY: メッセージを置くだけ。
                unsafe { PostMessageW(hwnd as HWND, WM_CONFIG_ERROR, 0, 0) };
            });
            let reason = resident::convert(prepared, &receiver, &observer, &STOP, on_config_error);
            // SAFETY: メッセージを置くだけ。
            unsafe { PostMessageW(observer.hwnd as HWND, WM_CONVERTER_DONE, 0, 0) };
            reason
        });
    let converter = match converter {
        Ok(handle) => handle,
        Err(e) => {
            tracing::error!("変換のスレッドを作れません: {e}");
            // SAFETY: 作ったウィンドウを壊す。
            unsafe { DestroyWindow(hwnd) };
            return exit::UNEXPECTED;
        }
    };
    let taskbar_created = {
        let name = wide("TaskbarCreated");
        // SAFETY: 名前は 0 で終わる。
        unsafe { RegisterWindowMessageW(name.as_ptr()) }
    };
    let mut tray = Tray {
        hwnd,
        state: SessionState::Active,
        icons: Icons::new(icon_size(hwnd)),
        commands,
        converter: Some(converter),
        reason: None,
        taskbar_created,
        icon_added: false,
        icon_retries: 0,
        backend,
    };
    let _installer_stop = {
        let hwnd = hwnd as isize;
        // SAFETY: メッセージを置くだけ（ウィンドウがなくなっていれば何もしない）。
        resident::listen_installer_stop(move || unsafe {
            PostMessageW(hwnd as HWND, WM_INSTALLER_STOP, 0, 0);
        })
    };
    tray.add_icon();
    if let Some(notice) = &notice {
        // ログには準備のときに書いている（specs/004-keyboard-hook の FR-007）
        tray.notify(notice, NIIF_WARNING);
    }
    TRAY.with_borrow_mut(|t| *t = Some(tray));

    let mut msg: MSG = MSG::default();
    // SAFETY: 画面のスレッドのメッセージを取り出して配る。
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        // SAFETY: GetMessageW が埋めたメッセージ。
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    let tray = TRAY.with_borrow_mut(Option::take);
    let Some(mut tray) = tray else {
        return exit::UNEXPECTED;
    };
    tray.remove_icon();
    if tray.reason.is_none() {
        // 変換のスレッドがまだ動いていれば（画面の異常など）、止めて少し待つ
        STOP.store(true, Ordering::SeqCst);
        tray.wait_converter(END_WAIT);
    }
    match &tray.reason {
        Some(reason) => resident::exit_code_of(reason),
        None => exit::UNEXPECTED,
    }
}

/// 隠したトップレベルのウィンドウを作る（`TaskbarCreated` はトップレベルのウィンドウにだけ届く。research.md R-02）。
fn create_window() -> Option<HWND> {
    let class = wide("Morote.Tray");
    let title = wide("Morote");
    // SAFETY: 自分の実行ファイルのモジュール。
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    // SAFETY: wc は有効で、クラス名は呼び出しの間有効。
    if unsafe { RegisterClassExW(&wc) } == 0 {
        return None;
    }
    // SAFETY: 登録したクラスで、表示しないウィンドウを作る。
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    (!hwnd.is_null()).then_some(hwnd)
}

/// 画面の拡大率に合わせた、通知領域のアイコンの大きさ（research.md R-06）。
fn icon_size(hwnd: HWND) -> u32 {
    // SAFETY: hwnd は有効なウィンドウ。
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let dpi = if dpi == 0 { 96 } else { dpi };
    // SAFETY: 定義済みの指標を問い合わせるだけ。
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) };
    u32::try_from(size).ok().filter(|&s| s > 0).unwrap_or(16)
}

impl Tray {
    /// アイコンの登録の情報。
    fn icon_data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: ICON_ID,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_SHOWTIP,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icons.get(self.state),
            ..Default::default()
        };
        copy_into(&mut data.szTip, tooltip(self.state));
        data
    }

    /// アイコンを登録する（起動時と、エクスプローラーが起動し直したとき）。
    fn add_icon(&mut self) {
        let mut data = self.icon_data();
        // SAFETY: data は有効。
        if unsafe { Shell_NotifyIconW(NIM_ADD, &data) } == 0 {
            self.icon_added = false;
            if self.icon_retries < ICON_RETRY_LIMIT {
                if self.icon_retries == 0 {
                    tracing::warn!("通知領域にアイコンを登録できません。しばらく登録し直します");
                }
                self.icon_retries += 1;
                // SAFETY: 自分のウィンドウのタイマー。同じ番号なら置き換わる。
                unsafe { SetTimer(self.hwnd, ICON_RETRY_TIMER, ICON_RETRY_MS, None) };
            } else {
                tracing::warn!(
                    "通知領域にアイコンを登録できません（エクスプローラーが起動し直したときに登録します）"
                );
                // SAFETY: 自分のウィンドウのタイマー。
                unsafe { KillTimer(self.hwnd, ICON_RETRY_TIMER) };
            }
            return;
        }
        if self.icon_retries > 0 {
            tracing::info!(
                "通知領域にアイコンを登録しました（{} 回目）",
                self.icon_retries + 1
            );
            // SAFETY: 自分のウィンドウのタイマー。
            unsafe { KillTimer(self.hwnd, ICON_RETRY_TIMER) };
            self.icon_retries = 0;
        }
        // 右クリックとキーボードの操作で WM_CONTEXTMENU を受ける（FR-010）
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // SAFETY: data は有効。
        unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) };
        self.icon_added = true;
    }

    /// アイコンの絵と文字を今の状態にする。
    fn update_icon(&mut self) {
        if !self.icon_added {
            self.add_icon();
            return;
        }
        let data = self.icon_data();
        // SAFETY: data は有効。
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    fn remove_icon(&mut self) {
        if !self.icon_added {
            return;
        }
        let data = self.icon_data();
        // SAFETY: data は有効。
        unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
        self.icon_added = false;
    }

    /// 通知を出す（FR-016）。通知を表示しない設定でも、動作は変わらない（FR-017）。打鍵の内容を含めない（FR-018）。
    fn notify(&self, text: &str, flags: NOTIFY_ICON_INFOTIP_FLAGS) {
        let mut data = self.icon_data();
        data.uFlags = NIF_INFO;
        copy_into(&mut data.szInfoTitle, "Morote");
        copy_into(&mut data.szInfo, text);
        data.dwInfoFlags = flags;
        // SAFETY: data は有効。
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    /// 状態が変わった（変換のスレッドからの知らせ）。
    fn on_state(&mut self, state: SessionState) {
        let before = self.state;
        self.state = state;
        self.update_icon();
        if state == SessionState::Failsafe && before != SessionState::Failsafe {
            tracing::warn!("{FAILSAFE_NOTICE}");
            self.notify(FAILSAFE_NOTICE, NIIF_ERROR);
        }
    }

    /// 画面の拡大率が変わったかもしれない。大きさが変わっていれば、アイコンを作り直す。
    fn refresh_icons(&mut self) {
        let size = icon_size(self.hwnd);
        if size != self.icons.size {
            self.icons = Icons::new(size);
            self.update_icon();
        }
    }

    /// 変換のスレッドが戻るのを、最大 `limit` 待つ。戻っていれば理由を `reason` に入れる。
    fn wait_converter(&mut self, limit: Duration) {
        let Some(handle) = self.converter.take() else {
            return;
        };
        let start = Instant::now();
        while !handle.is_finished() && start.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(20));
        }
        if handle.is_finished() {
            self.reason =
                Some(handle.join().unwrap_or_else(|_| {
                    ExitReason::Failed("変換のスレッドが異常終了しました".into())
                }));
        } else {
            tracing::warn!("変換のスレッドが時間内に戻りませんでした");
            self.converter = Some(handle);
        }
    }
}

/// ウィンドウのプロシージャ。画面の処理のパニックは、ここで捕まえる（research.md R-13）。
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let handled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        handle_message(hwnd, msg, wparam, lparam)
    }));
    match handled {
        Ok(result) => result,
        Err(_) => {
            on_panic();
            0
        }
    }
}

/// 画面の処理でパニックが起きた: 変換を止め（送ったキーを解放させ）、アイコンを消して終わる。
fn on_panic() {
    tracing::error!("画面の処理で回復できないエラーが起きました。変換を止めて終わります");
    STOP.store(true, Ordering::SeqCst);
    let tray = TRAY.with(|t| t.try_borrow_mut().ok().and_then(|mut t| t.take()));
    if let Some(mut tray) = tray {
        tray.wait_converter(END_WAIT);
        tray.remove_icon();
        TRAY.with_borrow_mut(|t| *t = Some(tray));
    }
    // SAFETY: 画面のスレッドのメッセージループを終わらせる。
    unsafe { PostQuitMessage(0) };
}

/// 画面の状態を借りて `f` を呼ぶ。状態がない、または借りられない（入れ子の呼び出し）ときは `None`。
fn with_tray<R>(f: impl FnOnce(&mut Tray) -> R) -> Option<R> {
    TRAY.with(|t| {
        let mut t = t.try_borrow_mut().ok()?;
        t.as_mut().map(f)
    })
}

fn handle_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            // NOTIFYICON_VERSION_4: lParam の下位がイベント、wParam がメニューを出す位置
            if (lparam as u32 & 0xFFFF) == WM_CONTEXTMENU {
                let x = i32::from((wparam & 0xFFFF) as u16 as i16);
                let y = i32::from(((wparam >> 16) & 0xFFFF) as u16 as i16);
                show_menu(hwnd, x, y);
            }
            0
        }
        WM_STATE => {
            with_tray(|t| t.on_state(state_of(wparam)));
            0
        }
        WM_CONVERTER_DONE => {
            on_converter_done(hwnd);
            0
        }
        WM_INSTALLER_STOP => {
            begin_exit(hwnd);
            0
        }
        WM_CONFIG_ERROR => {
            let detail = CONFIG_ERROR.lock().ok().and_then(|mut p| p.take());
            if let Some(detail) = detail {
                // ログには監視のスレッドが書いている（FR-017）
                with_tray(|t| t.notify(&config_error_notice(&detail), NIIF_WARNING));
            }
            0
        }
        WM_TIMER if wparam == EXIT_TIMER => {
            tracing::warn!("変換のスレッドが戻らないまま終わります");
            finish(hwnd);
            0
        }
        // Windows の終了・サインアウト（research.md R-11）
        WM_TIMER if wparam == ICON_RETRY_TIMER => {
            with_tray(|t| {
                if !t.icon_added {
                    t.add_icon();
                }
            });
            0
        }
        // Windows の終了・サインアウト（research.md R-11）と、Restart Manager の「閉じて」（lParam に ENDSESSION_CLOSEAPP。
        // インストーラが使用中のファイルを調べたとき）。どちらでも、送ったキーを解放してから終わる。
        // 終わらないと、Restart Manager は閉じられなかったとみなし、インストーラが再起動を求める（specs/005-installer）
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION => {
            if wparam != 0 {
                if (lparam as u32) & ENDSESSION_CLOSEAPP != 0 {
                    tracing::info!(
                        "ほかのプログラム（インストーラなど）から閉じるよう求められたので終わります"
                    );
                } else {
                    tracing::info!("Windows の終了・サインアウトのため終わります");
                }
                STOP.store(true, Ordering::SeqCst);
                with_tray(|t| t.wait_converter(END_WAIT));
                finish(hwnd);
            }
            0
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            with_tray(Tray::refresh_icons);
            // SAFETY: 既定の処理に渡す。
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_DESTROY => {
            // SAFETY: メッセージループを終わらせる。
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => {
            let taskbar_created = with_tray(|t| t.taskbar_created).unwrap_or(0);
            if taskbar_created != 0 && msg == taskbar_created {
                // エクスプローラーが起動し直した: アイコンを登録し直す（FR-008）
                with_tray(|t| {
                    t.icon_added = false;
                    t.add_icon();
                });
                return 0;
            }
            // SAFETY: 既定の処理に渡す。
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

/// 右クリックのメニューを出し、選ばれた項目を実行する（contracts/tray.md の「メニュー」）。
fn show_menu(hwnd: HWND, x: i32, y: i32) {
    let Some(state) = with_tray(|t| t.state) else {
        return;
    };
    // SAFETY: 空のメニューを作る。DestroyMenu で壊す。
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        return;
    }
    let (toggle_text, toggle_flags) = match state {
        SessionState::Active => ("変換を止める", MF_STRING),
        SessionState::Bypassed => ("変換を再開する", MF_STRING),
        SessionState::Failsafe => ("変換を再開する", MF_STRING | MF_GRAYED),
    };
    let items = [
        (toggle_flags, ID_TOGGLE, toggle_text),
        (MF_SEPARATOR, 0, ""),
        (MF_STRING, ID_OPEN_CONFIG, "設定ファイルを開く"),
        (MF_STRING, ID_OPEN_LOGS, "ログのフォルダを開く"),
        (MF_STRING, ID_ABOUT, "バージョン情報"),
        (MF_SEPARATOR, 0, ""),
        (MF_STRING, ID_EXIT, "終了"),
    ];
    let texts: Vec<Vec<u16>> = items.iter().map(|(_, _, s)| wide(s)).collect();
    for ((flags, id, _), text) in items.iter().zip(&texts) {
        let text = if *flags == MF_SEPARATOR {
            std::ptr::null()
        } else {
            text.as_ptr()
        };
        // SAFETY: menu は有効で、文字列は呼び出しの間有効。
        unsafe { AppendMenuW(menu, *flags, *id, text) };
    }
    // SAFETY: メニューの外をクリックしたら閉じるように、表示の前に前面にする（research.md R-02）。
    // TPM_RETURNCMD により、選ばれた項目の番号が戻る（選ばれなければ 0）。
    let chosen = unsafe {
        SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenuEx(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            x,
            y,
            hwnd,
            std::ptr::null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen
    };
    match usize::try_from(chosen).unwrap_or(0) {
        ID_TOGGLE => {
            // 変換のスレッドが、次に起きたとき（200 ms 以内）に切り替え、状態の変化を知らせてくる
            with_tray(|t| {
                if t.commands.send(Command::Toggle).is_err() {
                    tracing::warn!("変換のスレッドが動いていません");
                }
            });
        }
        ID_OPEN_CONFIG => open_config(hwnd),
        ID_OPEN_LOGS => open_logs(hwnd),
        ID_ABOUT => show_about(),
        ID_EXIT => request_exit(hwnd),
        _ => {}
    }
}

/// 「バージョン情報」: 版などをメッセージボックスで見せる（画面の状態は借りたままにしない）。
fn show_about() {
    let Some(backend) = with_tray(|t| t.backend) else {
        return;
    };
    let text = resident::about_text(
        env!("CARGO_PKG_VERSION"),
        backend,
        crate::layout_install::is_admin(),
    );
    message_box(&text, MB_ICONINFORMATION);
}

/// 「終了」: 停止の印を立てる。変換のスレッドが送ったキーを解放して戻ったら、`WM_CONVERTER_DONE` で終わる。
fn request_exit(hwnd: HWND) {
    tracing::info!("メニューの「終了」で終わります");
    begin_exit(hwnd);
}

/// 停止の印を立て、戻らないときのためのタイマーを置く（「終了」とインストーラの停止の要求で共通）。
fn begin_exit(hwnd: HWND) {
    STOP.store(true, Ordering::SeqCst);
    // SAFETY: 戻らないときのためのタイマー。
    unsafe { SetTimer(hwnd, EXIT_TIMER, EXIT_TIMEOUT_MS, None) };
}

/// 変換のスレッドが戻った: 理由を受け取り、エラーなら知らせてから、アイコンを消して終わる（FR-016a、FR-019）。
fn on_converter_done(hwnd: HWND) {
    let reason = with_tray(|t| {
        t.wait_converter(END_WAIT);
        t.reason.clone()
    })
    .flatten();
    if let Some(ExitReason::Failed(message)) = reason {
        // メッセージボックスの間も、画面の状態は借りない
        message_box(
            &format!("変換を続けられなくなったため、終了しました。\n{message}"),
            MB_ICONERROR,
        );
    }
    finish(hwnd);
}

/// アイコンを消し、ウィンドウを壊す（メッセージループが終わる）。
fn finish(hwnd: HWND) {
    with_tray(Tray::remove_icon);
    // SAFETY: 自分のウィンドウ。WM_DESTROY で PostQuitMessage する。
    unsafe {
        KillTimer(hwnd, EXIT_TIMER);
        DestroyWindow(hwnd);
    }
}

/// 既定のアプリで開く。開けなければ `false`。
fn shell_open(hwnd: HWND, file: &[u16]) -> bool {
    let verb = wide("open");
    // SAFETY: 文字列は 0 で終わり、呼び出しの間有効。
    let result = unsafe {
        ShellExecuteW(
            hwnd,
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // 32 より大きければ成功
    result as usize > 32
}

/// 「設定ファイルを開く」（research.md R-10）。なければ既定の内容で作る。関連づけがなければメモ帳で開く。
fn open_config(hwnd: HWND) {
    let Some(path) = resident::default_config_path() else {
        tracing::warn!("設定ファイルの場所（%APPDATA%）が分かりません");
        return;
    };
    if !path.exists() && !resident::create_default_config(&path) {
        return;
    }
    if shell_open(hwnd, &wide_path(&path)) {
        return;
    }
    let verb = wide("open");
    let notepad = wide("notepad.exe");
    let args = wide(&format!("\"{}\"", path.display()));
    // SAFETY: 文字列は 0 で終わり、呼び出しの間有効。
    let result = unsafe {
        ShellExecuteW(
            hwnd,
            verb.as_ptr(),
            notepad.as_ptr(),
            args.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as usize <= 32 {
        tracing::warn!("設定ファイルを開けません");
    }
}

/// 「ログのフォルダを開く」（research.md R-10）。なければ作る。
fn open_logs(hwnd: HWND) {
    let Some(dir) = logging::log_dir() else {
        tracing::warn!("ログのフォルダの場所（%LOCALAPPDATA%）が分かりません");
        return;
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        tracing::warn!("ログのフォルダを作れません: {e}");
        return;
    }
    if !shell_open(hwnd, &wide_path(&dir)) {
        tracing::warn!("ログのフォルダを開けません");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    /// 状態の番号は、行き来しても変わらない。
    fn state_codes_round_trip() {
        for state in [
            SessionState::Active,
            SessionState::Bypassed,
            SessionState::Failsafe,
        ] {
            assert_eq!(state_of(state_code(state)), state);
        }
    }

    #[test]
    /// 固定長の欄には、入るだけ写して 0 で終える。
    fn copy_into_truncates_and_terminates() {
        let mut buf = [1u16; 4];
        copy_into(&mut buf, "abcdef");
        assert_eq!(buf, [b'a' as u16, b'b' as u16, b'c' as u16, 0]);
        let mut buf = [1u16; 4];
        copy_into(&mut buf, "a");
        assert_eq!(buf[..2], [b'a' as u16, 0]);
    }

    #[test]
    /// マウスを重ねたときの文字は、欄（128 文字）に収まる。
    fn tooltips_fit() {
        for state in [
            SessionState::Active,
            SessionState::Bypassed,
            SessionState::Failsafe,
        ] {
            assert!(tooltip(state).encode_utf16().count() < 128);
        }
        assert!(FAILSAFE_NOTICE.encode_utf16().count() < 256);
        assert!(config_error_notice("3 行 13 列: x").starts_with("設定ファイルに誤りがあります"));
    }
}
