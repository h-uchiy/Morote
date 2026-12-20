//! 独自レイアウトの導入・削除・検出（tasks.md T037、research.md R-05、contracts/cli.md）。
//!
//! - 導入: レイアウト DLL を System32 に置き、元の値を `HKLM\SOFTWARE\Kasane` に保存してから、
//!   `HKLM\SYSTEM\CurrentControlSet\Services\i8042prt\Parameters` の `LayerDriver JPN` と `OverrideKeyboard*` を変える。
//! - 削除: 保存しておいた値に戻し、DLL を再起動のときに消すよう予約する。
//! - 検出: レジストリが本ソフトの DLL を指しているか、実際に読み込まれているレイアウトが本ソフトのものか。
//!
//! どの値をどう変えるかの判断（`plan_install`・`plan_uninstall`）は、レジストリの読み書きを `Store` 越しに行い、
//! 本物のレジストリを使わずにテストできるようにしている。

// コマンドライン（T039）ができるまでは、使う所がない
#![allow(dead_code)]

use std::fmt;
use std::path::{Path, PathBuf};

/// 本ソフトのレイアウト DLL のファイル名。
pub const DLL_NAME: &str = "kbdkasane.dll";
/// Windows 標準の日本語キーボードのレイアウト DLL。保存した元の値がないときは、これに戻す（R-05）。
pub const STANDARD_DLL: &str = "kbd106.dll";

/// 変えるレジストリのキー（`HKLM` の下）。
pub const LAYOUT_KEY: &str = r"SYSTEM\CurrentControlSet\Services\i8042prt\Parameters";
/// 元の値を保存するキー（`HKLM` の下）。
pub const SAVE_KEY: &str = r"SOFTWARE\Kasane";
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
                "レイアウト DLL が見つかりません: {}（kasane.exe と同じフォルダに {DLL_NAME} を置いてください）",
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
pub fn plan_install(store: &mut impl Store) -> Result<(), InstallError> {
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
    for (name, value, _) in layout_values() {
        store.set(LAYOUT_KEY, name, &value)?;
    }
    Ok(())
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
            // 元の値がない（保存していない、または元からなかった）とき、LayerDriver JPN は Windows 標準に戻す
            ("LayerDriver JPN", None) => {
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

/// 置くレイアウト DLL の場所: 実行ファイルと同じフォルダ。なければ開発用に、ビルドの出力先（target\kbd）も探す。
pub fn source_dll() -> Result<PathBuf, InstallError> {
    let exe = std::env::current_exe().map_err(|source| InstallError::File {
        path: PathBuf::from("kasane.exe"),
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

#[cfg(windows)]
#[allow(unused_imports)] // コマンドライン（T039）で使う
pub use windows_impl::{
    RegistryStore, install, is_admin, layout_is_loaded, system_dll_path, uninstall,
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
        HKEY, HKEY_LOCAL_MACHINE, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
        REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW,
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, MAPVK_VSC_TO_VK, MapVirtualKeyExW,
    };

    use kasane_core::encoding::{LEFT_FACE_MODIFIER, RIGHT_FACE_MODIFIER};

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
            // キーがなければ作る（HKLM\SOFTWARE\Kasane）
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

    /// 導入する（`kasane layout install`）。
    pub fn install() -> Result<PathBuf, InstallError> {
        if !is_admin() {
            return Err(InstallError::NotAdmin);
        }
        let source = source_dll()?;
        let target = system_dll_path();
        place_dll(&source, &target)?;
        plan_install(&mut RegistryStore)?;
        Ok(target)
    }

    /// 削除する（`kasane layout uninstall`）。導入されていなければ何もせず `false`。
    pub fn uninstall() -> Result<bool, InstallError> {
        if !is_admin() {
            return Err(InstallError::NotAdmin);
        }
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
    /// 元はなかった値は、削除のときに消す。LayerDriver JPN がなかったときは Windows 標準にする。
    fn absent_values_are_removed_on_uninstall() {
        let mut store = FakeStore::default();
        plan_install(&mut store).unwrap();
        plan_uninstall(&mut store).unwrap();
        assert_eq!(
            store.layout(),
            vec![(
                "LayerDriver JPN".to_string(),
                Value::Str(STANDARD_DLL.into())
            )]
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
                .get(LAYOUT_KEY, "NoSuchValueForKasaneTest")
                .unwrap(),
            None
        );
    }
}
