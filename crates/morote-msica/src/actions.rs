//! カスタムアクションの入口（Package.wxs の `CustomAction` の `DllEntry`）。

use std::path::{Path, PathBuf};

use morote::autostart;
use morote::layout_install::{self, RegistryStore, Store, Value};
use windows_sys::Win32::System::ApplicationInstallationAndServicing::MSIHANDLE;

use crate::data::{self, ActionData};
use crate::msi::{Session, run};
use crate::plan::{self, Facts};

/// 遅延のカスタムアクションの `CustomActionData`。
fn action_data(session: Session) -> Result<ActionData, String> {
    data::parse(&session.property("CustomActionData")).map_err(|e| e.to_string())
}

fn yes(data: &ActionData, key: &str) -> Result<bool, String> {
    Ok(data.get(key).map_err(|e| e.to_string())? == "1")
}

fn get<'a>(data: &'a ActionData, key: &str) -> Result<&'a str, String> {
    data.get(key).map_err(|e| e.to_string())
}

/// 即時（画面の順序と実行の順序の両方）: ほかの独自レイアウトがあれば、その名前を `MOROTE_OTHER_LAYOUT` に入れる（US1-3）。
#[unsafe(no_mangle)]
pub extern "system" fn DetectLayout(handle: MSIHANDLE) -> u32 {
    run(handle, "DetectLayout", |session| {
        match layout_install::other_layout(&RegistryStore) {
            Ok(Some(dll)) => {
                session.log(&format!("ほかの独自レイアウトがあります: {dll}"));
                session.set_property("MOROTE_OTHER_LAYOUT", &dll)
            }
            Ok(None) => Ok(()),
            // 案内のためだけなので、読めなくても導入は続ける
            Err(e) => {
                session.log(&format!("レイアウトの設定を読めません: {e}"));
                Ok(())
            }
        }
    })
}

/// 即時（画面の順序、実行の後）: サインアウトが要るか（レジストリと読み込まれているレイアウトが食い違うか）を
/// `MOROTE_SIGNOUT_NEEDED` に入れる。終わりの画面の案内を選ぶのに使う（常駐部の `layout_guidance` と同じ判断）。
#[unsafe(no_mangle)]
pub extern "system" fn CheckSignOut(handle: MSIHANDLE) -> u32 {
    run(handle, "CheckSignOut", |session| {
        let registered = layout_install::registry_points_to_us(&RegistryStore).unwrap_or(false);
        let loaded = layout_install::layout_is_loaded();
        session.log(&format!(
            "レイアウト: レジストリ {registered}、読み込み {loaded}"
        ));
        if registered != loaded {
            session.set_property("MOROTE_SIGNOUT_NEEDED", "1")?;
        }
        Ok(())
    })
}

/// 即時（実行の順序）: 遅延のカスタムアクションの `CustomActionData` を作る。
#[unsafe(no_mangle)]
pub extern "system" fn PrepareData(handle: MSIHANDLE) -> u32 {
    run(handle, "PrepareData", |session| {
        let layout_was_installed =
            layout_install::registry_points_to_us(&RegistryStore).map_err(|e| e.to_string())?;
        let facts = Facts {
            user_sid: session.property("UserSID"),
            ui_level: session.property("UILevel"),
            install_folder: PathBuf::from(session.property("INSTALLFOLDER")),
            layout_was_installed,
            full_uninstall: session.property("REMOVE").eq_ignore_ascii_case("ALL")
                && session.property("UPGRADINGPRODUCTCODE").is_empty(),
        };
        session.log(&format!("{facts:?}"));
        for (action, value) in plan::action_data(&facts) {
            session.set_property(action, &value)?;
        }
        Ok(())
    })
}

/// 遅延: 独自レイアウトを導入する。変えたときは、画面なしなら再起動の要求（3010）にする（research.md R-03、R-07）。
#[unsafe(no_mangle)]
pub extern "system" fn LayoutInstall(handle: MSIHANDLE) -> u32 {
    run(handle, "LayoutInstall", |session| {
        let data = action_data(session)?;
        let dll = get(&data, "Dll")?;
        let installed = layout_install::install_from(Path::new(dll)).map_err(|e| e.to_string())?;
        session.log(&format!(
            "独自レイアウト: {}（{}）",
            installed.path.display(),
            if installed.changed {
                "変えた"
            } else {
                "変えていない"
            }
        ));
        if installed.changed && yes(&data, "Silent")? {
            mark_reboot(session)?;
        }
        Ok(())
    })
}

/// 巻き戻し: 導入の前に本ソフトのレイアウトがなかったときだけ外す（更新の失敗で前の版のレイアウトを外さない）。
#[unsafe(no_mangle)]
pub extern "system" fn LayoutInstallRollback(handle: MSIHANDLE) -> u32 {
    run(handle, "LayoutInstallRollback", |session| {
        // 失敗した導入では RequestReboot が動かないので、置いた印を消す（次の導入で 3010 にしないように）
        let _ = RegistryStore.delete(INSTALLER_KEY, REBOOT_MARK);
        let data = action_data(session)?;
        if yes(&data, "WasInstalled")? {
            session.log("導入の前からレイアウトがあったので、外しません");
            return Ok(());
        }
        layout_install::uninstall_unchecked().map_err(|e| e.to_string())?;
        Ok(())
    })
}

/// 遅延: 導入した利用者のログオン時に Morote を起動するタスクを登録する（research.md R-04）。
#[unsafe(no_mangle)]
pub extern "system" fn TaskRegister(handle: MSIHANDLE) -> u32 {
    run(handle, "TaskRegister", |session| {
        let data = action_data(session)?;
        let (sid, exe) = (get(&data, "Sid")?, get(&data, "Exe")?);
        autostart::register(sid, Path::new(exe)).map_err(|e| e.to_string())?;
        session.log(&format!("自動起動のタスクを登録しました: {sid}"));
        Ok(())
    })
}

/// 巻き戻し: 登録したタスクを消す。
#[unsafe(no_mangle)]
pub extern "system" fn TaskRegisterRollback(handle: MSIHANDLE) -> u32 {
    run(handle, "TaskRegisterRollback", |session| {
        let data = action_data(session)?;
        let sid = get(&data, "Sid")?;
        let name = autostart::task_name(sid).ok_or_else(|| format!("SID ではありません: {sid}"))?;
        autostart::unregister(&name).map_err(|e| e.to_string())
    })
}

/// 止めた Morote を更新の後に起動し直す印の場所（`HKLM` の下）。古い版の削除で止めても、新しい版が起動し直せるように残す。
const INSTALLER_KEY: &str = r"SOFTWARE\Morote\Installer";
const RESTART_MARK: &str = "RestartMorote";
/// 画面なしで、サインアウトが要る変更をした印。遅延のカスタムアクションからは再起動の要求（`MsiSetMode`）が効かないので、
/// 導入の後の即時のカスタムアクション `RequestReboot` が、この印を見て要求する（WiX の Util 拡張と同じ方法）。
const REBOOT_MARK: &str = "RebootRequired";

/// 遅延のカスタムアクションから: 終わったときに再起動の要求（3010）にする印を置く。
fn mark_reboot(session: Session) -> Result<(), String> {
    session.log("サインアウト（か再起動）が要ります");
    RegistryStore
        .set(INSTALLER_KEY, REBOOT_MARK, &Value::Dword(1))
        .map_err(|e| e.to_string())
}

/// 即時（実行の順序、`InstallFinalize` の後）: 印があれば消し、再起動の要求にする（画面なしで終了コード 3010）。
#[unsafe(no_mangle)]
pub extern "system" fn RequestReboot(handle: MSIHANDLE) -> u32 {
    run(handle, "RequestReboot", |session| {
        let marked = RegistryStore
            .get(INSTALLER_KEY, REBOOT_MARK)
            .map_err(|e| e.to_string())?
            == Some(Value::Dword(1));
        if marked {
            if let Err(e) = RegistryStore.delete(INSTALLER_KEY, REBOOT_MARK) {
                session.log(&format!("再起動の印を消せません: {e}"));
            }
            session.request_reboot();
        }
        Ok(())
    })
}

/// 遅延（導入の終わり）: 導入・更新で止めた Morote を、導入した利用者のタスクで起動し直す（US3-1）。
/// タスクがなければ起動し直さない（終わりの画面で、スタートメニューから起動するよう案内している）。
#[unsafe(no_mangle)]
pub extern "system" fn RestartMorote(handle: MSIHANDLE) -> u32 {
    run(handle, "RestartMorote", |session| {
        let data = action_data(session)?;
        let marked = RegistryStore
            .get(INSTALLER_KEY, RESTART_MARK)
            .map_err(|e| e.to_string())?
            == Some(Value::Dword(1));
        if !marked {
            return Ok(());
        }
        RegistryStore
            .delete(INSTALLER_KEY, RESTART_MARK)
            .map_err(|e| e.to_string())?;
        let sid = get(&data, "Sid")?;
        let Some(name) = autostart::task_name(sid) else {
            return Ok(());
        };
        // 起動し直せなくても、導入は成功にする（スタートメニューから起動できる）
        match autostart::run_task(&name) {
            Ok(true) => session.log(&format!("Morote を起動し直しました: {name}")),
            Ok(false) => session.log("自動起動のタスクがないので、Morote を起動し直しません"),
            Err(e) => session.log(&format!("Morote を起動し直せません: {e}")),
        }
        Ok(())
    })
}

/// 遅延: 動いている Morote を止める（ファイルを置き換える・消す前。research.md R-05）。
#[unsafe(no_mangle)]
pub extern "system" fn StopMorote(handle: MSIHANDLE) -> u32 {
    run(handle, "StopMorote", |session| {
        let data = action_data(session)?;
        let folder = get(&data, "Folder")?;
        let stopped = crate::stop::stop(Path::new(folder), &|text| session.log(text));
        if stopped && yes(&data, "Record")? {
            RegistryStore
                .set(INSTALLER_KEY, RESTART_MARK, &Value::Dword(1))
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

/// 遅延: 独自レイアウトを導入前に戻す（更新のための削除では動かさない。Package.wxs の条件）。
#[unsafe(no_mangle)]
pub extern "system" fn LayoutUninstall(handle: MSIHANDLE) -> u32 {
    run(handle, "LayoutUninstall", |session| {
        let data = action_data(session)?;
        let changed = layout_install::uninstall_unchecked().map_err(|e| e.to_string())?;
        session.log(if changed {
            "独自レイアウトを導入前に戻しました"
        } else {
            "独自レイアウトは導入されていませんでした"
        });
        if changed && yes(&data, "Silent")? {
            mark_reboot(session)?;
        }
        Ok(())
    })
}

/// 遅延: `\Morote\` のタスクをすべて消す（更新のための削除では動かさない）。
#[unsafe(no_mangle)]
pub extern "system" fn TaskUnregister(handle: MSIHANDLE) -> u32 {
    run(handle, "TaskUnregister", |session| {
        // 消せなくても削除は続ける（タスクは Morote のファイルがなければ起動に失敗するだけ）
        match autostart::unregister_all() {
            Ok(names) => session.log(&format!("自動起動のタスクを消しました: {names:?}")),
            Err(e) => session.log(&format!("自動起動のタスクを消せません: {e}")),
        }
        Ok(())
    })
}

/// 遅延（テスト用）: 必ず失敗する。プロパティ `MOROTE_TEST_FAIL=1` のときだけ、導入の最後に動かし、
/// それまでの変更が巻き戻ることを確かめる（research.md R-10、SC-005）。
#[unsafe(no_mangle)]
pub extern "system" fn FailForTest(handle: MSIHANDLE) -> u32 {
    run(handle, "FailForTest", |_| {
        Err("テストのために失敗させました（MOROTE_TEST_FAIL=1）".into())
    })
}
