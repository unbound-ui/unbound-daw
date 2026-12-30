use std::f64::consts::FRAC_PI_2;

use thiserror::Error;

use crate::direct_monitor::low_latency_policy::BufferTier;

pub const BUFFER_SWITCH_CROSSFADE_FRAMES: usize = 64;
pub const MAX_SWITCH_RENDER_FRAMES: usize = 1024;
const DENORMAL_THRESHOLD: f32 = 1.0e-18;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BufferSwitchError {
    #[error("buffer tier {0:?} is not enabled for dynamic hot-switching")]
    UnsupportedDynamicTier(BufferTier),
    #[error("callback frames {0} exceed maximum render capacity {1}")]
    FramesExceedCapacity(usize, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    EqualPowerCosine,
    CoherentCosineSquared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferSwitchState {
    Stable {
        active_tier: BufferTier,
    },
    Crossfading {
        from_tier: BufferTier,
        to_tier: BufferTier,
        progress_frames: usize,
        total_frames: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferStateSnapshot {
    pub sample_rate_hz: u32,
    pub active_tier: BufferTier,
    pub absolute_frame: u64,
    pub completed_switches: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BufferSwitchOutcome {
    pub active_tier: BufferTier,
    pub frames_processed: usize,
    pub crossfade_frames_applied: usize,
    pub switch_completed_this_block: bool,
    pub max_adjacent_delta: f32,
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        sample.clamp(-1.0, 1.0)
    }
}

pub struct BufferSwitchCrossfader {
    sample_rate_hz: u32,
    curve: CrossfadeCurve,
    state: BufferSwitchState,
    queued_tier: Option<BufferTier>,
    absolute_frame: u64,
    completed_switches: u64,
    fade_out_lut: [f32; BUFFER_SWITCH_CROSSFADE_FRAMES],
    fade_in_lut: [f32; BUFFER_SWITCH_CROSSFADE_FRAMES],
    old_left: [f32; MAX_SWITCH_RENDER_FRAMES],
    old_right: [f32; MAX_SWITCH_RENDER_FRAMES],
    new_left: [f32; MAX_SWITCH_RENDER_FRAMES],
    new_right: [f32; MAX_SWITCH_RENDER_FRAMES],
    has_prev_sample: bool,
    prev_out_left: f32,
    prev_out_right: f32,
}

impl BufferSwitchCrossfader {
    pub fn new(
        sample_rate_hz: u32,
        initial_tier: BufferTier,
        curve: CrossfadeCurve,
    ) -> Result<Self, BufferSwitchError> {
        if !initial_tier.is_dynamic_switch_tier() {
            return Err(BufferSwitchError::UnsupportedDynamicTier(initial_tier));
        }
        let (fade_out_lut, fade_in_lut) = build_crossfade_luts(curve);
        Ok(Self {
            sample_rate_hz,
            curve,
            state: BufferSwitchState::Stable {
                active_tier: initial_tier,
            },
            queued_tier: None,
            absolute_frame: 0,
            completed_switches: 0,
            fade_out_lut,
            fade_in_lut,
            old_left: [0.0; MAX_SWITCH_RENDER_FRAMES],
            old_right: [0.0; MAX_SWITCH_RENDER_FRAMES],
            new_left: [0.0; MAX_SWITCH_RENDER_FRAMES],
            new_right: [0.0; MAX_SWITCH_RENDER_FRAMES],
            has_prev_sample: false,
            prev_out_left: 0.0,
            prev_out_right: 0.0,
        })
    }

    pub const fn curve(&self) -> CrossfadeCurve {
        self.curve
    }

    pub const fn state(&self) -> BufferSwitchState {
        self.state
    }

    pub const fn active_tier(&self) -> BufferTier {
        match self.state {
            BufferSwitchState::Stable { active_tier } => active_tier,
            BufferSwitchState::Crossfading { to_tier, .. } => to_tier,
        }
    }

    pub const fn is_crossfading(&self) -> bool {
        matches!(self.state, BufferSwitchState::Crossfading { .. })
    }

    pub const fn completed_switches(&self) -> u64 {
        self.completed_switches
    }

    pub const fn fade_out_lut(&self) -> &[f32; BUFFER_SWITCH_CROSSFADE_FRAMES] {
        &self.fade_out_lut
    }

    pub const fn fade_in_lut(&self) -> &[f32; BUFFER_SWITCH_CROSSFADE_FRAMES] {
        &self.fade_in_lut
    }

    pub const fn snapshot(&self) -> BufferStateSnapshot {
        BufferStateSnapshot {
            sample_rate_hz: self.sample_rate_hz,
            active_tier: self.active_tier(),
            absolute_frame: self.absolute_frame,
            completed_switches: self.completed_switches,
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: BufferStateSnapshot) {
        self.sample_rate_hz = snapshot.sample_rate_hz;
        self.absolute_frame = snapshot.absolute_frame;
        self.completed_switches = snapshot.completed_switches;
        self.state = BufferSwitchState::Stable {
            active_tier: snapshot.active_tier,
        };
        self.queued_tier = None;
    }

    pub fn request_switch(&mut self, target_tier: BufferTier) -> Result<bool, BufferSwitchError> {
        if !target_tier.is_dynamic_switch_tier() {
            return Err(BufferSwitchError::UnsupportedDynamicTier(target_tier));
        }
        match self.state {
            BufferSwitchState::Stable { active_tier } => {
                if active_tier == target_tier {
                    return Ok(false);
                }
                self.state = BufferSwitchState::Crossfading {
                    from_tier: active_tier,
                    to_tier: target_tier,
                    progress_frames: 0,
                    total_frames: BUFFER_SWITCH_CROSSFADE_FRAMES,
                };
                self.queued_tier = None;
                Ok(true)
            }
            BufferSwitchState::Crossfading { to_tier, .. } => {
                if to_tier == target_tier {
                    self.queued_tier = None;
                    Ok(false)
                } else {
                    self.queued_tier = Some(target_tier);
                    Ok(true)
                }
            }
        }
    }

    pub fn process_block<FOld, FNew>(
        &mut self,
        out_left: &mut [f32],
        out_right: &mut [f32],
        frames: usize,
        mut render_old: FOld,
        mut render_new: FNew,
    ) -> Result<BufferSwitchOutcome, BufferSwitchError>
    where
        FOld: FnMut(BufferTier, u64, &mut [f32], &mut [f32]),
        FNew: FnMut(BufferTier, u64, &mut [f32], &mut [f32]),
    {
        if frames > MAX_SWITCH_RENDER_FRAMES {
            return Err(BufferSwitchError::FramesExceedCapacity(
                frames,
                MAX_SWITCH_RENDER_FRAMES,
            ));
        }
        let count = frames.min(out_left.len()).min(out_right.len());
        if count == 0 {
            return Ok(BufferSwitchOutcome {
                active_tier: self.active_tier(),
                frames_processed: 0,
                crossfade_frames_applied: 0,
                switch_completed_this_block: false,
                max_adjacent_delta: 0.0,
            });
        }

        let start_frame = self.absolute_frame;
        let mut crossfade_frames_applied = 0usize;
        let mut switch_completed_this_block = false;
        let mut max_adjacent_delta = 0.0_f32;

        match self.state {
            BufferSwitchState::Stable { active_tier } => {
                render_new(
                    active_tier,
                    start_frame,
                    &mut self.new_left[..count],
                    &mut self.new_right[..count],
                );
                for i in 0..count {
                    let l = sanitize_sample(self.new_left[i]);
                    let r = sanitize_sample(self.new_right[i]);
                    if self.has_prev_sample {
                        let dl = (l - self.prev_out_left).abs();
                        let dr = (r - self.prev_out_right).abs();
                        max_adjacent_delta = max_adjacent_delta.max(dl).max(dr);
                    }
                    self.has_prev_sample = true;
                    self.prev_out_left = l;
                    self.prev_out_right = r;
                    out_left[i] = l;
                    out_right[i] = r;
                }
            }
            BufferSwitchState::Crossfading {
                from_tier,
                to_tier,
                mut progress_frames,
                total_frames,
            } => {
                render_old(
                    from_tier,
                    start_frame,
                    &mut self.old_left[..count],
                    &mut self.old_right[..count],
                );
                render_new(
                    to_tier,
                    start_frame,
                    &mut self.new_left[..count],
                    &mut self.new_right[..count],
                );

                for i in 0..count {
                    let (l, r) = if progress_frames < total_frames {
                        let w_out = self.fade_out_lut[progress_frames];
                        let w_in = self.fade_in_lut[progress_frames];
                        progress_frames += 1;
                        crossfade_frames_applied += 1;
                        let ol = sanitize_sample(self.old_left[i]);
                        let or = sanitize_sample(self.old_right[i]);
                        let nl = sanitize_sample(self.new_left[i]);
                        let nr = sanitize_sample(self.new_right[i]);
                        (
                            sanitize_sample(ol * w_out + nl * w_in),
                            sanitize_sample(or * w_out + nr * w_in),
                        )
                    } else {
                        (
                            sanitize_sample(self.new_left[i]),
                            sanitize_sample(self.new_right[i]),
                        )
                    };

                    if self.has_prev_sample {
                        let dl = (l - self.prev_out_left).abs();
                        let dr = (r - self.prev_out_right).abs();
                        max_adjacent_delta = max_adjacent_delta.max(dl).max(dr);
                    }
                    self.has_prev_sample = true;
                    self.prev_out_left = l;
                    self.prev_out_right = r;
                    out_left[i] = l;
                    out_right[i] = r;
                }

                if progress_frames >= total_frames {
                    self.completed_switches = self.completed_switches.saturating_add(1);
                    switch_completed_this_block = true;
                    if let Some(next_tier) = self.queued_tier.take() {
                        if next_tier != to_tier {
                            self.state = BufferSwitchState::Crossfading {
                                from_tier: to_tier,
                                to_tier: next_tier,
                                progress_frames: 0,
                                total_frames: BUFFER_SWITCH_CROSSFADE_FRAMES,
                            };
                        } else {
                            self.state = BufferSwitchState::Stable {
                                active_tier: to_tier,
                            };
                        }
                    } else {
                        self.state = BufferSwitchState::Stable {
                            active_tier: to_tier,
                        };
                    }
                } else {
                    self.state = BufferSwitchState::Crossfading {
                        from_tier,
                        to_tier,
                        progress_frames,
                        total_frames,
                    };
                }
            }
        }

        self.absolute_frame = self.absolute_frame.saturating_add(count as u64);

        Ok(BufferSwitchOutcome {
            active_tier: self.active_tier(),
            frames_processed: count,
            crossfade_frames_applied,
            switch_completed_this_block,
            max_adjacent_delta,
        })
    }
}

fn build_crossfade_luts(
    curve: CrossfadeCurve,
) -> (
    [f32; BUFFER_SWITCH_CROSSFADE_FRAMES],
    [f32; BUFFER_SWITCH_CROSSFADE_FRAMES],
) {
    let mut fade_out = [0.0_f32; BUFFER_SWITCH_CROSSFADE_FRAMES];
    let mut fade_in = [0.0_f32; BUFFER_SWITCH_CROSSFADE_FRAMES];
    let denom = BUFFER_SWITCH_CROSSFADE_FRAMES as f64;
    let mut i = 0usize;
    while i < BUFFER_SWITCH_CROSSFADE_FRAMES {
        let t = ((i as f64) + 0.5) / denom;
        let angle = t * FRAC_PI_2;
        let c = angle.cos();
        let s = angle.sin();
        match curve {
            CrossfadeCurve::EqualPowerCosine => {
                fade_out[i] = c as f32;
                fade_in[i] = s as f32;
            }
            CrossfadeCurve::CoherentCosineSquared => {
                fade_out[i] = (c * c) as f32;
                fade_in[i] = (s * s) as f32;
            }
        }
        i += 1;
    }
    (fade_out, fade_in)
}
