//! `cargo xtask build-kbd`: レイアウト DLL をビルドする（tasks.md T033、research.md R-04）。
//!
//! `cc` クレートで MSVC と Windows SDK を見つけ、x64 の kbdkasane.dll を target/kbd/ に作る。
//! 先に gen-kbd と同じ生成を行うので、データ表は常に配列表と一致する。

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

const TARGET: &str = "x86_64-pc-windows-msvc";

/// MSVC のツールを、環境変数（INCLUDE、LIB、PATH）を整えた状態で動かす。
fn run(tool: &cc::Tool, program: &str, args: &[&str], dir: &Path) -> Result<()> {
    let mut command = if program == "cl.exe" {
        tool.to_command()
    } else {
        // cl.exe 用に整えた環境変数を、rc.exe・link.exe にも渡す
        let base = tool.to_command();
        let mut c = Command::new(program);
        for (key, value) in base.get_envs() {
            match value {
                Some(value) => c.env(key, value),
                None => c.env_remove(key),
            };
        }
        c
    };
    command.current_dir(dir).args(args);
    let status = command
        .status()
        .with_context(|| format!("{program} を起動できません"))?;
    if !status.success() {
        bail!("{program} が失敗しました（{status}）");
    }
    Ok(())
}

pub fn build(root: &Path) -> Result<()> {
    crate::generate(root)?;
    let cl = cc::windows_registry::find_tool(TARGET, "cl.exe").context(
        "MSVC（cl.exe）が見つかりません。Visual Studio の C++ のビルドツールを入れてください",
    )?;
    let kbd = root.join("kbd");
    let out = root.join("target").join("kbd");
    std::fs::create_dir_all(&out)?;
    let out_s = out
        .to_str()
        .context("出力先のパスが UTF-8 ではありません")?;
    let obj = format!("{out_s}\\kbdkasane.obj");
    let res = format!("{out_s}\\kbdkasane.res");
    let dll = format!("{out_s}\\kbdkasane.dll");

    // /Zl: 既定のライブラリを参照しない。/GS-: スタックの検査を入れない（CRT なしで動かすため）
    run(
        &cl,
        "cl.exe",
        &[
            "/nologo",
            "/utf-8",
            "/c",
            "/O1",
            "/GS-",
            "/Zl",
            "/W4",
            "/WX",
            &format!("/Fo{obj}"),
            "kbdkasane.c",
        ],
        &kbd,
    )?;
    run(
        &cl,
        "rc.exe",
        &["/nologo", "/fo", &res, "kbdkasane.rc"],
        &kbd,
    )?;
    // レイアウト DLL は、エントリーポイントも CRT も持たない、データだけの DLL にする（kbd.h のサンプルと同じ作り）
    run(
        &cl,
        "link.exe",
        &[
            "/nologo",
            "/DLL",
            "/NOENTRY",
            "/NODEFAULTLIB",
            "/MACHINE:X64",
            "/SUBSYSTEM:NATIVE",
            "/DEF:kbdkasane.def",
            "/MERGE:.edata=.data",
            "/MERGE:.rdata=.data",
            "/MERGE:.text=.data",
            "/MERGE:.bss=.data",
            "/SECTION:.data,re",
            "/IGNORE:4254",
            &format!("/OUT:{dll}"),
            &obj,
            &res,
        ],
        &kbd,
    )?;
    println!("ビルドしました: {dll}");
    Ok(())
}
