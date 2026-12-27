//! Windows Installer の API とのやりとり（プロパティ、ログ、再起動の要求）。

use std::panic::{AssertUnwindSafe, catch_unwind};

use windows_sys::Win32::Foundation::{ERROR_INSTALL_FAILURE, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows_sys::Win32::System::ApplicationInstallationAndServicing::{
    INSTALLMESSAGE_INFO, MSIHANDLE, MSIRUNMODE_REBOOTATEND, MsiCloseHandle, MsiCreateRecord,
    MsiGetPropertyW, MsiProcessMessage, MsiRecordSetStringW, MsiSetMode, MsiSetPropertyW,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// カスタムアクションに渡された、導入の作業のハンドル。
#[derive(Debug, Clone, Copy)]
pub struct Session(MSIHANDLE);

impl Session {
    /// プロパティの値。ないときは空。
    pub fn property(self, name: &str) -> String {
        let name = wide(name);
        let mut empty = [0u16; 1];
        let mut len = 0u32;
        // SAFETY: name は 0 で終わる UTF-16。大きさ 0 の領域で、要る長さ（0 を除く文字数）を問い合わせる。
        let code = unsafe { MsiGetPropertyW(self.0, name.as_ptr(), empty.as_mut_ptr(), &mut len) };
        if code != ERROR_MORE_DATA {
            return String::new();
        }
        let mut buffer = vec![0u16; len as usize + 1];
        let mut len = buffer.len() as u32;
        // SAFETY: buffer は len 文字の書き込み可能な領域。
        let code = unsafe { MsiGetPropertyW(self.0, name.as_ptr(), buffer.as_mut_ptr(), &mut len) };
        if code != ERROR_SUCCESS {
            return String::new();
        }
        String::from_utf16_lossy(&buffer[..len as usize])
    }

    /// プロパティを設定する（即時のカスタムアクションだけ）。
    pub fn set_property(self, name: &str, value: &str) -> Result<(), String> {
        let (name_w, value_w) = (wide(name), wide(value));
        // SAFETY: どちらも 0 で終わる UTF-16。
        let code = unsafe { MsiSetPropertyW(self.0, name_w.as_ptr(), value_w.as_ptr()) };
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!(
                "プロパティ {name} を設定できません（エラー {code}）"
            ))
        }
    }

    /// 導入のログ（`/l*v`）に書く。
    pub fn log(self, text: &str) {
        // SAFETY: 1 つの欄のレコードを作り、使い終わったら閉じる。
        unsafe {
            let record = MsiCreateRecord(1);
            if record == 0 {
                return;
            }
            // 欄 0 は書式。値の中の [ ] を書式として読まないよう、値は欄 1 に入れる
            let format = wide("Morote: [1]");
            let text = wide(text);
            MsiRecordSetStringW(record, 0, format.as_ptr());
            MsiRecordSetStringW(record, 1, text.as_ptr());
            MsiProcessMessage(self.0, INSTALLMESSAGE_INFO, record);
            MsiCloseHandle(record);
        }
    }

    /// 終わったときに再起動が要ることにする（画面なしでは終了コード 3010 になる）。即時のカスタムアクションからだけ効く。
    pub fn request_reboot(self) {
        // SAFETY: ハンドルに対して状態を立てるだけ。
        unsafe { MsiSetMode(self.0, MSIRUNMODE_REBOOTATEND, 1) };
    }
}

/// カスタムアクションの本体を動かし、結果を Windows Installer の戻り値にする。
/// 誤りはログに書いて失敗（1603）にする。パニックも DLL の外に出さない。
pub fn run(
    handle: MSIHANDLE,
    name: &str,
    action: impl FnOnce(Session) -> Result<(), String>,
) -> u32 {
    let session = Session(handle);
    match catch_unwind(AssertUnwindSafe(|| action(session))) {
        Ok(Ok(())) => ERROR_SUCCESS,
        Ok(Err(message)) => {
            session.log(&format!("{name} が失敗しました: {message}"));
            ERROR_INSTALL_FAILURE
        }
        Err(_) => {
            session.log(&format!("{name} で予期しない誤りが起きました"));
            ERROR_INSTALL_FAILURE
        }
    }
}
