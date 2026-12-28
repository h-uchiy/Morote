//! Morote の判定エンジン。
//!
//! 同時打鍵の判定、配列表、送るキーイベントへの符号化、設定の解析を行う。
//! OS・ドライバ・ファイル I/O・実時間の時計に依存しない（憲章 原則 II）。
//! 時刻はすべて呼び出し側から渡す。

pub mod chord;
pub mod config;
pub mod encoding;
pub mod injected;
pub mod jis;
pub mod judge;
pub mod key;
pub mod layout;
pub mod session;
pub mod trace;
pub mod version;
