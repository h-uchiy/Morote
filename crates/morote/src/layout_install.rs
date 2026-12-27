//! 独自レイアウトの導入・削除・検出（tasks.md T037、research.md R-05、contracts/cli.md）。
//!
//! - 導入: レイアウト DLL を System32 に置き、元の値を `HKLM\SOFTWARE\Morote` に保存してから、
//!   `HKLM\SYSTEM\CurrentControlSet\Services\i8042prt\Parameters` の `LayerDriver JPN` と `OverrideKeyboard*` を変える。
//! - 削除: 保存しておいた値に戻し（元はなかった値は消す）、DLL を再起動のときに消すよう予約する。
//! - 検出: レジストリが本ソフトの DLL を指しているか、実際に読み込まれているレイアウトが本ソフトのものか。
//!
//! どの値をどう変えるかの判断（`plan_install`・`plan_uninstall`）は、レジストリの読み書きを `Store` 越しに行い、
//! 本物のレジストリを使わずにテストできるようにしている。

use std::fmt;
use std::path::{Path, PathBuf};

/// 本ソフトのレイアウト DLL のファイル名。
pub const DLL_NAME: &str = "kbdmorote.dll";
/// Windows 標準の日本語キーボードのレイアウト DLL。保存した元の値がないときは、これに戻す（R-05）。
pub const STANDARD_DLL: &str = "kbd106.dll";

/// 変えるレジストリのキー（`HKLM` の下）。
pub const LAYOUT_KEY: &str = r"SYSTEM\CurrentControlSet\Services\i8042prt\Parameters";
/// 元の値を保存するキー（`HKLM` の下）。
pub const SAVE_KEY: &str = r"SOFTWARE\Morote";
/// 元の値を保存したことを表す値の名前（DWORD 1）。元の値がなかった（値がなかった）ことも保存したことになる。
pub const SAVED_MARK: &str = "OriginalsSaved";

/// レジストリの値。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Value {
    Str(String),
    Dword(u32),
}

/// 導入で設定する値（名前、値、保存先の名前）。
/// `OverrideKeyboard*` は、実機検証 S1 で導入したときと同じ値（日本語 106/109 キーボード）にする。
pub fn layout_values() -> [(&'static str, Value, &'static str); 4] {
    [
        (
            "LayerDriver JPN",
            Value::Str(DLL_NAME.into()),
            "OriginalLayerDriver",
        ),
        (
            "OverrideKeyboardIdentifier",
            Value::Str("PCAT_106KEY".into()),
            "OriginalOverrideKeyboardIdentifier",
        ),
        (
            "OverrideKeyboardType",
            Value::Dword(7),
            "OriginalOverrideKeyboardType",
        ),
        (
            "OverrideKeyboardSubtype",
            Value::Dword(2),
            "OriginalOverrideKeyboardSubtype",
        ),
    ]
}

/// レジストリの読み書き（`HKLM` の下）。テストではメモリ上の偽物を使う。
pub trait Store {
    fn get(&self, key: &str, name: &str) -> Result<Option<Value>, InstallError>;
    fn set(&mut self, key: &str, name: &str, value: &Value) -> Result<(), InstallError>;
    fn delete(&mut self, key: &str, name: &str) -> Result<(), InstallError>;
}

/// 導入・削除の誤り。
#[derive(Debug)]
pub enum InstallError {
    /// 管理者権限がない（終了コード 5）
    NotAdmin,
    /// 置くレイアウト DLL が見つからない
    DllNotFound(PathBuf),
    /// ファイルの操作に失敗した
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    /// レジストリの操作に失敗した
    Registry {
        key: String,
        name: String,
        code: u32,
    },
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAdmin => write!(
                f,
                "管理者権限が必要です。管理者として実行したコンソールから実行してください"
            ),
            Self::DllNotFound(path) => write!(
                f,
                "レイアウト DLL が見つかりません: {}（morote.exe と同じフォルダに {DLL_NAME} を置いてください）",
                path.display()
            ),
            Self::File { path, source } => {
                write!(f, "{} を操作できません: {source}", path.display())
            }
            Self::Registry { key, name, code } => {
                write!(
                    f,
                    "レジストリ HKLM\\{key} の {name} を操作できません（エラー {code}）"
                )
            }
        }
    }
}

impl std::error::Error for InstallError {}

/// 導入でレジストリを変える。元の値はまだ保存していなければ保存する（すでに導入済みなら上書きしない）。
/// レイアウトの値を 1 つでも変えたら `true`（すでに同じ値なら何も書かず `false`。サインアウトが要るかの判断に使う。
/// specs/005-installer の research.md R-03）。
pub fn plan_install(store: &mut impl Store) -> Result<bool, InstallError> {
    let saved = store.get(SAVE_KEY, SAVED_MARK)? == Some(Value::Dword(1));
    if !saved {
        for (name, _, save_as) in layout_values() {
            let mut original = store.get(LAYOUT_KEY, name)?;
            // 手で本ソフトの DLL を設定してあった場合は、それを元の値にしない（削除で戻せなくなるため）
            if name == "LayerDriver JPN" && original == Some(Value::Str(DLL_NAME.into())) {
                original = Some(Value::Str(STANDARD_DLL.into()));
            }
            match original {
                Some(value) => store.set(SAVE_KEY, save_as, &value)?,
                None => store.delete(SAVE_KEY, save_as)?,
            }
        }
        store.set(SAVE_KEY, SAVED_MARK, &Value::Dword(1))?;
    }
    let mut changed = false;
    for (name, value, _) in layout_values() {
        if store.get(LAYOUT_KEY, name)?.as_ref() != Some(&value) {
            store.set(LAYOUT_KEY, name, &value)?;
            changed = true;
        }
    }
    Ok(changed)
}

/// 2 つのファイルの中身が同じか。どちらかを読めなければ `false`。
pub fn same_contents(a: &Path, b: &Path) -> bool {
    match (std::fs::read(a), std::fs::read(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// 導入の結果。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Installed {
    /// 置いた DLL の場所
    pub path: PathBuf,
    /// DLL かレジストリを変えた（サインアウトしてサインインし直すと有効になる）。`false` ならすでに導入済みで、何も変えていない
    pub changed: bool,
}

/// 削除でレジストリを元に戻す。導入されていなければ何もせず `false` を返す。
pub fn plan_uninstall(store: &mut impl Store) -> Result<bool, InstallError> {
    let saved = store.get(SAVE_KEY, SAVED_MARK)? == Some(Value::Dword(1));
    let ours = store.get(LAYOUT_KEY, "LayerDriver JPN")? == Some(Value::Str(DLL_NAME.into()));
    if !saved && !ours {
        return Ok(false);
    }
    for (name, _, save_as) in layout_values() {
        let original = if saved {
            store.get(SAVE_KEY, save_as)?
        } else {
            None
        };
        match (name, original) {
            (_, Some(value)) => store.set(LAYOUT_KEY, name, &value)?,
            // 元の値を保存していない（手で本ソフトの DLL を設定した）とき、LayerDriver JPN は Windows 標準に戻す。
            // 元からなかったと保存してあるときは、ほかの値と同じく消す（導入前と完全に同じにする。specs/005-installer の SC-002）
            ("LayerDriver JPN", None) if !saved => {
                store.set(LAYOUT_KEY, name, &Value::Str(STANDARD_DLL.into()))?
            }
            (_, None) => store.delete(LAYOUT_KEY, name)?,
        }
        store.delete(SAVE_KEY, save_as)?;
    }
    store.delete(SAVE_KEY, SAVED_MARK)?;
    Ok(true)
}

/// レジストリの `LayerDriver JPN` が本ソフトの DLL を指しているか（検出の 1）。
pub fn registry_points_to_us(store: &impl Store) -> Result<bool, InstallError> {
    Ok(store.get(LAYOUT_KEY, "LayerDriver JPN")? == Some(Value::Str(DLL_NAME.into())))
}

/// 本ソフトでも Windows 標準でもないレイアウト DLL（親指シフトのキーボードの Mk-2 のものなど）が `LayerDriver JPN` に設定されていれば、その名前。
/// インストーラが「導入前の値は保存し、削除で戻す」と知らせるのに使う（specs/005-installer の US1-3）。
/// 本ソフトを導入した後は、保存した元の値を見る。
pub fn other_layout(store: &impl Store) -> Result<Option<String>, InstallError> {
    let current = if store.get(SAVE_KEY, SAVED_MARK)? == Some(Value::Dword(1)) {
        store.get(SAVE_KEY, "OriginalLayerDriver")?
    } else {
        store.get(LAYOUT_KEY, "LayerDriver JPN")?
    };
    Ok(match current {
        Some(Value::Str(dll))
            if !dll.eq_ignore_ascii_case(DLL_NAME) && !dll.eq_ignore_ascii_case(STANDARD_DLL) =>
        {
            Some(dll)
        }
        _ => None,
    })
}

/// 置くレイアウト DLL の場所: 実行ファイルと同じフォルダ。なければ開発用に、ビルドの出力先（target\kbd）も探す。
pub fn source_dll() -> Result<PathBuf, InstallError> {
    let exe = std::env::current_exe().map_err(|source| InstallError::File {
        path: PathBuf::from("morote.exe"),
        source,
    })?;
    let dir = exe.parent().unwrap_or(Path::new("."));
    let beside = dir.join(DLL_NAME);
    if beside.exists() {
        return Ok(beside);
    }
    // cargo のビルドでは exe は target\debug（または release）、DLL は target\kbd にある
    let built = dir.join("..").join("kbd").join(DLL_NAME);
    if built.exists() {
        return Ok(built);
    }
    Err(InstallError::DllNotFound(beside))
}

/// 再起動のときのファイル操作の予約（`PendingFileRenameOperations` の値。元と先の組が並ぶ）から、
/// `target` を消す予約（先が空の組）を除く。除いたものがなければ `None`。
///
/// `layout uninstall` は DLL を消す予約をする。再起動する前に `layout install` したとき、これを残すと、
/// 再起動で DLL が消えて、レジストリだけが DLL を指す状態になる。
pub fn cancel_pending_delete(entries: &[String], target: &Path) -> Option<Vec<String>> {
    let target = target.to_string_lossy();
    let deletes_target = |from: &str, to: &str| {
        // 元は「\??\パス」。新しい Windows では先頭に「*1」などの印が付く
        let from = from.strip_prefix('*').map_or(from, |rest| {
            rest.trim_start_matches(|c: char| c.is_ascii_digit())
        });
        let path = from.strip_prefix(r"\??\").unwrap_or(from);
        to.is_empty() && path.eq_ignore_ascii_case(&target)
    };
    let mut kept = Vec::with_capacity(entries.len());
    let mut removed = false;
    let (pairs, rest) = entries.as_chunks::<2>();
    for [from, to] in pairs {
        if deletes_target(from, to) {
            removed = true;
        } else {
            kept.extend([from.clone(), to.clone()]);
        }
    }
    kept.extend_from_slice(rest);
    removed.then_some(kept)
}

#[cfg(windows)]
pub use windows_impl::{
    RegistryStore, install, install_from, is_admin, layout_is_loaded, system_dll_path, uninstall,
    uninstall_unchecked,
};

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HANDLE, WIN32_ERROR,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_WRITE, REG_DWORD, REG_MULTI_SZ, REG_OPTION_NON_VOLATILE,
        REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_MULTI_SZ, RRF_RT_REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, MAPVK_VSC_TO_VK, MapVirtualKeyExW,
    };

    use morote_core::encoding::{LEFT_FACE_MODIFIER, RIGHT_FACE_MODIFIER};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn wide_path(p: &Path) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        p.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    fn check(code: WIN32_ERROR, key: &str, name: &str) -> Result<(), InstallError> {
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(InstallError::Registry {
                key: key.into(),
                name: name.into(),
                code,
            })
        }
    }

    /// 本物のレジストリ（`HKLM`、64 ビットの表示）。
    #[derive(Debug, Default)]
    pub struct RegistryStore;

    impl Store for RegistryStore {
        fn get(&self, key: &str, name: &str) -> Result<Option<Value>, InstallError> {
            let (k, n) = (wide(key), wide(name));
            let mut kind: REG_VALUE_TYPE = 0;
            let mut size = 0u32;
            // SAFETY: 文字列は NUL 終端。データの領域を渡さずに、種類と大きさだけを問い合わせる。
            let code = unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    k.as_ptr(),
                    n.as_ptr(),
                    RRF_RT_REG_SZ | RRF_RT_REG_DWORD,
                    &mut kind,
                    std::ptr::null_mut(),
                    &mut size,
                )
            };
            if code == ERROR_FILE_NOT_FOUND {
                return Ok(None);
            }
            check(code, key, name)?;
            let mut buffer = vec![0u16; (size as usize).div_ceil(2).max(2)];
            let mut size = (buffer.len() * 2) as u32;
            // SAFETY: buffer は size バイトの書き込み可能な領域。
            let code = unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    k.as_ptr(),
                    n.as_ptr(),
                    RRF_RT_REG_SZ | RRF_RT_REG_DWORD,
                    &mut kind,
                    buffer.as_mut_ptr().cast(),
                    &mut size,
                )
            };
            check(code, key, name)?;
            Ok(Some(if kind == REG_DWORD {
                Value::Dword(u32::from(buffer[0]) | (u32::from(buffer[1]) << 16))
            } else {
                let chars = (size as usize / 2).min(buffer.len());
                let text = String::from_utf16_lossy(&buffer[..chars]);
                Value::Str(text.trim_end_matches('\0').to_string())
            }))
        }

        fn set(&mut self, key: &str, name: &str, value: &Value) -> Result<(), InstallError> {
            let k = wide(key);
            // キーがなければ作る（HKLM\SOFTWARE\Morote）
            let mut handle: HKEY = std::ptr::null_mut();
            // SAFETY: 文字列は NUL 終端。handle は成功したときだけ有効で、すぐに閉じる。
            let code = unsafe {
                RegCreateKeyExW(
                    HKEY_LOCAL_MACHINE,
                    k.as_ptr(),
                    0,
                    std::ptr::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_WRITE,
                    std::ptr::null(),
                    &mut handle,
                    std::ptr::null_mut(),
                )
            };
            check(code, key, name)?;
            // SAFETY: 直前に開いたハンドルを閉じる。
            unsafe { RegCloseKey(handle) };
            let n = wide(name);
            let code = match value {
                Value::Str(s) => {
                    let data = wide(s);
                    // SAFETY: data は NUL を含めて data.len() 個の UTF-16。
                    unsafe {
                        RegSetKeyValueW(
                            HKEY_LOCAL_MACHINE,
                            k.as_ptr(),
                            n.as_ptr(),
                            REG_SZ,
                            data.as_ptr().cast(),
                            (data.len() * 2) as u32,
                        )
                    }
                }
                Value::Dword(d) => {
                    // SAFETY: d は 4 バイト。
                    unsafe {
                        RegSetKeyValueW(
                            HKEY_LOCAL_MACHINE,
                            k.as_ptr(),
                            n.as_ptr(),
                            REG_DWORD,
                            (d as *const u32).cast(),
                            4,
                        )
                    }
                }
            };
            check(code, key, name)
        }

        fn delete(&mut self, key: &str, name: &str) -> Result<(), InstallError> {
            let (k, n) = (wide(key), wide(name));
            // SAFETY: 文字列は NUL 終端。
            let code = unsafe { RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), n.as_ptr()) };
            if code == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            check(code, key, name)
        }
    }

    /// 管理者として（昇格して）動いているか。
    pub fn is_admin() -> bool {
        let mut token: HANDLE = std::ptr::null_mut();
        // SAFETY: 自分のプロセスのトークンを、問い合わせだけの権限で開く。
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size = 0u32;
        // SAFETY: elevation は TOKEN_ELEVATION の大きさの書き込み可能な領域。
        let ok = unsafe {
            GetTokenInformation(
                token,
                TokenElevation,
                (&mut elevation as *mut TOKEN_ELEVATION).cast(),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            )
        };
        // SAFETY: 開いたトークンを閉じる。
        unsafe { CloseHandle(token) };
        ok != 0 && elevation.TokenIsElevated != 0
    }

    /// System32 に置くレイアウト DLL のパス。
    pub fn system_dll_path() -> PathBuf {
        let mut buffer = [0u16; 260];
        // SAFETY: buffer は 260 文字分の書き込み可能な領域。
        let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        let dir = if len > 0 && len < buffer.len() {
            PathBuf::from(String::from_utf16_lossy(&buffer[..len]))
        } else {
            PathBuf::from(r"C:\Windows\System32")
        };
        dir.join(DLL_NAME)
    }

    /// 再起動のときにファイルを消すよう予約する。
    fn delete_on_reboot(path: &Path) -> Result<(), InstallError> {
        let p = wide_path(path);
        // SAFETY: p は NUL 終端。移動先 NULL と DELAY_UNTIL_REBOOT で、再起動のときの削除を予約する。
        if unsafe { MoveFileExW(p.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) } == 0 {
            return Err(InstallError::File {
                path: path.to_path_buf(),
                source: std::io::Error::last_os_error(),
            });
        }
        Ok(())
    }

    /// 再起動のときのファイル操作の予約が入るキーと値。
    const SESSION_MANAGER: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager";
    const PENDING: &str = "PendingFileRenameOperations";

    /// 再起動のときのファイル操作の予約を読む。予約がなければ空。
    fn read_pending() -> Result<Vec<String>, InstallError> {
        let (k, n) = (wide(SESSION_MANAGER), wide(PENDING));
        let mut size = 0u32;
        // SAFETY: 文字列は NUL 終端。データの領域を渡さずに、大きさだけを問い合わせる。
        let code = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                k.as_ptr(),
                n.as_ptr(),
                RRF_RT_REG_MULTI_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut size,
            )
        };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(Vec::new());
        }
        check(code, SESSION_MANAGER, PENDING)?;
        let mut buffer = vec![0u16; (size as usize).div_ceil(2) + 2];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: buffer は size バイトの書き込み可能な領域。
        let code = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                k.as_ptr(),
                n.as_ptr(),
                RRF_RT_REG_MULTI_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        check(code, SESSION_MANAGER, PENDING)?;
        buffer.truncate(size as usize / 2);
        // 各項目は NUL で終わり、最後にもう 1 つ NUL が付く。空の項目（削除の予約の先）もある
        while buffer.last() == Some(&0) {
            buffer.pop();
        }
        let text = String::from_utf16_lossy(&buffer);
        let mut entries: Vec<String> = text.split('\0').map(str::to_string).collect();
        // 末尾の空の項目は、NUL を取り除いたときに消えた分を戻す（組の数を保つ）
        if entries.len() % 2 == 1 {
            entries.push(String::new());
        }
        Ok(entries)
    }

    /// 再起動のときのファイル操作の予約を書く。予約がなくなれば値を消す。
    fn write_pending(entries: &[String]) -> Result<(), InstallError> {
        if entries.is_empty() {
            return RegistryStore.delete(SESSION_MANAGER, PENDING);
        }
        let mut data: Vec<u16> = Vec::new();
        for entry in entries {
            data.extend(entry.encode_utf16());
            data.push(0);
        }
        data.push(0);
        let (k, n) = (wide(SESSION_MANAGER), wide(PENDING));
        // SAFETY: data は data.len() 個の UTF-16 で、REG_MULTI_SZ の形（最後に NUL が 2 つ）。
        let code = unsafe {
            RegSetKeyValueW(
                HKEY_LOCAL_MACHINE,
                k.as_ptr(),
                n.as_ptr(),
                REG_MULTI_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        check(code, SESSION_MANAGER, PENDING)
    }

    /// `target` を再起動のときに消す予約があれば取り消す。
    fn cancel_delete_on_reboot(target: &Path) -> Result<(), InstallError> {
        let entries = read_pending()?;
        if let Some(kept) = cancel_pending_delete(&entries, target) {
            write_pending(&kept)?;
        }
        Ok(())
    }

    /// DLL を System32 に置く。使用中で上書きできなければ、今のものの名前を変えて（再起動のときに消す）から置く。
    fn place_dll(source: &Path, target: &Path) -> Result<(), InstallError> {
        let file_error = |path: &Path| {
            let path = path.to_path_buf();
            move |source| InstallError::File { path, source }
        };
        match std::fs::copy(source, target) {
            Ok(_) => Ok(()),
            Err(_) if target.exists() => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                let old = target.with_extension(format!("dll.old-{stamp}"));
                std::fs::rename(target, &old).map_err(file_error(target))?;
                delete_on_reboot(&old)?;
                std::fs::copy(source, target).map_err(file_error(target))?;
                Ok(())
            }
            Err(e) => Err(InstallError::File {
                path: target.to_path_buf(),
                source: e,
            }),
        }
    }

    /// 導入する（`morote layout install`）。DLL は実行ファイルと同じフォルダのもの。
    pub fn install() -> Result<Installed, InstallError> {
        if !is_admin() {
            return Err(InstallError::NotAdmin);
        }
        install_from(&source_dll()?)
    }

    /// `source` の DLL で導入する（インストーラのカスタムアクションからも使う。管理者かシステムの権限で呼ぶ）。
    /// System32 の DLL が同じ中身なら置き直さない。
    pub fn install_from(source: &Path) -> Result<Installed, InstallError> {
        if !source.exists() {
            return Err(InstallError::DllNotFound(source.to_path_buf()));
        }
        let target = system_dll_path();
        let dll_changed = !same_contents(source, &target);
        if dll_changed {
            place_dll(source, &target)?;
        }
        // 削除した後、再起動する前に導入し直したときは、削除の予約を取り消す
        cancel_delete_on_reboot(&target)?;
        let registry_changed = plan_install(&mut RegistryStore)?;
        Ok(Installed {
            path: target,
            changed: dll_changed || registry_changed,
        })
    }

    /// 削除する（`morote layout uninstall`）。導入されていなければ何もせず `false`。
    pub fn uninstall() -> Result<bool, InstallError> {
        if !is_admin() {
            return Err(InstallError::NotAdmin);
        }
        uninstall_unchecked()
    }

    /// 権限を確かめずに削除する（インストーラのカスタムアクションから使う。管理者かシステムの権限で呼ぶ）。
    pub fn uninstall_unchecked() -> Result<bool, InstallError> {
        if !plan_uninstall(&mut RegistryStore)? {
            return Ok(false);
        }
        let target = system_dll_path();
        if target.exists() {
            // 読み込まれているので今は消せない。再起動のときに消す
            delete_on_reboot(&target)?;
        }
        Ok(true)
    }

    /// 実際に読み込まれているレイアウトが本ソフトのものか（検出の 2）。
    /// 仮想修飾キーのスキャンコードが、本ソフトの VK になるかで判定する。
    pub fn layout_is_loaded() -> bool {
        // SAFETY: 引数 0 は呼び出したスレッドのレイアウト。
        let hkl = unsafe { GetKeyboardLayout(0) };
        [LEFT_FACE_MODIFIER, RIGHT_FACE_MODIFIER].iter().all(|key| {
            // SAFETY: 値を変換するだけの API。
            let vk = unsafe { MapVirtualKeyExW(u32::from(key.scan), MAPVK_VSC_TO_VK, hkl) };
            vk == u32::from(key.vk)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    /// 再起動のときの予約から、DLL を消す予約だけを除く。名前の変更や、ほかのファイルの削除は残す。
    fn cancel_pending_delete_removes_only_deletes_of_target() {
        let target = Path::new(r"C:\WINDOWS\system32\kbdmorote.dll");
        let entries = strings(&[
            r"*1\??\C:\Windows\System32\kbdmorote.dll",
            "",
            r"*1\??\C:\Windows\System32\kbdmorote.dll.old-1",
            "",
            r"\??\C:\Windows\System32\kbdmorote.dll",
            "",
            r"\??\C:\a.txt",
            r"!\??\C:\b.txt",
            r"\??\C:\Windows\System32\kbdmorote.dll",
            r"!\??\C:\c.dll",
        ]);
        assert_eq!(
            cancel_pending_delete(&entries, target),
            Some(strings(&[
                r"*1\??\C:\Windows\System32\kbdmorote.dll.old-1",
                "",
                r"\??\C:\a.txt",
                r"!\??\C:\b.txt",
                r"\??\C:\Windows\System32\kbdmorote.dll",
                r"!\??\C:\c.dll",
            ]))
        );
        assert_eq!(
            cancel_pending_delete(&strings(&[r"\??\C:\a.txt", ""]), target),
            None
        );
        assert_eq!(cancel_pending_delete(&[], target), None);
    }

    /// メモリ上のレジストリ。
    #[derive(Default, Debug)]
    struct FakeStore(HashMap<(String, String), Value>);

    impl FakeStore {
        /// Windows 標準の日本語キーボードの値。
        fn standard() -> Self {
            let mut s = Self::default();
            s.put(
                LAYOUT_KEY,
                "LayerDriver JPN",
                Value::Str(STANDARD_DLL.into()),
            );
            s.put(
                LAYOUT_KEY,
                "OverrideKeyboardIdentifier",
                Value::Str("PCAT_106KEY".into()),
            );
            s.put(LAYOUT_KEY, "OverrideKeyboardType", Value::Dword(7));
            s.put(LAYOUT_KEY, "OverrideKeyboardSubtype", Value::Dword(2));
            s
        }

        fn put(&mut self, key: &str, name: &str, value: Value) {
            self.0.insert((key.into(), name.into()), value);
        }

        fn layout(&self) -> Vec<(String, Value)> {
            let mut v: Vec<_> = self
                .0
                .iter()
                .filter(|((k, _), _)| k == LAYOUT_KEY)
                .map(|((_, n), v)| (n.clone(), v.clone()))
                .collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v
        }

        fn saved_count(&self) -> usize {
            self.0.keys().filter(|(k, _)| k == SAVE_KEY).count()
        }
    }

    impl Store for FakeStore {
        fn get(&self, key: &str, name: &str) -> Result<Option<Value>, InstallError> {
            Ok(self.0.get(&(key.into(), name.into())).cloned())
        }
        fn set(&mut self, key: &str, name: &str, value: &Value) -> Result<(), InstallError> {
            self.put(key, name, value.clone());
            Ok(())
        }
        fn delete(&mut self, key: &str, name: &str) -> Result<(), InstallError> {
            self.0.remove(&(key.into(), name.into()));
            Ok(())
        }
    }

    #[test]
    /// 導入すると本ソフトの DLL を指し、削除すると導入前とまったく同じに戻る。保存の値も残らない。
    fn install_then_uninstall_restores_everything() {
        let mut store = FakeStore::standard();
        store.put(LAYOUT_KEY, "OverrideKeyboardSubtype", Value::Dword(0x52)); // Mk-2 のような値
        let before = store.layout();
        plan_install(&mut store).unwrap();
        assert!(registry_points_to_us(&store).unwrap());
        assert_eq!(
            store.get(LAYOUT_KEY, "OverrideKeyboardSubtype").unwrap(),
            Some(Value::Dword(2))
        );
        assert!(plan_uninstall(&mut store).unwrap());
        assert_eq!(store.layout(), before);
        assert_eq!(store.saved_count(), 0);
    }

    #[test]
    /// 2 回導入しても、元の値は最初のものが保たれる。
    fn second_install_keeps_originals() {
        let mut store = FakeStore::standard();
        let before = store.layout();
        plan_install(&mut store).unwrap();
        plan_install(&mut store).unwrap();
        plan_uninstall(&mut store).unwrap();
        assert_eq!(store.layout(), before);
    }

    #[test]
    /// 導入でレジストリを変えたかを返す。2 回目（同じ値）は変えない（specs/005-installer の research.md R-03）。
    fn install_reports_whether_registry_changed() {
        let mut store = FakeStore::standard();
        assert!(plan_install(&mut store).unwrap());
        assert!(!plan_install(&mut store).unwrap());
        // 1 つでも値が違えば、変える
        store.put(LAYOUT_KEY, "OverrideKeyboardType", Value::Dword(4));
        assert!(plan_install(&mut store).unwrap());
        assert!(!plan_install(&mut store).unwrap());
    }

    #[test]
    /// 中身が同じファイルは置き直さない。違えば（大きさが同じでも）置き直す。ないときも置く。
    fn same_contents_detects_identical_files() {
        let dir = std::env::temp_dir().join(format!("morote-test-same-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b, c) = (dir.join("a"), dir.join("b"), dir.join("c"));
        std::fs::write(&a, b"abcd").unwrap();
        std::fs::write(&b, b"abcd").unwrap();
        std::fs::write(&c, b"abce").unwrap();
        assert!(same_contents(&a, &b));
        assert!(!same_contents(&a, &c));
        assert!(!same_contents(&a, &dir.join("none")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    /// 元はなかった値は、削除のときに消す（LayerDriver JPN も。導入前と完全に同じにする。specs/005-installer の SC-002）。
    fn absent_values_are_removed_on_uninstall() {
        let mut store = FakeStore::default();
        plan_install(&mut store).unwrap();
        plan_uninstall(&mut store).unwrap();
        assert_eq!(store.layout(), vec![]);
        assert_eq!(store.saved_count(), 0);
    }

    #[test]
    /// 元の値を保存していないのに本ソフトの DLL を指しているとき（手で設定した）は、Windows 標準に戻す。
    fn unsaved_manual_setting_falls_back_to_standard() {
        let mut store = FakeStore::default();
        store.put(LAYOUT_KEY, "LayerDriver JPN", Value::Str(DLL_NAME.into()));
        assert!(plan_uninstall(&mut store).unwrap());
        assert_eq!(
            store.get(LAYOUT_KEY, "LayerDriver JPN").unwrap(),
            Some(Value::Str(STANDARD_DLL.into()))
        );
    }

    #[test]
    /// 手で本ソフトの DLL を設定してあっても、それを元の値として保存しない。
    fn manual_setting_is_not_saved_as_original() {
        let mut store = FakeStore::standard();
        store.put(LAYOUT_KEY, "LayerDriver JPN", Value::Str(DLL_NAME.into()));
        plan_install(&mut store).unwrap();
        plan_uninstall(&mut store).unwrap();
        assert_eq!(
            store.get(LAYOUT_KEY, "LayerDriver JPN").unwrap(),
            Some(Value::Str(STANDARD_DLL.into()))
        );
    }

    #[test]
    /// ほかの独自レイアウトは、導入の前は今の値で、導入の後は保存した元の値で分かる。大文字と小文字は区別しない。
    fn other_layout_is_detected_before_and_after_install() {
        let mut store = FakeStore::standard();
        assert_eq!(other_layout(&store).unwrap(), None);
        store.put(
            LAYOUT_KEY,
            "LayerDriver JPN",
            Value::Str("KBD106.DLL".into()),
        );
        assert_eq!(other_layout(&store).unwrap(), None);
        store.put(
            LAYOUT_KEY,
            "LayerDriver JPN",
            Value::Str("kbdoyay.dll".into()),
        );
        assert_eq!(
            other_layout(&store).unwrap().as_deref(),
            Some("kbdoyay.dll")
        );
        plan_install(&mut store).unwrap();
        assert_eq!(
            other_layout(&store).unwrap().as_deref(),
            Some("kbdoyay.dll")
        );
        plan_uninstall(&mut store).unwrap();
        // 値がないとき・本ソフトのとき
        let mut store = FakeStore::default();
        assert_eq!(other_layout(&store).unwrap(), None);
        plan_install(&mut store).unwrap();
        assert_eq!(other_layout(&store).unwrap(), None);
    }

    #[test]
    /// 導入されていなければ、削除は何もしない。
    fn uninstall_without_install_does_nothing() {
        let mut store = FakeStore::standard();
        let before = store.layout();
        assert!(!plan_uninstall(&mut store).unwrap());
        assert_eq!(store.layout(), before);
    }

    #[cfg(windows)]
    #[test]
    /// 本物のレジストリを読むだけ（書かない）。LayerDriver JPN は文字列として読める。
    fn reads_real_registry() {
        let value = RegistryStore.get(LAYOUT_KEY, "LayerDriver JPN").unwrap();
        assert!(matches!(value, Some(Value::Str(_)) | None), "{value:?}");
        assert_eq!(
            RegistryStore
                .get(LAYOUT_KEY, "NoSuchValueForMoroteTest")
                .unwrap(),
            None
        );
    }
}
