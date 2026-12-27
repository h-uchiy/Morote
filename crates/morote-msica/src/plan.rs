//! 即時のカスタムアクション `PrepareData` が、遅延のカスタムアクションに渡す値を決める（plan.md の表）。
//!
//! 遅延のカスタムアクションの `CustomActionData` は、そのアクションの名前のプロパティに入れる。
//! どのアクションを動かすか（新しく導入・更新・削除）は、Package.wxs の条件で決める。

use std::path::{Path, PathBuf};

use crate::data;

/// `PrepareData` が MSI のプロパティとレジストリから調べたこと。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// 導入した利用者の SID（`UserSID`）
    pub user_sid: String,
    /// 画面の水準（`UILevel`）
    pub ui_level: String,
    /// 導入先のフォルダ（`INSTALLFOLDER`。`\` で終わる）
    pub install_folder: PathBuf,
    /// 導入の前に、本ソフトのレイアウトが導入されていたか（巻き戻しで外すかの判断。research.md R-03）
    pub layout_was_installed: bool,
    /// 削除（`REMOVE=ALL`）で、更新のための古い版の削除（`UPGRADINGPRODUCTCODE`）ではない
    pub full_uninstall: bool,
}

/// 画面なし（`/qn`）か、終わりの画面のない簡易な画面（`/qb`、`/passive`）か。
/// このときは、サインアウトが要ることを終了コード 3010 で知らせる（research.md R-07）。読めない値も画面なしとみなす。
pub fn is_silent(ui_level: &str) -> bool {
    ui_level
        .trim()
        .parse::<u32>()
        .map_or(true, |level| level < 4)
}

/// レイアウト DLL のファイル名（`morote::layout_install::DLL_NAME` と同じ）。
pub const LAYOUT_DLL: &str = "kbdmorote.dll";
/// アイコン版の実行ファイルの名前。
pub const TRAY_EXE: &str = "morotew.exe";

fn flag(value: bool) -> &'static str {
    if value { "1" } else { "0" }
}

/// 遅延のカスタムアクションの名前と、その `CustomActionData`。
pub fn action_data(facts: &Facts) -> Vec<(&'static str, String)> {
    let silent = flag(is_silent(&facts.ui_level));
    let folder = facts.install_folder.to_string_lossy();
    let sid = facts.user_sid.as_str();
    vec![
        // 止めたことを記録し、更新の後に起動し直す（削除のときは記録しない。research.md R-05）
        (
            "StopMorote",
            data::build(&[("Folder", &folder), ("Record", flag(!facts.full_uninstall))]),
        ),
        ("RestartMorote", data::build(&[("Sid", sid)])),
        (
            "LayoutInstall",
            data::build(&[
                ("Dll", &in_folder(&facts.install_folder, LAYOUT_DLL)),
                ("Silent", silent),
            ]),
        ),
        (
            "LayoutInstallRollback",
            data::build(&[("WasInstalled", flag(facts.layout_was_installed))]),
        ),
        (
            "TaskRegister",
            data::build(&[
                ("Sid", sid),
                ("Exe", &in_folder(&facts.install_folder, TRAY_EXE)),
            ]),
        ),
        ("TaskRegisterRollback", data::build(&[("Sid", sid)])),
        ("LayoutUninstall", data::build(&[("Silent", silent)])),
    ]
}

/// 導入先のフォルダのファイル。
fn in_folder(folder: &Path, name: &str) -> String {
    folder.join(name).to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            user_sid: "S-1-5-21-1-2-3-1001".into(),
            ui_level: "5".into(),
            install_folder: PathBuf::from(r"C:\Program Files\Morote\"),
            layout_was_installed: false,
            full_uninstall: false,
        }
    }

    fn data_of(facts: &Facts, action: &str) -> data::ActionData {
        let all = action_data(facts);
        let (_, text) = all
            .iter()
            .find(|(name, _)| *name == action)
            .unwrap_or_else(|| panic!("{action} がない"));
        data::parse(text).unwrap()
    }

    #[test]
    fn silent_levels() {
        // 2: 画面なし、3: 簡易、4: 縮小、5: すべて
        assert!(is_silent("2"));
        assert!(is_silent("3"));
        assert!(!is_silent("4"));
        assert!(!is_silent("5"));
        assert!(is_silent(""));
        assert!(is_silent("x"));
    }

    #[test]
    fn layout_install_gets_dll_in_install_folder_and_silence() {
        let d = data_of(&facts(), "LayoutInstall");
        assert_eq!(
            d.get("Dll").unwrap(),
            r"C:\Program Files\Morote\kbdmorote.dll"
        );
        assert_eq!(d.get("Silent").unwrap(), "0");
        let silent = Facts {
            ui_level: "2".into(),
            ..facts()
        };
        assert_eq!(
            data_of(&silent, "LayoutInstall").get("Silent").unwrap(),
            "1"
        );
        assert_eq!(
            data_of(&silent, "LayoutUninstall").get("Silent").unwrap(),
            "1"
        );
    }

    #[test]
    fn rollback_knows_whether_layout_was_installed() {
        assert_eq!(
            data_of(&facts(), "LayoutInstallRollback")
                .get("WasInstalled")
                .unwrap(),
            "0"
        );
        let before = Facts {
            layout_was_installed: true,
            ..facts()
        };
        assert_eq!(
            data_of(&before, "LayoutInstallRollback")
                .get("WasInstalled")
                .unwrap(),
            "1"
        );
    }

    #[test]
    fn task_actions_get_user_and_tray_exe() {
        let d = data_of(&facts(), "TaskRegister");
        assert_eq!(d.get("Sid").unwrap(), "S-1-5-21-1-2-3-1001");
        assert_eq!(
            d.get("Exe").unwrap(),
            r"C:\Program Files\Morote\morotew.exe"
        );
        assert_eq!(
            data_of(&facts(), "TaskRegisterRollback")
                .get("Sid")
                .unwrap(),
            "S-1-5-21-1-2-3-1001"
        );
    }

    #[cfg(windows)]
    #[test]
    fn names_match_morote() {
        assert_eq!(LAYOUT_DLL, morote::layout_install::DLL_NAME);
    }

    #[test]
    fn stop_gets_install_folder() {
        assert_eq!(
            data_of(&facts(), "StopMorote").get("Folder").unwrap(),
            r"C:\Program Files\Morote\"
        );
    }

    /// 導入・更新（古い版の削除を含む）では、止めたことを記録して後で起動し直す。削除では記録しない。
    #[test]
    fn stop_records_unless_full_uninstall() {
        assert_eq!(data_of(&facts(), "StopMorote").get("Record").unwrap(), "1");
        let removing = Facts {
            full_uninstall: true,
            ..facts()
        };
        assert_eq!(data_of(&removing, "StopMorote").get("Record").unwrap(), "0");
        assert_eq!(
            data_of(&facts(), "RestartMorote").get("Sid").unwrap(),
            "S-1-5-21-1-2-3-1001"
        );
    }
}
