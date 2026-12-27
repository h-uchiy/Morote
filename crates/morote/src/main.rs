//! `morote.exe`: Morote の CLI の入口。Windows 専用（contracts/cli.md）。
//!
//! 処理の本体はライブラリ（src/lib.rs）にあり、通知領域のアイコン版（src/bin/morotew.rs）と共有する。

#[cfg(windows)]
mod cli {
    use std::path::PathBuf;
    use std::process::ExitCode;

    use clap::{Parser, Subcommand};

    use morote::layout_install::{self, InstallError};
    use morote::logging;
    use morote::resident::{self, exit};

    /// NICOLA 配列の親指シフトを入力するための常駐部。
    #[derive(Parser, Debug)]
    #[command(name = "morote", version)]
    struct Cli {
        #[command(subcommand)]
        command: Option<Command>,
    }

    #[derive(Subcommand, Debug)]
    enum Command {
        /// 常駐部を起動し、変換を始める（引数なしでも同じ）
        Run {
            /// 設定ファイルの場所（検証用）
            #[arg(long)]
            config: Option<PathBuf>,
        },
        /// 独自レイアウトの導入・削除（管理者権限が必要）
        Layout {
            #[command(subcommand)]
            action: LayoutAction,
        },
    }

    #[derive(Subcommand, Debug)]
    enum LayoutAction {
        /// 独自レイアウトを導入する。再起動後に有効になる
        Install,
        /// 独自レイアウトを削除し、元のレイアウトに戻す。再起動後に元に戻る
        Uninstall,
    }

    fn install_error(e: &InstallError) -> ExitCode {
        eprintln!("morote: {e}");
        match e {
            InstallError::NotAdmin => ExitCode::from(exit::NOT_ADMIN),
            _ => ExitCode::from(exit::UNEXPECTED),
        }
    }

    pub fn main() -> ExitCode {
        // 引数の誤りは clap が終了コード 2 で終える
        let cli = Cli::parse();
        match cli.command {
            None => resident::run(None),
            Some(Command::Run { config }) => resident::run(config),
            Some(Command::Layout { action }) => {
                logging::init_command();
                layout(action)
            }
        }
    }

    /// `morote layout ...`。
    fn layout(action: LayoutAction) -> ExitCode {
        match action {
            LayoutAction::Install => match layout_install::install() {
                Ok(installed) if installed.changed => {
                    println!(
                        "導入しました（{}）。サインアウトしてサインインし直すか、Windows を再起動すると有効になります",
                        installed.path.display()
                    );
                    ExitCode::from(exit::OK)
                }
                Ok(installed) => {
                    println!(
                        "すでに導入済みです（{}）。何も変えていません",
                        installed.path.display()
                    );
                    ExitCode::from(exit::OK)
                }
                Err(e) => install_error(&e),
            },
            LayoutAction::Uninstall => match layout_install::uninstall() {
                Ok(true) => {
                    println!(
                        "削除しました。サインアウトしてサインインし直すか、Windows を再起動すると元のレイアウトに戻ります"
                    );
                    ExitCode::from(exit::OK)
                }
                Ok(false) => {
                    println!("独自レイアウトは導入されていません");
                    ExitCode::from(exit::OK)
                }
                Err(e) => install_error(&e),
            },
        }
    }
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    cli::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("morote は Windows 専用です");
    std::process::exit(1);
}
