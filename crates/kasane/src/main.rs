//! Kasane の常駐部。Windows 専用。

#[cfg(windows)]
mod backend;
#[cfg(windows)]
mod interception;
#[cfg(windows)]
mod layout_install;

#[cfg(windows)]
fn main() {
    // 常駐部の本体は US1（tasks.md T034 以降）で作る。
    eprintln!("kasane: 常駐部はまだ実装されていません");
    std::process::exit(1);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("kasane は Windows 専用です");
    std::process::exit(1);
}
