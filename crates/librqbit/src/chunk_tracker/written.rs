//! BoltTorrent: the blocks that are on the disk of pieces that are not here yet. rqbit kept a bit for every
//! block of a torrent for as long as it ran: 8 MB for each terabyte, all of them ones once it seeds. A piece
//! that is here has all of its blocks and one that nobody began has none, so only those in between are kept.

use std::collections::HashMap;

use librqbit_core::lengths::ValidPieceIndex;

use crate::type_aliases::BF;

use super::ChunkMarkingResult;

/// Never of a piece that is here.
#[derive(Default)]
pub(super) struct Written(HashMap<ValidPieceIndex, BF>);

impl Written {
    pub(super) fn has(&self, piece: ValidPieceIndex, block: usize) -> bool {
        self.0.get(&piece).is_some_and(|b| b.get(block).is_some_and(|b| *b))
    }

    pub(super) fn any(&self, piece: ValidPieceIndex) -> bool {
        self.0.contains_key(&piece)
    }

    /// One block more of a piece of so many. The piece is `Completed` once, and stays here whole until its hash
    /// was looked at.
    pub(super) fn add(&mut self, piece: ValidPieceIndex, block: usize, of: usize) -> ChunkMarkingResult {
        let blocks = self
            .0
            .entry(piece)
            .or_insert_with(|| BF::from_boxed_slice(vec![0; of.div_ceil(8)].into_boxed_slice()));
        if blocks[..of].all() {
            return ChunkMarkingResult::PreviouslyCompleted;
        }
        blocks.set(block, true);
        if blocks[..of].all() {
            return ChunkMarkingResult::Completed;
        }
        ChunkMarkingResult::NotCompleted
    }

    /// The piece is here now, or all of it is wanted again.
    pub(super) fn forget(&mut self, piece: ValidPieceIndex) {
        self.0.remove(&piece);
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
