//! Interception との連携（tasks.md T036、research.md R-06）。
//!
//! `interception.dll` は、実行ファイルと同じフォルダから実行時に読み込む（通常のインポートで DLL がないと、
//! プロセスが起動前に止まって案内を出せないため。FR-027）。必要な 7 関数だけを `interception.h` に合わせて宣言する。
//! コンテキストは `Drop` で必ず破棄する。破棄するとフィルタが外れ、キー入力は OS に通常どおり届く。
//!
//! Interception 版の `InputBackend`（イベントループ）は tasks.md T038 で作る。

// イベントループ（T038）とコマンドライン（T039）ができるまでは、ここの多くを使う所がない
#![allow(dead_code)]

use std::ffi::{CStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use kasane_core::encoding::RawStroke;
use kasane_core::key::{KeyAction, PhysicalKey};
use windows_sys::Win32::Foundation::{GetLastError, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};

use crate::backend::OpenError;

/// `interception.h` の `InterceptionKeyState`。
pub const KEY_UP: u16 = 0x01;
pub const KEY_E0: u16 = 0x02;
pub const KEY_E1: u16 = 0x04;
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

    /// フィルタを外す（キー入力をすべて OS に直接届ける）。
    pub fn clear_filter(&self) {
        // SAFETY: 同上。フィルタ 0 は「何も受け取らない」。
        unsafe { (self.api().set_filter)(self.raw, self.api().is_keyboard, 0) };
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(to_key(&stroke(0x1D, KEY_E1)), None);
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
    #[ignore = "Interception のドライバと DLL が要る。KASANE_INTERCEPTION_DLL に DLL のパスを入れて --ignored で動かす"]
    /// 本物の interception.dll を読み込み、コンテキストを作って破棄できる。フィルタは設定しないので、キー入力には影響しない。
    fn loads_real_library() {
        let path = PathBuf::from(
            std::env::var("KASANE_INTERCEPTION_DLL").expect("KASANE_INTERCEPTION_DLL がない"),
        );
        let library = Library::load(&path).unwrap();
        let context = library.create_context().unwrap();
        // 何も受け取らない設定のまま、期限 0 で待つと、すぐに戻る
        assert_eq!(context.wait(0), None);
    }

    #[test]
    /// DLL がないときは、その旨のエラーになる。
    fn missing_library_is_reported() {
        let path = std::env::temp_dir()
            .join("kasane-no-such-dir")
            .join("interception.dll");
        match Library::load(&path) {
            Err(OpenError::LibraryNotFound { path: p, .. }) => assert_eq!(p, path),
            other => panic!("{other:?}"),
        }
    }
}
