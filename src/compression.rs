//! TernaryCompression: compress room tick history.
//!
//! Delta encoding (only store trit changes) and run-length encoding for
//! constant ternary values.

use crate::room_state::TernaryRoomState;
use crate::TernaryError;

/// A delta entry: which trit positions changed and to what value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaEntry {
    /// (position, new_trit_value)
    pub changes: Vec<(usize, i8)>,
}

impl DeltaEntry {
    fn new(changes: Vec<(usize, i8)>) -> Self {
        Self { changes }
    }

    /// Whether this delta has no changes.
    pub fn is_noop(&self) -> bool {
        self.changes.is_empty()
    }
}

/// An RLE run of identical room states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RleRun {
    /// The repeated state.
    pub state: TernaryRoomState,
    /// How many consecutive ticks this state repeats.
    pub count: usize,
}

/// Compressed room history using delta encoding.
#[derive(Debug, Clone)]
pub struct DeltaCompressed {
    /// The initial state at tick 0.
    pub initial: TernaryRoomState,
    /// Delta entries for each subsequent tick.
    pub deltas: Vec<DeltaEntry>,
}

/// Compressed room history using RLE.
#[derive(Debug, Clone)]
pub struct RleCompressed {
    /// Sequence of runs.
    pub runs: Vec<RleRun>,
}

/// Compression engine for ternary room state histories.
pub struct TernaryCompression;

/// Most states `rle_decode` will produce.
pub const MAX_DECODED: usize = 1_000_000;

impl TernaryCompression {
    /// Delta-encode a history of room states.
    /// Stores only the changes between consecutive ticks.
    pub fn delta_encode(history: &[TernaryRoomState]) -> Result<DeltaCompressed, TernaryError> {
        let Some(first) = history.first() else {
            return Err(TernaryError("the history is empty".into()));
        };
        if history.iter().any(|s| s.len() != first.len()) {
            return Err(TernaryError("the states differ in length".into()));
        }
        let deltas = history
            .windows(2)
            .map(|pair| {
                let changes = pair[1]
                    .trits()
                    .iter()
                    .zip(pair[0].trits())
                    .enumerate()
                    .filter(|(_, (new, old))| new != old)
                    .map(|(pos, (new, _))| (pos, *new))
                    .collect();
                DeltaEntry::new(changes)
            })
            .collect();
        Ok(DeltaCompressed {
            initial: first.clone(),
            deltas,
        })
    }

    /// Decompress delta-encoded history back to original ticks.
    pub fn delta_decode(
        compressed: &DeltaCompressed,
    ) -> Result<Vec<TernaryRoomState>, TernaryError> {
        let mut current = compressed.initial.clone();
        let mut result = vec![current.clone()];
        for delta in &compressed.deltas {
            let mut trits = current.trits().to_vec();
            for &(pos, value) in &delta.changes {
                *trits
                    .get_mut(pos)
                    .ok_or_else(|| TernaryError(format!("no trit at position {pos}")))? = value;
            }
            current = TernaryRoomState::new(trits)?;
            result.push(current.clone());
        }
        Ok(result)
    }

    /// RLE-encode a history of room states.
    /// Consecutive identical states are compressed into (state, count) pairs.
    pub fn rle_encode(history: &[TernaryRoomState]) -> RleCompressed {
        let mut runs: Vec<RleRun> = Vec::new();

        for state in history {
            if let Some(last) = runs.last_mut() {
                if last.state == *state {
                    last.count += 1;
                    continue;
                }
            }
            runs.push(RleRun {
                state: state.clone(),
                count: 1,
            });
        }

        RleCompressed { runs }
    }

    /// Decompress RLE-encoded history back to original ticks.
    pub fn rle_decode(compressed: &RleCompressed) -> Result<Vec<TernaryRoomState>, TernaryError> {
        let total = compressed
            .runs
            .iter()
            .try_fold(0usize, |sum, run| sum.checked_add(run.count))
            .filter(|&n| n <= MAX_DECODED)
            .ok_or_else(|| TernaryError(format!("more than {MAX_DECODED} states")))?;
        let mut result = Vec::with_capacity(total);
        for run in &compressed.runs {
            result.extend(std::iter::repeat_n(run.state.clone(), run.count));
        }
        Ok(result)
    }

    /// Compress and decompress to verify lossless round-trip.
    pub fn roundtrip_check(history: &[TernaryRoomState]) -> bool {
        if let Ok(compressed) = Self::delta_encode(history) {
            let decompressed = Self::delta_decode(&compressed);
            decompressed.is_ok_and(|d| d == history)
        } else {
            history.is_empty()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_state(trits: Vec<i8>) -> TernaryRoomState {
        TernaryRoomState::new(trits).unwrap()
    }

    #[test]
    fn delta_encode_empty() {
        let result = TernaryCompression::delta_encode(&[]);
        assert!(result.is_err());
    }

    #[test]
    fn delta_encode_single() {
        let history = vec![make_state(vec![0, 1, -1])];
        let compressed = TernaryCompression::delta_encode(&history).unwrap();
        assert_eq!(compressed.deltas.len(), 0);
    }

    #[test]
    fn delta_round_trip() {
        let history = vec![
            make_state(vec![0, 1, -1]),
            make_state(vec![1, 1, -1]),
            make_state(vec![1, 0, -1]),
            make_state(vec![1, 0, 0]),
        ];
        let compressed = TernaryCompression::delta_encode(&history).unwrap();
        let decompressed = TernaryCompression::delta_decode(&compressed).unwrap();
        assert_eq!(decompressed, history);
    }

    #[test]
    fn delta_noop_when_unchanged() {
        let state = make_state(vec![0, 1, -1]);
        let history = vec![state.clone(), state.clone(), state.clone()];
        let compressed = TernaryCompression::delta_encode(&history).unwrap();
        assert!(compressed.deltas[0].is_noop());
        assert!(compressed.deltas[1].is_noop());
    }

    #[test]
    fn rle_constant_values() {
        let state = make_state(vec![1, 1, 1]);
        let history = vec![state.clone(); 10];
        let compressed = TernaryCompression::rle_encode(&history);
        assert_eq!(compressed.runs.len(), 1);
        assert_eq!(compressed.runs[0].count, 10);
    }

    #[test]
    fn rle_round_trip() {
        let history = vec![
            make_state(vec![0, 1]),
            make_state(vec![0, 1]),
            make_state(vec![1, 0]),
            make_state(vec![1, 0]),
            make_state(vec![1, 0]),
        ];
        let compressed = TernaryCompression::rle_encode(&history);
        let decompressed = TernaryCompression::rle_decode(&compressed).unwrap();
        assert_eq!(decompressed, history);
    }

    #[test]
    fn rle_empty() {
        let compressed = TernaryCompression::rle_encode(&[]);
        assert!(compressed.runs.is_empty());
        let decompressed = TernaryCompression::rle_decode(&compressed).unwrap();
        assert!(decompressed.is_empty());
    }

    #[test]
    fn roundtrip_check_passes() {
        let history = vec![
            make_state(vec![0, 0]),
            make_state(vec![1, 0]),
            make_state(vec![1, -1]),
        ];
        assert!(TernaryCompression::roundtrip_check(&history));
    }

    #[test]
    fn compress_1000_ticks() {
        // Simulate 1000 ticks with occasional changes
        let mut history = Vec::with_capacity(1000);
        let base = make_state(vec![0, 0, 0, 0]);
        for i in 0..1000 {
            if i % 100 == 0 && i > 0 {
                // Change every 100 ticks
                history.push(make_state(vec![1, 0, 0, 0]));
            } else {
                history.push(base.clone());
            }
        }
        let compressed = TernaryCompression::delta_encode(&history).unwrap();
        let decompressed = TernaryCompression::delta_decode(&compressed).unwrap();
        assert_eq!(decompressed.len(), 1000);
        assert_eq!(decompressed, history);
    }
}
