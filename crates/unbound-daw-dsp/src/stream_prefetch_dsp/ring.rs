use crate::smoother::DENORMAL_FLUSH_THRESHOLD;

#[must_use]
pub(crate) fn sanitize_rt_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_FLUSH_THRESHOLD as f32 {
        0.0
    } else {
        sample
    }
}

#[derive(Debug, Clone)]
pub struct PreallocatedStereoBlock {
    pub start_frame: u64,
    pub valid_frames: usize,
    left: Box<[f32]>,
    right: Box<[f32]>,
}

impl PreallocatedStereoBlock {
    #[must_use]
    pub fn new(capacity_frames: usize) -> Self {
        Self {
            start_frame: 0,
            valid_frames: 0,
            left: vec![0.0_f32; capacity_frames].into_boxed_slice(),
            right: vec![0.0_f32; capacity_frames].into_boxed_slice(),
        }
    }

    #[must_use]
    pub fn capacity_frames(&self) -> usize {
        self.left.len()
    }

    pub fn load_from_slices(
        &mut self,
        start_frame: u64,
        src_left: &[f32],
        src_right: &[f32],
    ) -> usize {
        let count = src_left.len().min(src_right.len()).min(self.left.len());
        self.start_frame = start_frame;
        self.valid_frames = count;
        for idx in 0..count {
            self.left[idx] = sanitize_rt_sample(src_left[idx]);
            self.right[idx] = sanitize_rt_sample(src_right[idx]);
        }
        for idx in count..self.left.len() {
            self.left[idx] = 0.0;
            self.right[idx] = 0.0;
        }
        count
    }

    #[must_use]
    pub fn sample_at(&self, frame_offset: usize) -> (f32, f32) {
        if frame_offset < self.valid_frames {
            (self.left[frame_offset], self.right[frame_offset])
        } else {
            (0.0, 0.0)
        }
    }

    #[must_use]
    pub fn contains_frame(&self, frame: u64) -> bool {
        if self.valid_frames == 0 {
            return false;
        }
        let end = self.start_frame.saturating_add(self.valid_frames as u64);
        frame >= self.start_frame && frame < end
    }
}

#[derive(Debug, Clone)]
pub struct PreallocatedBlockRing {
    slots: Box<[PreallocatedStereoBlock]>,
    head: usize,
    tail: usize,
    len: usize,
}

impl PreallocatedBlockRing {
    #[must_use]
    pub fn new(slot_count: usize, block_frames: usize) -> Self {
        let count = slot_count.max(1);
        let frames = block_frames.max(1);
        let mut vec = Vec::with_capacity(count);
        for _ in 0..count {
            vec.push(PreallocatedStereoBlock::new(frames));
        }
        Self {
            slots: vec.into_boxed_slice(),
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    #[must_use]
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[must_use]
    pub fn is_full(&self) -> bool {
        self.len == self.slots.len()
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    pub fn push_block(&mut self, start_frame: u64, left: &[f32], right: &[f32]) -> bool {
        if self.is_full() {
            return false;
        }
        self.slots[self.tail].load_from_slices(start_frame, left, right);
        self.tail = (self.tail + 1) % self.slots.len();
        self.len += 1;
        true
    }

    #[must_use]
    pub fn front(&self) -> Option<&PreallocatedStereoBlock> {
        if self.len == 0 {
            None
        } else {
            Some(&self.slots[self.head])
        }
    }

    pub fn pop_front(&mut self) -> bool {
        if self.len == 0 {
            return false;
        }
        self.head = (self.head + 1) % self.slots.len();
        self.len -= 1;
        true
    }
}

#[derive(Debug, Clone)]
pub struct PrerollBank {
    slots: Box<[PreallocatedStereoBlock]>,
    occupied: Box<[bool]>,
}

impl PrerollBank {
    #[must_use]
    pub fn new(slot_count: usize, block_frames: usize) -> Self {
        let count = slot_count.max(1);
        let frames = block_frames.max(1);
        let mut vec = Vec::with_capacity(count);
        for _ in 0..count {
            vec.push(PreallocatedStereoBlock::new(frames));
        }
        Self {
            slots: vec.into_boxed_slice(),
            occupied: vec![false; count].into_boxed_slice(),
        }
    }

    #[must_use]
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn register_preroll(
        &mut self,
        slot_index: usize,
        start_frame: u64,
        left: &[f32],
        right: &[f32],
    ) -> bool {
        if slot_index >= self.slots.len() {
            return false;
        }
        self.slots[slot_index].load_from_slices(start_frame, left, right);
        self.occupied[slot_index] = true;
        true
    }

    #[must_use]
    pub fn find_slot_for_frame(&self, frame: u64) -> Option<usize> {
        (0..self.slots.len())
            .find(|&idx| self.occupied[idx] && self.slots[idx].contains_frame(frame))
    }

    #[must_use]
    pub fn get_slot(&self, slot_index: usize) -> Option<&PreallocatedStereoBlock> {
        if slot_index < self.slots.len() && self.occupied[slot_index] {
            Some(&self.slots[slot_index])
        } else {
            None
        }
    }
}
