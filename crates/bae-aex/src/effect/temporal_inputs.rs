//! Keep unchanged temporal inputs in the runner's existing slots. Never
//! crop motion analysis or combine different times by rounding a timestamp.
//! Only the byte regions needing conversion are submitted for GPU readback.

use super::*;
use crate::input_reuse::{InputKey, LastInput};
use std::ops::Range;

const SLOTS: usize = 16;

pub(super) struct Transfers {
    reuse: bool,
    previous: Vec<(InputKey, u64)>,
    next: Vec<(InputKey, u64)>,
    first: Option<Range<usize>>,
    rest: Vec<Range<usize>>,
    hits: usize,
    gap: bool,
    slide: bool,
    moves: Vec<(Range<usize>, Range<usize>)>,
}

impl Transfers {
    pub(super) fn new(last: &mut LastInput, reuse: bool, layout: &FrameLayout, kept: bool) -> Self {
        let previous = std::mem::take(&mut last.history);
        let first = if reuse {
            (!kept).then(|| layout.input.clone())
        } else {
            let start = if kept { layout.input.end } else { 0 };
            Some(start..layout.output.start)
        };
        Self {
            reuse,
            previous,
            next: Vec::new(),
            first,
            rest: Vec::new(),
            hits: 0,
            gap: false,
            slide: false,
            moves: Vec::new(),
        }
    }

    pub(super) fn enable_slide(&mut self) {
        self.slide = self.reuse;
    }

    pub(super) fn moved_bytes(&self) -> usize {
        self.moves.iter().map(|(source, _)| source.len()).sum()
    }

    // Only staged frames: the plug-in is idle, and the GPU never accesses
    // this mapping. Send all moves in one direction in destination order,
    // like memmove. A change of direction falls back to a fresh GPU read.
    pub(super) fn slide_inputs(&self, memory: FrameMemory) {
        self.apply(|from, to| {
            assert!(from.end <= memory.len && to.end <= memory.len);
            assert!(from.end <= to.start || to.end <= from.start);
            assert_eq!(from.len(), to.len());
            // SAFETY: the previous and current keys refer to this live,
            // exclusive mapping. Each pair spans two disjoint whole worlds.
            unsafe {
                let bytes = std::slice::from_raw_parts(memory.ptr.add(from.start), from.len());
                crate::gpu_frame::copy_parallel(memory.ptr.add(to.start), bytes);
            }
        });
    }

    fn apply(&self, mut copy: impl FnMut(&Range<usize>, &Range<usize>)) {
        if self
            .moves
            .first()
            .is_some_and(|(src, dst)| src.start < dst.start)
        {
            for (src, dst) in self.moves.iter().rev() {
                copy(src, dst);
            }
        } else {
            for (src, dst) in &self.moves {
                copy(src, dst);
            }
        }
    }

    fn changed(&mut self, r: Range<usize>) {
        if r.is_empty() {
            return;
        }
        let gap = std::mem::take(&mut self.gap);
        let Some(last) = self.rest.last_mut().or(self.first.as_mut()) else {
            self.first = Some(r);
            return;
        };
        // Merge adjacent dirty inputs across the page padding but never
        // copy through a retained input. A retained region may contain
        // bytes that were not generated during this submission.
        if !gap && r.start >= last.end {
            last.end = r.end;
        } else {
            self.rest.push(r);
        }
    }

    pub(super) fn writes(&self) -> impl Iterator<Item = &Range<usize>> {
        self.first.iter().chain(self.rest.iter())
    }

    pub(super) fn bytes(&self) -> usize {
        self.writes().map(|r| r.len()).sum()
    }

    pub(super) fn hits(&self) -> usize {
        self.hits
    }

    pub(super) fn skip(
        &mut self,
        memory: FrameMemory,
        runner: u32,
        depth: Depth,
        r: &Range<usize>,
        image: &GpuImage,
        conversion: ([u32; 2], bool),
    ) -> bool {
        if !self.reuse {
            return false;
        }
        let (size, hidden) = conversion;
        let key = image
            .content_key()
            .filter(|_| {
                size == image.texel_size()
                    && !size.contains(&0)
                    && r.end <= memory.len
                    && r.len() == depth.world_bytes(size[0], size[1])
            })
            .map(|content| InputKey {
                content,
                runner,
                memory: memory.id,
                at: (r.start, r.end),
                depth,
                size,
                texels: size,
                alpha: image.alpha,
                hidden,
                from: [0, 0],
            });
        self.plan(key, r)
    }

    fn plan(&mut self, key: Option<InputKey>, r: &Range<usize>) -> bool {
        if let Some(key) = key
            && self.next.len() < SLOTS
        {
            self.next.push((key, 0));
            if self.previous.iter().any(|(old, _)| *old == key) {
                self.gap = true;
                self.hits += 1;
                return true;
            }
            // Adjacent time windows can have several of the same worlds at
            // different offsets. Match every other property including the
            // runner, buffer generation and conversion, without retiming.
            if self.slide
                && key.at == (r.start, r.end)
                && self.moves.last().is_none_or(|(_, to)| to.end <= r.start)
                && let Some((old, _)) = self.previous.iter().find(|(old, _)| {
                    let (a, b) = old.at;
                    b.checked_sub(a) == Some(r.len())
                        && (b <= r.start || r.end <= a)
                        && (InputKey { at: key.at, ..*old }) == key
                        && self
                            .moves
                            .first()
                            .is_none_or(|(from, to)| (from.start < to.start) == (a < r.start))
                })
            {
                self.moves.push((old.at.0..old.at.1, r.clone()));
                self.gap = true;
                return true;
            }
        }
        self.changed(r.clone());
        false
    }

    pub(super) fn sample_inputs(&mut self, memory: FrameMemory) {
        for (key, value) in &mut self.next {
            *value = sample(memory, key);
        }
    }

    pub(super) fn finish(self, memory: FrameMemory, last: &mut LastInput) -> bool {
        if self
            .next
            .iter()
            .any(|(key, value)| sample(memory, key) != *value)
        {
            return false;
        }
        last.history = self.next;
        true
    }
}

fn sample(memory: FrameMemory, key: &InputKey) -> u64 {
    let [w, h] = key.size;
    // SAFETY: Only called from with_served_input after flush or after
    // the reply. skip checked the current mapping and the byte extent.
    unsafe {
        crate::input_reuse::sample(memory.ptr.add(key.at.0), key.depth.row_bytes(w), h as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> InputKey {
        InputKey {
            content: 5,
            runner: 7,
            memory: 8,
            at: (16384, 24576),
            depth: Depth::Sixteen,
            alpha: ImageAlpha::Premultiplied,
            size: [32, 32],
            texels: [32, 32],
            hidden: false,
            from: [0, 0],
        }
    }
    fn plan(kept: bool) -> Transfers {
        let mut last = LastInput::default();
        last.history.push((key(), 0));
        let layout = FrameLayout {
            input: 0..8192,
            others: std::iter::once(16384..24576).collect(),
            output: 32768..40960,
            len: 49152,
        };
        let t = Transfers::new(&mut last, true, &layout, kept);
        assert!(last.history.is_empty());
        t
    }
    #[test]
    fn changed_region_never_includes_unchanged_world() {
        let mut t = plan(false);
        assert!(t.plan(Some(key()), &(16384..24576)));
        assert!(!t.plan(None, &(32768..40960)));
        assert_eq!(
            t.writes().cloned().collect::<Vec<_>>(),
            [0..8192, 32768..40960]
        );
        assert_eq!(t.bytes(), 16384);
        let mut t = plan(true);
        assert!(t.plan(Some(key()), &(16384..24576)));
        assert_eq!(t.bytes(), 0);
    }
    #[test]
    fn adjacent_changes_are_copied_together() {
        let mut t = plan(false);
        assert!(!t.plan(None, &(16384..24576)));
        assert_eq!(t.bytes(), 24576);
        assert_eq!(t.writes().count(), 1);
    }

    #[test]
    fn moves_use_prior_pixels_in_both_directions() {
        for reverse in [false, true] {
            let mut t = plan(true);
            t.enable_slide();
            let slot = |i: usize| i * 4..i * 4 + 4;
            let k = |i: usize, v: u64| InputKey {
                at: (slot(i).start, slot(i).end),
                content: v,
                ..key()
            };
            t.previous = (1..=3).map(|i| (k(i, i as u64), 0)).collect();
            let mut pixels = [0u8, 1, 2, 3, 4];
            for i in 1..=3 {
                let source = if reverse { i - 1 } else { i + 1 };
                let moved = t.plan(Some(k(i, source as u64)), &slot(i));
                assert_eq!(moved, (1..=3).contains(&source));
            }
            assert_eq!(t.moved_bytes(), 8);
            t.apply(|from, to| pixels[to.start / 4] = pixels[from.start / 4]);
            assert_eq!(
                pixels,
                if reverse {
                    [0, 1, 1, 2, 4]
                } else {
                    [0, 2, 3, 3, 4]
                }
            );
        }
    }

    #[test]
    fn conflicting_or_changed_moves_require_a_conversion() {
        let mut t = plan(true);
        t.enable_slide();
        let second = InputKey {
            content: 6,
            at: (32768, 40960),
            ..key()
        };
        t.previous.push((second, 0));
        assert!(t.plan(
            Some(InputKey {
                at: key().at,
                ..second
            }),
            &(16384..24576)
        ));
        assert!(!t.plan(
            Some(InputKey {
                at: second.at,
                ..key()
            }),
            &(32768..40960)
        ));
        assert!(!t.plan(
            Some(InputKey {
                at: (49152, 57344),
                memory: 9,
                ..key()
            }),
            &(49152..57344)
        ));
        assert_eq!(t.moved_bytes(), 8192);
    }
    #[test]
    fn unproven_or_changed_sources_are_converted() {
        for k in [
            Some(InputKey {
                hidden: true,
                ..key()
            }),
            Some(InputKey {
                memory: 10,
                ..key()
            }),
            Some(InputKey {
                content: 6,
                ..key()
            }),
            Some(InputKey { runner: 8, ..key() }),
            Some(InputKey {
                depth: Depth::Eight,
                ..key()
            }),
            Some(InputKey {
                at: (32768, 40960),
                ..key()
            }),
            None,
        ] {
            assert!(!plan(true).plan(k, &(16384..24576)));
        }
    }
}
