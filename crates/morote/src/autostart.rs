//! ログオン時の自動起動（specs/005-installer/research.md R-04）。
//!
//! タスク スケジューラに、導入した利用者のログオン時に `morotew.exe` を最上位の特権で起動するタスクを登録する。
//! docs/install.md の「タスク スケジューラに登録する」の手作業の手順と同じ内容のタスクになる。

use std::path::Path;

/// タスクを置くフォルダ。削除のときは、このフォルダのタスクをすべて消す。
pub const TASK_FOLDER: &str = r"\Morote\";

/// 利用者の SID を含むタスクの名前（`\Morote\Morote-<SID>`）。SID でない文字列は `None`。
pub fn task_name(sid: &str) -> Option<String> {
    is_sid(sid).then(|| format!("{TASK_FOLDER}Morote-{sid}"))
}

/// `S-1-…` の形（`S`、版、識別子の権限、副権限が数字で `-` 区切り）か。
fn is_sid(text: &str) -> bool {
    let mut parts = text.split('-');
    parts.next() == Some("S")
        && parts.clone().count() >= 3
        && parts.all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// XML の文字データ・属性値に入れられるようにする。
fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// タスクの XML。`schtasks.exe /Create /XML` に渡す（ファイルには UTF-16 で書く。宣言の `encoding` と揃える）。
/// SID でない文字列は `None`。
pub fn task_xml(sid: &str, exe: &Path) -> Option<String> {
    let uri = escape_xml(&task_name(sid)?);
    let command = escape_xml(&exe.to_string_lossy());
    Some(format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>Morote</Author>
    <Description>ログオン時に Morote（親指シフト）を起動する</Description>
    <URI>{uri}</URI>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{sid}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{command}</Command>
    </Exec>
  </Actions>
</Task>
"#
    ))
}

/// `schtasks /Query /FO CSV /NH` の出力から、`TASK_FOLDER` の直下のタスクの名前を取り出す（同じ名前は 1 つにする）。
pub fn tasks_in_folder(csv: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in csv.lines() {
        // 最初の欄（"…" で囲まれている。タスクの名前に " は入らない）
        let Some(name) = line
            .strip_prefix('"')
            .and_then(|rest| rest.split_once('"'))
            .map(|(name, _)| name)
        else {
            continue;
        };
        let Some(leaf) = name.strip_prefix(TASK_FOLDER) else {
            continue;
        };
        if !leaf.is_empty() && !leaf.contains('\\') && !names.iter().any(|n| n == name) {
            names.push(name.to_owned());
        }
    }
    names
}

#[cfg(windows)]
pub use windows_impl::{register, run_task, unregister, unregister_all};

#[cfg(windows)]
mod windows_impl {
    use std::io;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{task_name, task_xml};

    /// コンソールの窓を出さない（`CREATE_NO_WINDOW`）。
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// System32 の `schtasks.exe`（検索の順に左右されないよう、場所を決めて呼ぶ）。
    fn schtasks() -> PathBuf {
        crate::layout_install::system_dll_path().with_file_name("schtasks.exe")
    }

    fn run(args: &[&std::ffi::OsStr]) -> io::Result<()> {
        let output = Command::new(schtasks())
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if output.status.success() {
            return Ok(());
        }
        // schtasks の出力は OEM のコードページだが、ログのためには読めるところだけで足りる
        let detail = String::from_utf8_lossy(&output.stderr);
        Err(io::Error::other(format!(
            "schtasks が失敗しました（{}）: {}",
            output.status,
            detail.trim()
        )))
    }

    fn invalid_sid(sid: &str) -> io::Error {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("SID ではありません: {sid}"),
        )
    }

    /// 利用者 `sid` のログオン時に `exe` を起動するタスクを登録する（あれば置き換える）。管理者かシステムの権限で呼ぶ。
    pub fn register(sid: &str, exe: &Path) -> io::Result<()> {
        let name = task_name(sid).ok_or_else(|| invalid_sid(sid))?;
        let xml = task_xml(sid, exe).ok_or_else(|| invalid_sid(sid))?;
        // schtasks の /XML は UTF-16（BOM 付き）のファイルを読む
        let file = std::env::temp_dir().join(format!("morote-task-{}.xml", std::process::id()));
        let bytes: Vec<u8> = std::iter::once(0xFEFF)
            .chain(xml.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        std::fs::write(&file, bytes)?;
        let result = run(&[
            "/Create".as_ref(),
            "/TN".as_ref(),
            name.as_ref(),
            "/XML".as_ref(),
            file.as_os_str(),
            "/F".as_ref(),
        ]);
        let _ = std::fs::remove_file(&file);
        result
    }

    /// タスク `name` を今すぐ動かす（利用者がサインインしていれば、その利用者のセッションで起動する）。タスクがなければ `false`。
    pub fn run_task(name: &str) -> io::Result<bool> {
        if run(&["/Query".as_ref(), "/TN".as_ref(), name.as_ref()]).is_err() {
            return Ok(false);
        }
        run(&["/Run".as_ref(), "/TN".as_ref(), name.as_ref()])?;
        Ok(true)
    }

    /// `TASK_FOLDER` の直下のタスクをすべて消す（削除のとき。ほかの利用者のものも）。消したタスクの名前を返す。
    pub fn unregister_all() -> io::Result<Vec<String>> {
        let output = Command::new(schtasks())
            .args(["/Query", "/FO", "CSV", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if !output.status.success() {
            return Err(io::Error::other(format!(
                "schtasks /Query が失敗しました（{}）",
                output.status
            )));
        }
        let names = super::tasks_in_folder(&String::from_utf8_lossy(&output.stdout));
        for name in &names {
            unregister(name)?;
        }
        Ok(names)
    }

    /// 名前 `name`（`\Morote\…`）のタスクを消す。なければ何もしない。
    pub fn unregister(name: &str) -> io::Result<()> {
        if run(&["/Query".as_ref(), "/TN".as_ref(), name.as_ref()]).is_err() {
            return Ok(());
        }
        run(&[
            "/Delete".as_ref(),
            "/TN".as_ref(),
            name.as_ref(),
            "/F".as_ref(),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-5-21-1004336348-1177238915-682003330-1001";

    fn xml() -> String {
        task_xml(SID, Path::new(r"C:\Program Files\Morote\morotew.exe")).unwrap()
    }

    /// 要素 `tag` の中身（最初のもの）。
    fn element<'a>(xml: &'a str, tag: &str) -> &'a str {
        let open = format!("<{tag}>");
        let start = xml.find(&open).unwrap_or_else(|| panic!("{tag} がない")) + open.len();
        let name = tag.split(' ').next().unwrap();
        let end = start + xml[start..].find(&format!("</{name}>")).unwrap();
        &xml[start..end]
    }

    /// 削除のときは、`\Morote\` の直下のタスクをすべて消す（ほかの利用者のものも）。ほかのフォルダのものは消さない。
    #[test]
    fn finds_tasks_in_morote_folder() {
        let csv = "\"\\Morote\\Morote-S-1-5-21-1-1001\",\"2027/01/01 0:00:00\",\"準備完了\"\r\n\
                   \"\\Morote\\Morote-S-1-5-21-1-1002\",\"N/A\",\"Ready\"\r\n\
                   \"\\Morote\\Morote-S-1-5-21-1-1002\",\"N/A\",\"Ready\"\r\n\
                   \"\\Microsoft\\Windows\\Morote\\x\",\"N/A\",\"Ready\"\r\n\
                   \"\\Morote\\Sub\\y\",\"N/A\",\"Ready\"\r\n\
                   \"\\MoroteX\",\"N/A\",\"Ready\"\r\n\
                   \r\n\
                   \"\\Morote\\手で登録\",\"N/A\",\"Ready\"";
        assert_eq!(
            tasks_in_folder(csv),
            vec![
                r"\Morote\Morote-S-1-5-21-1-1001",
                r"\Morote\Morote-S-1-5-21-1-1002",
                r"\Morote\手で登録",
            ]
        );
        assert!(tasks_in_folder("").is_empty());
    }

    #[test]
    fn task_name_contains_sid() {
        assert_eq!(task_name(SID).unwrap(), format!(r"\Morote\Morote-{SID}"));
        assert!(task_name(SID).unwrap().starts_with(TASK_FOLDER));
    }

    /// SID の形でないもの（XML やコマンドラインを壊しうるもの）は受け付けない。
    #[test]
    fn rejects_non_sid() {
        for bad in [
            "",
            "S-1",
            "s-1-5-21",
            "S-1-5-21-1&<",
            "S-1-5-21 1",
            r"S-1-5-21\x",
            "1-5-21",
        ] {
            assert!(task_name(bad).is_none(), "{bad}");
            assert!(task_xml(bad, Path::new("a.exe")).is_none(), "{bad}");
        }
    }

    /// 導入した利用者として、パスワードを保存せず、最上位の特権で動かす。
    #[test]
    fn runs_as_installing_user_with_highest_privileges() {
        let xml = xml();
        let principal = element(&xml, "Principal id=\"Author\"").to_owned();
        assert_eq!(element(&principal, "UserId"), SID);
        assert_eq!(element(&principal, "LogonType"), "InteractiveToken");
        assert_eq!(element(&principal, "RunLevel"), "HighestAvailable");
    }

    /// その利用者のログオン時に起動する。
    #[test]
    fn triggers_at_logon_of_that_user() {
        let xml = xml();
        let trigger = element(&xml, "LogonTrigger");
        assert_eq!(element(trigger, "UserId"), SID);
        assert_eq!(element(trigger, "Enabled"), "true");
    }

    /// 電池で動いているときも起動し、止めず、時間の上限で止めない。優先度は「通常」（既定の 7 は「通常以下」）。
    #[test]
    fn has_no_power_conditions_or_time_limit() {
        let xml = xml();
        let settings = element(&xml, "Settings");
        assert_eq!(element(settings, "DisallowStartIfOnBatteries"), "false");
        assert_eq!(element(settings, "StopIfGoingOnBatteries"), "false");
        assert_eq!(element(settings, "ExecutionTimeLimit"), "PT0S");
        assert_eq!(element(settings, "Priority"), "4");
        assert_eq!(element(settings, "Enabled"), "true");
    }

    #[test]
    fn executes_given_path() {
        assert_eq!(
            element(&xml(), "Command"),
            r"C:\Program Files\Morote\morotew.exe"
        );
        assert!(xml().starts_with("<?xml version=\"1.0\" encoding=\"UTF-16\"?>"));
    }

    /// パスの XML の特別な文字はエスケープする。
    #[test]
    fn escapes_path() {
        let xml = task_xml(SID, Path::new(r"C:\A&B <C>\'q'\morotew.exe")).unwrap();
        assert_eq!(
            element(&xml, "Command"),
            r"C:\A&amp;B &lt;C&gt;\&apos;q&apos;\morotew.exe"
        );
    }
}
