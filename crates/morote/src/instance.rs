//! 二重起動の防止（specs/002-tray-resident/research.md R-05、FR-020〜FR-022）。
//!
//! 変換を始める前に、名前付きのミューテックス `Global\Morote.Converter` を作る。`Global\` の名前はサインインのセッションによらず共通なので、
//! 別の利用者の Morote ともぶつかる（Interception はシステム全体のキー入力を受け取るため）。
//! ミューテックスは、持っていたプロセスが異常終了しても OS が手放すので、次の起動を妨げない。
//!
//! インストーラが動いている Morote を止められるよう、名前付きのイベント `Global\Morote.Stop` も作って待つ
//! （specs/005-installer/research.md R-05）。立てられるのは管理者とシステムだけ。

use std::fmt;
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, LocalFree,
    WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForMultipleObjects,
};

/// 変換を動かしている Morote が持つミューテックスの名前。
pub const CONVERTER_MUTEX: &str = r"Global\Morote.Converter";

/// ミューテックスを取れなかった理由。
#[derive(Debug, PartialEq, Eq)]
pub enum InstanceError {
    /// ほかの Morote が変換を動かしている
    AlreadyRunning,
    /// ミューテックスを作れない（Windows のエラー番号）
    Os(u32),
}

impl fmt::Display for InstanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRunning => write!(
                f,
                "Morote はすでに動いています（通知領域のアイコン版か、ほかのコンソールの morote run）。2 つ同時には動かせません"
            ),
            Self::Os(code) => write!(f, "二重起動の確認ができません（エラー {code}）"),
        }
    }
}

impl std::error::Error for InstanceError {}

/// 変換を動かしている印。落とすと手放す（プロセスが終われば OS も手放す）。
#[derive(Debug)]
pub struct InstanceGuard {
    handle: HANDLE,
}

// SAFETY: ミューテックスのハンドルはどのスレッドから閉じてもよい（所有権を取らずに作るので、スレッドに結び付かない）。
unsafe impl Send for InstanceGuard {}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        // SAFETY: handle は acquire で作った有効なハンドルで、ここでだけ閉じる。
        unsafe { CloseHandle(self.handle) };
    }
}

/// 名前 `name` のミューテックスを取る。すでにあれば、または開く権限がなければ（別の利用者・管理者が作ったもの）、
/// `InstanceError::AlreadyRunning`。
pub fn acquire(name: &str) -> Result<InstanceGuard, InstanceError> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: wide は 0 で終わる UTF-16。セキュリティ属性は既定、所有権は取らない（存在だけを印にする）。
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, wide.as_ptr()) };
    // SAFETY: 直前の呼び出しのエラー番号を読むだけ。
    let error = unsafe { GetLastError() };
    classify(handle, error)
}

/// `CreateMutexW` の結果を判定する。
fn classify(handle: HANDLE, error: u32) -> Result<InstanceGuard, InstanceError> {
    if handle.is_null() {
        return Err(if error == ERROR_ACCESS_DENIED {
            InstanceError::AlreadyRunning
        } else {
            InstanceError::Os(error)
        });
    }
    let guard = InstanceGuard { handle };
    if error == ERROR_ALREADY_EXISTS {
        // guard を落としてハンドルを閉じる（ほかのプロセスのミューテックスは残る）
        return Err(InstanceError::AlreadyRunning);
    }
    Ok(guard)
}

/// インストーラが動いている Morote を止めるためのイベントの名前（specs/005-installer/contracts/msi.md）。
pub const STOP_EVENT: &str = r"Global\Morote.Stop";

/// 停止のイベントの権限: システムと管理者だけがすべての操作をできる（ほかの利用者が Morote を止められないように）。
/// 作ったプロセスは、作ったときのハンドルで待てる。
const STOP_EVENT_SDDL: &str = "D:P(A;;GA;;;SY)(A;;GA;;;BA)";

/// 停止のイベントを待つスレッド。落とすと待つのをやめる（イベントが立っていなければ `on_stop` は呼ばない）。
#[derive(Debug)]
pub struct StopListener {
    /// 待つスレッド。quit より先に落とす（スレッドが quit を借りている）。
    thread: Option<JoinHandle<()>>,
    /// 待つのをやめさせるイベント（名前なし）。
    quit: Handle,
}

/// スレッドをまたいで渡すハンドル。閉じるのは持ち主だけ。
#[derive(Debug)]
struct Handle(HANDLE);

// SAFETY: イベントのハンドルはどのスレッドから使っても閉じてもよい。
unsafe impl Send for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: 有効なハンドルで、ここでだけ閉じる。
        unsafe { CloseHandle(self.0) };
    }
}

impl Drop for StopListener {
    fn drop(&mut self) {
        // SAFETY: quit は有効なイベントのハンドル。
        unsafe { SetEvent(self.quit.0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// 名前なしの、手動で戻すイベントを作る。
fn create_event(attributes: *const SECURITY_ATTRIBUTES, name: *const u16) -> Result<Handle, u32> {
    // SAFETY: attributes は null か有効な SECURITY_ATTRIBUTES、name は null か 0 で終わる UTF-16。
    let handle = unsafe { CreateEventW(attributes, 1, 0, name) };
    // SAFETY: 直前の呼び出しのエラー番号を読むだけ。
    let error = unsafe { GetLastError() };
    if handle.is_null() {
        return Err(error);
    }
    let handle = Handle(handle);
    if error == ERROR_ALREADY_EXISTS {
        return Err(error);
    }
    Ok(handle)
}

/// 名前 `name` の停止のイベントを作り、立ったら `on_stop` を（待つスレッドで）一度だけ呼ぶ。
/// イベントがすでにあれば（ほかのプロセスが作ったもの）、`InstanceError::Os(ERROR_ALREADY_EXISTS)`。
pub fn listen_stop(
    name: &str,
    on_stop: impl FnOnce() + Send + 'static,
) -> Result<StopListener, InstanceError> {
    listen_stop_with(name, STOP_EVENT_SDDL, on_stop)
}

fn listen_stop_with(
    name: &str,
    sddl: &str,
    on_stop: impl FnOnce() + Send + 'static,
) -> Result<StopListener, InstanceError> {
    let wide_sddl: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: wide_sddl は 0 で終わる UTF-16。作った記述子は下で LocalFree で手放す。
    let converted = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide_sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            std::ptr::null_mut(),
        )
    };
    if converted == 0 {
        // SAFETY: 直前の呼び出しのエラー番号を読むだけ。
        return Err(InstanceError::Os(unsafe { GetLastError() }));
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let stop = create_event(&attributes, wide_name.as_ptr());
    // SAFETY: ConvertStringSecurityDescriptorToSecurityDescriptorW が作った記述子。イベントは作るときに写し取っている。
    unsafe { LocalFree(descriptor) };
    let stop = stop.map_err(InstanceError::Os)?;
    let quit = create_event(std::ptr::null(), std::ptr::null()).map_err(InstanceError::Os)?;
    // 待つスレッドは quit を借りる。StopListener はスレッドを待ってから quit を閉じる（Drop の順）
    let quit_raw = quit.0 as isize;
    let thread = std::thread::Builder::new()
        .name("stop-event".into())
        .spawn(move || {
            let handles = [stop.0, quit_raw as HANDLE];
            // SAFETY: stop はこのスレッドが持ち、quit は StopListener がこのスレッドの終わりまで閉じない。
            let signaled = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) };
            if signaled == WAIT_OBJECT_0 {
                tracing::info!("インストーラの停止の要求で終わります");
                on_stop();
            }
            drop(stop);
        })
        .map_err(|_| InstanceError::Os(0))?;
    Ok(StopListener {
        thread: Some(thread),
        quit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;
    use windows_sys::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};

    /// 名前のイベントを、立てる権限で開く。
    fn open_for_set(name: &str) -> Result<HANDLE, u32> {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: wide は 0 で終わる UTF-16。
        let handle = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, wide.as_ptr()) };
        if handle.is_null() {
            // SAFETY: 直前の呼び出しのエラー番号を読むだけ。
            Err(unsafe { GetLastError() })
        } else {
            Ok(handle)
        }
    }

    #[test]
    /// イベントを立てると、`on_stop` が呼ばれる。
    fn stop_event_calls_on_stop() {
        let name = test_name("stop");
        let (sender, receiver) = mpsc::channel();
        let _listener = listen_stop_with(&name, "D:(A;;GA;;;WD)", move || {
            sender.send(()).unwrap();
        })
        .unwrap();
        let handle = open_for_set(&name).unwrap();
        // SAFETY: 開いた有効なハンドル。
        unsafe {
            SetEvent(handle);
            CloseHandle(handle);
        }
        receiver.recv_timeout(Duration::from_secs(2)).unwrap();
    }

    #[test]
    /// 落とすと待つのをやめ、`on_stop` は呼ばない。
    fn dropping_listener_does_not_call_on_stop() {
        let name = test_name("drop");
        let (sender, receiver) = mpsc::channel::<()>();
        let listener = listen_stop_with(&name, "D:(A;;GA;;;WD)", move || {
            sender.send(()).unwrap();
        })
        .unwrap();
        drop(listener);
        // スレッドが終わり、送り手が落ちている
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        // イベントも閉じている
        assert!(open_for_set(&name).is_err());
    }

    #[test]
    /// すでにある名前では待たない（ほかのプロセスが作ったイベントを信用しない）。
    fn existing_event_is_rejected() {
        let name = test_name("exists");
        let _first = listen_stop_with(&name, "D:(A;;GA;;;WD)", || {}).unwrap();
        assert_eq!(
            listen_stop_with(&name, "D:(A;;GA;;;WD)", || {}).unwrap_err(),
            InstanceError::Os(ERROR_ALREADY_EXISTS)
        );
    }

    #[test]
    /// 本番の権限では、管理者でなければ立てられない。
    fn stop_event_is_admin_only() {
        let name = test_name("acl");
        let _listener = listen_stop(&name, || {}).unwrap();
        let opened = open_for_set(&name);
        if crate::layout_install::is_admin() {
            // SAFETY: 開いた有効なハンドル。
            unsafe { CloseHandle(opened.unwrap()) };
        } else {
            assert_eq!(opened.unwrap_err(), ERROR_ACCESS_DENIED);
        }
    }

    #[test]
    fn stop_event_is_global() {
        assert!(STOP_EVENT.starts_with(r"Global\"));
    }

    /// 動いている Morote とぶつからない、テストごとの名前。
    fn test_name(tag: &str) -> String {
        format!(r"Local\Morote.Test.{tag}.{}", std::process::id())
    }

    #[test]
    /// 持っている間はほかは取れず、手放した後は取れる。
    fn second_acquire_fails_until_released() {
        let name = test_name("second");
        let first = acquire(&name).unwrap();
        assert_eq!(acquire(&name).unwrap_err(), InstanceError::AlreadyRunning);
        drop(first);
        assert!(acquire(&name).is_ok());
    }

    #[test]
    /// 開く権限がない（別の利用者・管理者が作った）ときも「すでに動いている」とみなす。
    fn access_denied_means_already_running() {
        assert_eq!(
            classify(std::ptr::null_mut(), ERROR_ACCESS_DENIED).unwrap_err(),
            InstanceError::AlreadyRunning
        );
        assert_eq!(
            classify(std::ptr::null_mut(), 5000).unwrap_err(),
            InstanceError::Os(5000)
        );
    }

    #[test]
    /// 本番の名前は、セッションによらず共通の `Global\` にある。
    fn converter_mutex_is_global() {
        assert!(CONVERTER_MUTEX.starts_with(r"Global\"));
    }
}
