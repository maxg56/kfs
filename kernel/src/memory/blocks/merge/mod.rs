//! Giving free bytes back: merging free neighbours and trimming the region's end.

use super::header::Header;
use super::{Blocks, HEADER, Region};

impl<R: Region> Blocks<R> {
    /// Gives the region the free bytes at its end, if the last block is free: the block
    /// shrinks, or goes when the region takes all of it.
    pub fn trim(&mut self) {
        let len = self.region.bytes().len();
        let (mut off, mut last) = (0, None);
        while off < len {
            let header = self.read(off);
            last = Some((off, header));
            off += HEADER + header.size;
        }
        if let Some((off, Header { size, used: false })) = last {
            let total = HEADER + size;
            let cut = self.region.shrink(total);
            if cut < total {
                self.write(off, total - cut - HEADER, false);
            }
        }
    }

    /// Merges the free neighbours around the block at `freed`, walking from the start up to it.
    pub(super) fn coalesce(&mut self, freed: usize) {
        let len = self.region.bytes().len();
        let mut off = 0;
        while off <= freed {
            let Header { size, used } = self.read(off);
            let next = off + HEADER + size;
            let neighbour = if used || next >= len {
                None
            } else {
                Some(self.read(next))
            };
            match neighbour {
                Some(Header {
                    size: more,
                    used: false,
                }) => {
                    self.write(off, size + HEADER + more, false);
                }
                _ => off = next,
            }
        }
    }
}

#[cfg(test)]
mod tests;
