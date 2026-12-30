use super::{PdcGraphError, StereoSlice, StereoSliceMut};

pub const DEFAULT_MAX_PDC_DELAY_SAMPLES: usize = 65_536;

#[derive(Debug, Clone)]
pub struct DelayLineF64 {
    buffer: Vec<f64>,
    ring_len: usize,
    write_pos: usize,
    delay_samples: usize,
    max_delay_samples: usize,
    max_block_size: usize,
}

impl DelayLineF64 {
    pub fn new(
        max_delay_samples: usize,
        max_block_size: usize,
        initial_delay_samples: usize,
    ) -> Result<Self, PdcGraphError> {
        if max_block_size == 0 {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size,
                actual: 0,
            });
        }
        if initial_delay_samples > max_delay_samples {
            return Err(PdcGraphError::DelayExceedsCapacity {
                requested: initial_delay_samples,
                max_delay_samples,
            });
        }
        let ring_len = max_delay_samples
            .checked_add(max_block_size)
            .ok_or(PdcGraphError::CapacityOverflow)?
            .max(1);
        Ok(Self {
            buffer: vec![0.0; ring_len],
            ring_len,
            write_pos: 0,
            delay_samples: initial_delay_samples,
            max_delay_samples,
            max_block_size,
        })
    }

    pub const fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub const fn max_delay_samples(&self) -> usize {
        self.max_delay_samples
    }

    pub const fn max_block_size(&self) -> usize {
        self.max_block_size
    }

    pub fn set_delay_samples(&mut self, delay_samples: usize) -> Result<(), PdcGraphError> {
        if delay_samples > self.max_delay_samples {
            return Err(PdcGraphError::DelayExceedsCapacity {
                requested: delay_samples,
                max_delay_samples: self.max_delay_samples,
            });
        }
        self.delay_samples = delay_samples;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), PdcGraphError> {
        let frames = input.len();
        if output.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: output.len(),
            });
        }
        if frames > self.max_block_size {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: self.max_block_size,
                actual: frames,
            });
        }
        if frames == 0 {
            return Ok(());
        }
        if self.delay_samples == 0 {
            output.copy_from_slice(input);
            return Ok(());
        }

        let ring_len = self.ring_len;
        let write_pos = self.write_pos;
        let first_write = (ring_len - write_pos).min(frames);
        let (buf_before_w, buf_from_w) = self.buffer.split_at_mut(write_pos);
        buf_from_w[..first_write].copy_from_slice(&input[..first_write]);
        let second_write = frames - first_write;
        if second_write > 0 {
            buf_before_w[..second_write].copy_from_slice(&input[first_write..frames]);
        }

        let read_pos = if write_pos >= self.delay_samples {
            write_pos - self.delay_samples
        } else {
            ring_len - (self.delay_samples - write_pos)
        };
        let first_read = (ring_len - read_pos).min(frames);
        output[..first_read].copy_from_slice(&self.buffer[read_pos..read_pos + first_read]);
        let second_read = frames - first_read;
        if second_read > 0 {
            output[first_read..frames].copy_from_slice(&self.buffer[..second_read]);
        }

        let next_write = write_pos + frames;
        self.write_pos = if next_write < ring_len {
            next_write
        } else {
            next_write - ring_len
        };
        Ok(())
    }

    pub fn process_in_place(&mut self, buf: &mut [f64]) -> Result<(), PdcGraphError> {
        let frames = buf.len();
        if frames > self.max_block_size {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: self.max_block_size,
                actual: frames,
            });
        }
        if frames == 0 || self.delay_samples == 0 {
            return Ok(());
        }

        let ring_len = self.ring_len;
        let write_pos = self.write_pos;
        let first_write = (ring_len - write_pos).min(frames);
        let (buf_before_w, buf_from_w) = self.buffer.split_at_mut(write_pos);
        buf_from_w[..first_write].copy_from_slice(&buf[..first_write]);
        let second_write = frames - first_write;
        if second_write > 0 {
            buf_before_w[..second_write].copy_from_slice(&buf[first_write..frames]);
        }

        let read_pos = if write_pos >= self.delay_samples {
            write_pos - self.delay_samples
        } else {
            ring_len - (self.delay_samples - write_pos)
        };
        let first_read = (ring_len - read_pos).min(frames);
        buf[..first_read].copy_from_slice(&self.buffer[read_pos..read_pos + first_read]);
        let second_read = frames - first_read;
        if second_read > 0 {
            buf[first_read..frames].copy_from_slice(&self.buffer[..second_read]);
        }

        let next_write = write_pos + frames;
        self.write_pos = if next_write < ring_len {
            next_write
        } else {
            next_write - ring_len
        };
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct StereoDelayLineF64 {
    left: DelayLineF64,
    right: DelayLineF64,
}

impl StereoDelayLineF64 {
    pub fn new(
        max_delay_samples: usize,
        max_block_size: usize,
        initial_delay_samples: usize,
    ) -> Result<Self, PdcGraphError> {
        let left = DelayLineF64::new(max_delay_samples, max_block_size, initial_delay_samples)?;
        let right = DelayLineF64::new(max_delay_samples, max_block_size, initial_delay_samples)?;
        Ok(Self { left, right })
    }

    pub const fn delay_samples(&self) -> usize {
        self.left.delay_samples()
    }

    pub const fn max_delay_samples(&self) -> usize {
        self.left.max_delay_samples()
    }

    pub fn set_delay_samples(&mut self, delay_samples: usize) -> Result<(), PdcGraphError> {
        self.left.set_delay_samples(delay_samples)?;
        self.right.set_delay_samples(delay_samples)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_block(
        &mut self,
        input: StereoSlice<'_>,
        output: StereoSliceMut<'_>,
    ) -> Result<(), PdcGraphError> {
        let frames = input.left.len();
        if input.right.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: input.right.len(),
            });
        }
        if output.left.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: output.left.len(),
            });
        }
        if output.right.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: output.right.len(),
            });
        }
        self.left.process_block(input.left, output.left)?;
        self.right.process_block(input.right, output.right)?;
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: StereoSliceMut<'_>) -> Result<(), PdcGraphError> {
        let frames = buffer.left.len();
        if buffer.right.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: buffer.right.len(),
            });
        }
        self.left.process_in_place(buffer.left)?;
        self.right.process_in_place(buffer.right)?;
        Ok(())
    }
}
