use super::types::{AdrDspError, MAX_ALIGN_DELAY_SAMPLES, flush_denormal_f32};

pub struct LipSyncAlignDelay {
    buffer: Box<[f32; MAX_ALIGN_DELAY_SAMPLES]>,
    delay_samples: usize,
    write_index: usize,
}

impl LipSyncAlignDelay {
    pub fn new(initial_delay_samples: usize) -> Result<Self, AdrDspError> {
        if initial_delay_samples > MAX_ALIGN_DELAY_SAMPLES {
            return Err(AdrDspError::DelayOutOfRange {
                max: MAX_ALIGN_DELAY_SAMPLES,
            });
        }
        let boxed_slice = vec![0.0_f32; MAX_ALIGN_DELAY_SAMPLES].into_boxed_slice();
        let buffer: Box<[f32; MAX_ALIGN_DELAY_SAMPLES]> =
            boxed_slice
                .try_into()
                .map_err(|_| AdrDspError::DelayOutOfRange {
                    max: MAX_ALIGN_DELAY_SAMPLES,
                })?;

        Ok(Self {
            buffer,
            delay_samples: initial_delay_samples,
            write_index: 0,
        })
    }

    pub fn set_delay_samples(&mut self, delay_samples: usize) -> Result<(), AdrDspError> {
        if delay_samples > MAX_ALIGN_DELAY_SAMPLES {
            return Err(AdrDspError::DelayOutOfRange {
                max: MAX_ALIGN_DELAY_SAMPLES,
            });
        }
        self.delay_samples = delay_samples;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        let delay = self.delay_samples;
        let mut write_idx = self.write_index;
        let ring = &mut self.buffer[..];

        if delay == 0 {
            for sample in buffer.iter_mut() {
                let clean = flush_denormal_f32(*sample);
                ring[write_idx] = clean;
                *sample = clean;
                write_idx += 1;
                if write_idx >= MAX_ALIGN_DELAY_SAMPLES {
                    write_idx = 0;
                }
            }
            self.write_index = write_idx;
            return;
        }

        for sample in buffer.iter_mut() {
            let clean = flush_denormal_f32(*sample);
            let read_idx = if write_idx >= delay {
                write_idx - delay
            } else {
                write_idx + MAX_ALIGN_DELAY_SAMPLES - delay
            };
            let delayed = ring[read_idx];
            ring[write_idx] = clean;
            *sample = flush_denormal_f32(delayed);
            write_idx += 1;
            if write_idx >= MAX_ALIGN_DELAY_SAMPLES {
                write_idx = 0;
            }
        }
        self.write_index = write_idx;
    }
}
