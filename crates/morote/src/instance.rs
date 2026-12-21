//! 二重起動の防止（specs/002-tray-resident/research.md R-05、FR-020〜FR-022）。
//!
//! 変換を始める前に、名前付きのミューテックス `Global\Morote.Converter` を作る。`Global\` の名前はサインインのセッションによらず共通なので、
//! 別の利用者の Morote ともぶつかる（Interception はシステム全体のキー入力を受け取るため）。
//! ミューテックスは、持っていたプロセスが異常終了しても OS が手放すので、次の起動を妨げない。

use std::fmt;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE,
};
use windows_sys::Win32::System::Threading::CreateMutexW;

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

#[cfg(test)]
mod tests {
    use super::*;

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
