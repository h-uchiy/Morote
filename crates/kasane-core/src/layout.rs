//! 配列表（data-model.md §6）。読み込みと検証は tasks.md T028 で作る。

/// 面の番号（data-model.md §3）。配列表の `faces` の順で 0 から数える。
/// NICOLA では 0 = 通常面、1 = 左シフト面、2 = 右シフト面。面の数は型で固定しない（FR-016）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct FaceId(pub u8);
