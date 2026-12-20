//! 送った押下の記録と一括解放（data-model.md §8 `Session.injected_down`、FR-024、FR-025、憲章 原則 I）。
//!
//! 送った押下のうち、解放をまだ送っていないキーを覚えておき、素通しに移るときや終了のときに、それらの解放をすべて作る。
//! 固定の大きさで持ち、キー処理の経路でメモリを確保しない（憲章 原則 V）。

use crate::encoding::RawStroke;
use crate::key::{KeyAction, PhysicalKey};

/// 覚えておくキーの最大数。同時に押下中になるキーの数より十分に多い。
const CAPACITY: usize = 32;

/// 送ったまま解放していないキーの集合（data-model.md §8 `Session.injected_down`）。
#[derive(Clone)]
pub struct Injected {
    keys: [Option<PhysicalKey>; CAPACITY],
}

impl Default for Injected {
    fn default() -> Self {
        Self {
            keys: [None; CAPACITY],
        }
    }
}

/// どのキーかを出さない（FR-026）。
impl std::fmt::Debug for Injected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Injected")
            .field("count", &self.count())
            .finish()
    }
}

impl Injected {
    /// 送るストロークを 1 つ記録する。
    pub fn record(&mut self, stroke: &RawStroke) {
        match stroke.action {
            KeyAction::Press => {
                if self.keys.contains(&Some(stroke.key)) {
                    return; // リピート
                }
                if let Some(slot) = self.keys.iter_mut().find(|k| k.is_none()) {
                    *slot = Some(stroke.key);
                }
            }
            KeyAction::Release => {
                if let Some(slot) = self.keys.iter_mut().find(|k| **k == Some(stroke.key)) {
                    *slot = None;
                }
            }
        }
    }

    /// 送るストロークをまとめて記録する。
    pub fn record_all(&mut self, strokes: &[RawStroke]) {
        for stroke in strokes {
            self.record(stroke);
        }
    }

    /// 送ったまま解放していないキーの数。
    pub fn count(&self) -> usize {
        self.keys.iter().flatten().count()
    }

    /// 記録中のキーの解放をすべて `out` に追加し、記録を空にする。
    pub fn release_all(&mut self, out: &mut Vec<RawStroke>) {
        for slot in &mut self.keys {
            if let Some(key) = slot.take() {
                out.push(RawStroke::release(key));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> PhysicalKey {
        PhysicalKey::from_name(name).unwrap()
    }

    #[test]
    /// 押下を記録し、解放で消す。リピートは 1 つとして数える。
    fn records_presses_until_released() {
        let mut i = Injected::default();
        i.record(&RawStroke::press(key("LeftCtrl")));
        i.record(&RawStroke::press(key("C01")));
        i.record(&RawStroke::press(key("C01")));
        assert_eq!(i.count(), 2);
        i.record(&RawStroke::release(key("C01")));
        assert_eq!(i.count(), 1);
        // 押下を送っていないキーの解放は何もしない
        i.record(&RawStroke::release(key("Esc")));
        assert_eq!(i.count(), 1);
    }

    #[test]
    /// 一括解放で、記録中のキーの解放がすべて作られ、記録が空になる。
    fn release_all_releases_every_recorded_key() {
        let mut i = Injected::default();
        i.record_all(&[
            RawStroke::press(key("LeftCtrl")),
            RawStroke::press(key("RightCtrl")),
            RawStroke::press(key("C01")),
        ]);
        let mut out = Vec::new();
        i.release_all(&mut out);
        out.sort_by_key(|s| s.key);
        let mut expected = vec![
            RawStroke::release(key("LeftCtrl")),
            RawStroke::release(key("RightCtrl")),
            RawStroke::release(key("C01")),
        ];
        expected.sort_by_key(|s| s.key);
        assert_eq!(out, expected);
        assert_eq!(i.count(), 0);
        let mut again = Vec::new();
        i.release_all(&mut again);
        assert!(again.is_empty());
    }

    #[test]
    /// 押下と解放が対になっていれば、何も残らない（仮想修飾キーなど）。
    fn paired_strokes_leave_nothing() {
        let mut i = Injected::default();
        let k = key("C02");
        i.record_all(&[RawStroke::press(k), RawStroke::release(k)]);
        assert_eq!(i.count(), 0);
    }
}
