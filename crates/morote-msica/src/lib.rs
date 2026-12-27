//! Morote のインストーラ（MSI）のカスタムアクション（specs/005-installer/plan.md の表）。
//!
//! 判断はすべて純粋な関数にし（このクレートの `data`、`morote` の `layout_install`・`autostart`）、
//! DLL の入口は MSI の API とのやりとりだけにする。

pub mod data;
