//! 動いている Morote を止める（`StopMorote`。research.md R-05）。
//!
//! 停止のイベントを立て、変換のミューテックスがなくなるのを待つ。なくならなければ、
//! 導入先のフォルダの `morote.exe`・`morotew.exe` だけを強制的に終わらせる（zip 版の Morote は止めない）。
//! いまの MSI は `morote.exe` を入れないが、入れていた版（v0.1.0-alpha.7 まで）から更新するときのために止める。

use std::path::Path;

/// 止める実行ファイルの名前。
const EXES: [&str; 2] = ["morote.exe", "morotew.exe"];

/// 実行ファイル `image` が、導入先のフォルダ `folder` の Morote か（大文字と小文字は区別しない）。
pub fn in_folder(image: &Path, folder: &Path) -> bool {
    let (Some(dir), Some(name)) = (image.parent(), image.file_name()) else {
        return false;
    };
    let name = name.to_string_lossy();
    let normalize = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    EXES.iter().any(|exe| name.eq_ignore_ascii_case(exe))
        && !dir.as_os_str().is_empty()
        && normalize(dir) == normalize(folder)
}

#[cfg(windows)]
pub use windows_impl::stop;

#[cfg(windows)]
mod windows_impl {
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use morote::instance::{CONVERTER_MUTEX, STOP_EVENT};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        EVENT_MODIFY_STATE, OpenEventW, OpenMutexW, OpenProcess, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW, SetEvent,
        TerminateProcess, WaitForSingleObject,
    };

    use super::in_folder;

    /// 標準のアクセス権の「待つ」（windows-sys では Storage_FileSystem にあるので、ここで定める）。
    const SYNCHRONIZE: u32 = 0x0010_0000;

    /// 変換のミューテックスがなくなるのを待つ上限（research.md R-05）。
    const WAIT: Duration = Duration::from_secs(5);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// 停止のイベントを立てる。なければ（Morote が動いていなければ）`false`。
    fn signal_stop() -> bool {
        let name = wide(STOP_EVENT);
        // SAFETY: name は 0 で終わる UTF-16。開いたハンドルはすぐ閉じる。
        unsafe {
            let event = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
            if event.is_null() {
                return false;
            }
            SetEvent(event);
            CloseHandle(event);
        }
        true
    }

    /// 変換のミューテックスがあるか（変換を動かしている Morote があるか）。
    fn converter_running() -> bool {
        let name = wide(CONVERTER_MUTEX);
        // SAFETY: name は 0 で終わる UTF-16。開いたハンドルはすぐ閉じる。
        unsafe {
            let mutex = OpenMutexW(SYNCHRONIZE, 0, name.as_ptr());
            if mutex.is_null() {
                return false;
            }
            CloseHandle(mutex);
        }
        true
    }

    fn image_path(process: HANDLE) -> Option<PathBuf> {
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        // SAFETY: buffer は len 文字の書き込み可能な領域。
        let ok = unsafe {
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut len)
        };
        (ok != 0).then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..len as usize])))
    }

    /// 導入先のフォルダの Morote を強制的に終わらせる。終わらせた数を返す。
    fn kill_in_folder(folder: &Path, log: &dyn Fn(&str)) -> usize {
        let mut killed = 0;
        // SAFETY: プロセスの一覧を写し取り、使い終わったら閉じる。
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                log("プロセスの一覧を取れません");
                return 0;
            }
            let mut entry = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut more = Process32FirstW(snapshot, &mut entry) != 0;
            while more {
                let process = OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
                    0,
                    entry.th32ProcessID,
                );
                if !process.is_null() {
                    if let Some(image) = image_path(process)
                        && in_folder(&image, folder)
                    {
                        log(&format!("強制的に終わらせます: {}", image.display()));
                        TerminateProcess(process, 1);
                        WaitForSingleObject(process, 2000);
                        killed += 1;
                    }
                    CloseHandle(process);
                }
                more = Process32NextW(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
        killed
    }

    /// 動いている Morote を止める。止めたら（動いていたら）`true`。
    pub fn stop(folder: &Path, log: &dyn Fn(&str)) -> bool {
        let signaled = signal_stop();
        let running = converter_running();
        if !signaled && !running {
            // 変換していない Morote（起動の途中の画面など）も、フォルダの中なら終わらせる
            return kill_in_folder(folder, log) > 0;
        }
        log("動いている Morote に停止を求めました");
        let start = Instant::now();
        while converter_running() && start.elapsed() < WAIT {
            std::thread::sleep(Duration::from_millis(100));
        }
        if converter_running() {
            log("Morote が 5 秒のうちに終わりませんでした");
        }
        // 終わった後もプロセスが残っていれば（終わる途中など）、フォルダの中のものを終わらせる
        std::thread::sleep(Duration::from_millis(300));
        kill_in_folder(folder, log);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_only_morote_in_install_folder() {
        let folder = Path::new(r"C:\Program Files\Morote\");
        assert!(in_folder(
            Path::new(r"C:\Program Files\Morote\morotew.exe"),
            folder
        ));
        assert!(in_folder(
            Path::new(r"c:\program files\morote\MOROTE.EXE"),
            folder
        ));
        assert!(in_folder(
            Path::new(r"C:\Program Files\Morote\morote.exe"),
            Path::new(r"C:\Program Files\Morote")
        ));
        // zip 版、ほかのフォルダ、ほかのプログラム
        assert!(!in_folder(
            Path::new(r"C:\Tools\Morote\morotew.exe"),
            folder
        ));
        assert!(!in_folder(
            Path::new(r"C:\Program Files\Morote\sub\morote.exe"),
            folder
        ));
        assert!(!in_folder(
            Path::new(r"C:\Program Files\Morote\notepad.exe"),
            folder
        ));
        assert!(!in_folder(Path::new("morote.exe"), folder));
    }
}
