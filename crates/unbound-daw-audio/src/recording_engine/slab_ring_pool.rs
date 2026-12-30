use rtrb::{Consumer, Producer, RingBuffer};

use super::RecordingEngineError;

pub const DEFAULT_CAPTURE_RING_FRAMES: usize = 262_144;
pub const DEFAULT_SLAB_BLOCK_FRAMES: usize = 4_096;
pub const DEFAULT_SLAB_COUNT: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CapturePoolStats {
    pub total_frames_written: u64,
    pub dropped_frames: u64,
    pub first_xrun_frame: Option<u64>,
    pub peak_l: f32,
    pub peak_r: f32,
}

#[derive(Debug, Clone)]
pub struct PreRollHandleRing {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    capacity: usize,
    write_pos: usize,
    filled: usize,
}

impl PreRollHandleRing {
    pub fn new(capacity_frames: usize) -> Result<Self, RecordingEngineError> {
        if capacity_frames == 0 {
            return Err(RecordingEngineError::InvalidCapacity {
                capacity: capacity_frames,
            });
        }
        Ok(Self {
            buf_l: vec![0.0_f32; capacity_frames],
            buf_r: vec![0.0_f32; capacity_frames],
            capacity: capacity_frames,
            write_pos: 0,
            filled: 0,
        })
    }

    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    #[must_use]
    pub const fn available_frames(&self) -> usize {
        self.filled
    }

    pub fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.write_pos = 0;
        self.filled = 0;
    }

    pub fn push_block(&mut self, left: &[f32], right: &[f32]) {
        let len = left.len().min(right.len());
        for i in 0..len {
            let l = if left[i].is_finite() { left[i] } else { 0.0 };
            let r = if right[i].is_finite() { right[i] } else { 0.0 };
            self.buf_l[self.write_pos] = l;
            self.buf_r[self.write_pos] = r;
            self.write_pos += 1;
            if self.write_pos == self.capacity {
                self.write_pos = 0;
            }
            if self.filled < self.capacity {
                self.filled += 1;
            }
        }
    }

    pub fn extract_latest_into(&self, out_l: &mut [f32], out_r: &mut [f32]) -> usize {
        let want = out_l.len().min(out_r.len()).min(self.filled);
        if want == 0 {
            return 0;
        }
        let start = (self.write_pos + self.capacity - want) % self.capacity;
        for i in 0..want {
            let idx = (start + i) % self.capacity;
            out_l[i] = self.buf_l[idx];
            out_r[i] = self.buf_r[idx];
        }
        want
    }
}

#[derive(Debug, Clone)]
pub struct StereoSlab {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub len: usize,
}

impl StereoSlab {
    #[must_use]
    pub fn with_capacity(block_frames: usize) -> Self {
        Self {
            left: vec![0.0_f32; block_frames],
            right: vec![0.0_f32; block_frames],
            len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[must_use]
    pub fn capacity(&self) -> usize {
        self.left.len()
    }
}

pub struct CapturePoolProducer {
    tx: Producer<(f32, f32)>,
    stats: CapturePoolStats,
}

impl CapturePoolProducer {
    #[must_use]
    pub const fn stats(&self) -> CapturePoolStats {
        self.stats
    }

    pub fn push_block(&mut self, left: &[f32], right: &[f32]) -> usize {
        let len = left.len().min(right.len());
        let mut written = 0;
        for i in 0..len {
            let l = if left[i].is_finite() { left[i] } else { 0.0 };
            let r = if right[i].is_finite() { right[i] } else { 0.0 };
            let abs_l = l.abs();
            let abs_r = r.abs();
            if abs_l > self.stats.peak_l {
                self.stats.peak_l = abs_l;
            }
            if abs_r > self.stats.peak_r {
                self.stats.peak_r = abs_r;
            }
            match self.tx.push((l, r)) {
                Ok(()) => {
                    written += 1;
                    self.stats.total_frames_written =
                        self.stats.total_frames_written.saturating_add(1);
                }
                Err(_) => {
                    if self.stats.first_xrun_frame.is_none() {
                        self.stats.first_xrun_frame = Some(self.stats.total_frames_written);
                    }
                    self.stats.dropped_frames = self.stats.dropped_frames.saturating_add(1);
                }
            }
        }
        written
    }
}

pub struct CapturePoolConsumer {
    rx: Consumer<(f32, f32)>,
    free_slabs: Vec<StereoSlab>,
    filled_slabs: Vec<StereoSlab>,
    block_frames: usize,
    total_drained_frames: u64,
}

impl CapturePoolConsumer {
    #[must_use]
    pub const fn total_drained_frames(&self) -> u64 {
        self.total_drained_frames
    }

    #[must_use]
    pub fn free_slab_count(&self) -> usize {
        self.free_slabs.len()
    }

    #[must_use]
    pub fn filled_slab_count(&self) -> usize {
        self.filled_slabs.len()
    }

    pub fn drain_into_slabs(&mut self) -> usize {
        let mut drained = 0;
        while !self.rx.is_empty() {
            let mut slab = match self.free_slabs.pop() {
                Some(s) => s,
                None => break,
            };
            slab.clear();
            while slab.len < self.block_frames {
                match self.rx.pop() {
                    Ok((l, r)) => {
                        let idx = slab.len;
                        slab.left[idx] = l;
                        slab.right[idx] = r;
                        slab.len += 1;
                        drained += 1;
                        self.total_drained_frames = self.total_drained_frames.saturating_add(1);
                    }
                    Err(_) => break,
                }
            }
            if slab.len > 0 {
                self.filled_slabs.push(slab);
            } else {
                self.free_slabs.push(slab);
                break;
            }
        }
        drained
    }

    pub fn pop_filled_slab(&mut self) -> Option<StereoSlab> {
        if self.filled_slabs.is_empty() {
            None
        } else {
            Some(self.filled_slabs.remove(0))
        }
    }

    pub fn recycle_slab(&mut self, mut slab: StereoSlab) {
        slab.clear();
        self.free_slabs.push(slab);
    }
}

pub struct PreallocatedCapturePool;

impl PreallocatedCapturePool {
    pub fn create(
        ring_capacity_frames: usize,
        slab_count: usize,
        slab_block_frames: usize,
    ) -> Result<(CapturePoolProducer, CapturePoolConsumer), RecordingEngineError> {
        if ring_capacity_frames == 0 {
            return Err(RecordingEngineError::InvalidCapacity {
                capacity: ring_capacity_frames,
            });
        }
        if slab_count == 0 {
            return Err(RecordingEngineError::InvalidCapacity {
                capacity: slab_count,
            });
        }
        if slab_block_frames == 0 {
            return Err(RecordingEngineError::InvalidCapacity {
                capacity: slab_block_frames,
            });
        }
        let (tx, rx) = RingBuffer::<(f32, f32)>::new(ring_capacity_frames);
        let mut free_slabs = Vec::with_capacity(slab_count);
        for _ in 0..slab_count {
            free_slabs.push(StereoSlab::with_capacity(slab_block_frames));
        }
        let filled_slabs = Vec::with_capacity(slab_count);
        Ok((
            CapturePoolProducer {
                tx,
                stats: CapturePoolStats::default(),
            },
            CapturePoolConsumer {
                rx,
                free_slabs,
                filled_slabs,
                block_frames: slab_block_frames,
                total_drained_frames: 0,
            },
        ))
    }

    pub fn create_default()
    -> Result<(CapturePoolProducer, CapturePoolConsumer), RecordingEngineError> {
        Self::create(
            DEFAULT_CAPTURE_RING_FRAMES,
            DEFAULT_SLAB_COUNT,
            DEFAULT_SLAB_BLOCK_FRAMES,
        )
    }
}
