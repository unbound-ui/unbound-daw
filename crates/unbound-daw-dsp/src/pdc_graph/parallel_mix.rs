use serde::{Deserialize, Serialize};

use crate::smoother::ParamSmoother;

use super::delay_line_f64::StereoDelayLineF64;
use super::{PdcGraphError, StereoSlice, StereoSliceMut};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParallelMixConfig {
    pub dry_path_latency_samples: usize,
    pub wet_path_latency_samples: usize,
    pub max_delay_samples: usize,
    pub max_block_size: usize,
    pub sample_rate_hz: f64,
    pub smoothing_tau_ms: f64,
    pub initial_dry_gain: f64,
    pub initial_wet_gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParallelMixTiming {
    pub aligned_latency_samples: usize,
    pub dry_compensation_samples: usize,
    pub wet_compensation_samples: usize,
}

#[derive(Debug, Clone)]
pub struct ParallelPdcMixer {
    timing: ParallelMixTiming,
    dry_delay: StereoDelayLineF64,
    wet_delay: StereoDelayLineF64,
    aligned_dry_l: Vec<f64>,
    aligned_dry_r: Vec<f64>,
    aligned_wet_l: Vec<f64>,
    aligned_wet_r: Vec<f64>,
    dry_gain_smoother: ParamSmoother,
    wet_gain_smoother: ParamSmoother,
    max_block_size: usize,
}

impl ParallelPdcMixer {
    pub fn new(config: ParallelMixConfig) -> Result<Self, PdcGraphError> {
        if config.max_block_size == 0 {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: config.max_block_size,
                actual: 0,
            });
        }
        if !config.sample_rate_hz.is_finite() || config.sample_rate_hz <= 0.0 {
            return Err(PdcGraphError::InvalidSampleRate {
                sample_rate_hz: config.sample_rate_hz,
            });
        }
        if !config.initial_dry_gain.is_finite() {
            return Err(PdcGraphError::InvalidGain {
                value: config.initial_dry_gain,
            });
        }
        if !config.initial_wet_gain.is_finite() {
            return Err(PdcGraphError::InvalidGain {
                value: config.initial_wet_gain,
            });
        }

        let aligned = config
            .dry_path_latency_samples
            .max(config.wet_path_latency_samples);
        let dry_comp = aligned - config.dry_path_latency_samples;
        let wet_comp = aligned - config.wet_path_latency_samples;

        let dry_delay =
            StereoDelayLineF64::new(config.max_delay_samples, config.max_block_size, dry_comp)?;
        let wet_delay =
            StereoDelayLineF64::new(config.max_delay_samples, config.max_block_size, wet_comp)?;

        Ok(Self {
            timing: ParallelMixTiming {
                aligned_latency_samples: aligned,
                dry_compensation_samples: dry_comp,
                wet_compensation_samples: wet_comp,
            },
            dry_delay,
            wet_delay,
            aligned_dry_l: vec![0.0; config.max_block_size],
            aligned_dry_r: vec![0.0; config.max_block_size],
            aligned_wet_l: vec![0.0; config.max_block_size],
            aligned_wet_r: vec![0.0; config.max_block_size],
            dry_gain_smoother: ParamSmoother::new(
                config.initial_dry_gain,
                config.smoothing_tau_ms,
                config.sample_rate_hz,
            ),
            wet_gain_smoother: ParamSmoother::new(
                config.initial_wet_gain,
                config.smoothing_tau_ms,
                config.sample_rate_hz,
            ),
            max_block_size: config.max_block_size,
        })
    }

    pub const fn timing(&self) -> ParallelMixTiming {
        self.timing
    }

    pub fn set_target_gains(&mut self, dry_gain: f64, wet_gain: f64) -> Result<(), PdcGraphError> {
        if !dry_gain.is_finite() {
            return Err(PdcGraphError::InvalidGain { value: dry_gain });
        }
        if !wet_gain.is_finite() {
            return Err(PdcGraphError::InvalidGain { value: wet_gain });
        }
        self.dry_gain_smoother.set_target(dry_gain);
        self.wet_gain_smoother.set_target(wet_gain);
        Ok(())
    }

    pub fn reset_gains(&mut self, dry_gain: f64, wet_gain: f64) -> Result<(), PdcGraphError> {
        if !dry_gain.is_finite() {
            return Err(PdcGraphError::InvalidGain { value: dry_gain });
        }
        if !wet_gain.is_finite() {
            return Err(PdcGraphError::InvalidGain { value: wet_gain });
        }
        self.dry_gain_smoother.reset(dry_gain);
        self.wet_gain_smoother.reset(wet_gain);
        Ok(())
    }

    pub fn update_latencies(
        &mut self,
        dry_path_latency_samples: usize,
        wet_path_latency_samples: usize,
    ) -> Result<ParallelMixTiming, PdcGraphError> {
        let aligned = dry_path_latency_samples.max(wet_path_latency_samples);
        let dry_comp = aligned - dry_path_latency_samples;
        let wet_comp = aligned - wet_path_latency_samples;
        self.dry_delay.set_delay_samples(dry_comp)?;
        self.wet_delay.set_delay_samples(wet_comp)?;
        self.timing = ParallelMixTiming {
            aligned_latency_samples: aligned,
            dry_compensation_samples: dry_comp,
            wet_compensation_samples: wet_comp,
        };
        Ok(self.timing)
    }

    pub fn reset(&mut self) {
        self.dry_delay.reset();
        self.wet_delay.reset();
        self.aligned_dry_l.fill(0.0);
        self.aligned_dry_r.fill(0.0);
        self.aligned_wet_l.fill(0.0);
        self.aligned_wet_r.fill(0.0);
    }

    pub fn process_block(
        &mut self,
        dry_in: StereoSlice<'_>,
        wet_in: StereoSlice<'_>,
        out: StereoSliceMut<'_>,
    ) -> Result<(), PdcGraphError> {
        let frames = self.validate_stereo_lengths(dry_in, wet_in, &out)?;
        if frames == 0 {
            return Ok(());
        }

        self.align_inputs(dry_in, wet_in, frames)?;

        if self.dry_gain_smoother.is_settled() && self.wet_gain_smoother.is_settled() {
            let dry_g = self.dry_gain_smoother.current();
            let wet_g = self.wet_gain_smoother.current();
            for i in 0..frames {
                out.left[i] = self.aligned_dry_l[i] * dry_g + self.aligned_wet_l[i] * wet_g;
                out.right[i] = self.aligned_dry_r[i] * dry_g + self.aligned_wet_r[i] * wet_g;
            }
        } else {
            for i in 0..frames {
                let dry_g = self.dry_gain_smoother.next();
                let wet_g = self.wet_gain_smoother.next();
                out.left[i] = self.aligned_dry_l[i] * dry_g + self.aligned_wet_l[i] * wet_g;
                out.right[i] = self.aligned_dry_r[i] * dry_g + self.aligned_wet_r[i] * wet_g;
            }
        }

        Ok(())
    }

    pub fn process_block_automated(
        &mut self,
        dry_in: StereoSlice<'_>,
        wet_in: StereoSlice<'_>,
        dry_gain_curve: &[f64],
        wet_gain_curve: &[f64],
        out: StereoSliceMut<'_>,
    ) -> Result<(), PdcGraphError> {
        let frames = self.validate_stereo_lengths(dry_in, wet_in, &out)?;
        if dry_gain_curve.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: dry_gain_curve.len(),
            });
        }
        if wet_gain_curve.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: wet_gain_curve.len(),
            });
        }
        if frames == 0 {
            return Ok(());
        }

        self.align_inputs(dry_in, wet_in, frames)?;

        for i in 0..frames {
            let target_dry = dry_gain_curve[i];
            let target_wet = wet_gain_curve[i];
            if target_dry.is_finite() {
                self.dry_gain_smoother.set_target(target_dry);
            }
            if target_wet.is_finite() {
                self.wet_gain_smoother.set_target(target_wet);
            }
            let dry_g = self.dry_gain_smoother.next();
            let wet_g = self.wet_gain_smoother.next();
            out.left[i] = self.aligned_dry_l[i] * dry_g + self.aligned_wet_l[i] * wet_g;
            out.right[i] = self.aligned_dry_r[i] * dry_g + self.aligned_wet_r[i] * wet_g;
        }

        Ok(())
    }

    fn validate_stereo_lengths(
        &self,
        dry_in: StereoSlice<'_>,
        wet_in: StereoSlice<'_>,
        out: &StereoSliceMut<'_>,
    ) -> Result<usize, PdcGraphError> {
        let frames = dry_in.left.len();
        if frames > self.max_block_size {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: self.max_block_size,
                actual: frames,
            });
        }
        if dry_in.right.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: dry_in.right.len(),
            });
        }
        if wet_in.left.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: wet_in.left.len(),
            });
        }
        if wet_in.right.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: wet_in.right.len(),
            });
        }
        if out.left.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: out.left.len(),
            });
        }
        if out.right.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: out.right.len(),
            });
        }
        Ok(frames)
    }

    fn align_inputs(
        &mut self,
        dry_in: StereoSlice<'_>,
        wet_in: StereoSlice<'_>,
        frames: usize,
    ) -> Result<(), PdcGraphError> {
        self.dry_delay.process_block(
            dry_in,
            StereoSliceMut {
                left: &mut self.aligned_dry_l[..frames],
                right: &mut self.aligned_dry_r[..frames],
            },
        )?;
        self.wet_delay.process_block(
            wet_in,
            StereoSliceMut {
                left: &mut self.aligned_wet_l[..frames],
                right: &mut self.aligned_wet_r[..frames],
            },
        )?;
        Ok(())
    }
}
