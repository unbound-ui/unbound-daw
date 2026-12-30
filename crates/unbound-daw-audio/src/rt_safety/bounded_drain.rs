use std::f64::consts::FRAC_PI_2;

use rtrb::{Consumer, Producer};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BoundedDrainConfigError {
    #[error("max_items_per_callback must be greater than zero")]
    ZeroBatchBudget,
    #[error("min_publish_interval_callbacks must be greater than zero")]
    ZeroPublishInterval,
    #[error("crossfade frame count must be greater than zero")]
    ZeroCrossfadeFrames,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundedDrainConfig {
    pub max_items_per_callback: usize,
}

impl BoundedDrainConfig {
    pub fn new(max_items_per_callback: usize) -> Result<Self, BoundedDrainConfigError> {
        if max_items_per_callback == 0 {
            return Err(BoundedDrainConfigError::ZeroBatchBudget);
        }
        Ok(Self {
            max_items_per_callback,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrainReport {
    pub drained: usize,
    pub retired_pushed: usize,
    pub stopped_by_budget: bool,
    pub stopped_by_retire_full: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct BoundedBatchDrainer {
    max_items_per_callback: usize,
}

impl BoundedBatchDrainer {
    pub fn new(config: BoundedDrainConfig) -> Self {
        Self {
            max_items_per_callback: config.max_items_per_callback,
        }
    }

    pub const fn max_items_per_callback(&self) -> usize {
        self.max_items_per_callback
    }

    pub fn drain_rtrb<T, F>(&self, rx: &mut Consumer<T>, mut on_item: F) -> DrainReport
    where
        F: FnMut(T),
    {
        let mut report = DrainReport::default();
        let available = rx.slots();
        let limit = available.min(self.max_items_per_callback);
        if limit == 0 {
            return report;
        }
        if let Ok(chunk) = rx.read_chunk(limit) {
            for item in chunk {
                on_item(item);
                report.drained += 1;
            }
        }
        report.stopped_by_budget = available > limit;
        report
    }

    pub fn drain_rtrb_with_retire<T, F>(
        &self,
        rx: &mut Consumer<T>,
        retired_tx: &mut Producer<T>,
        mut apply_and_swap: F,
    ) -> DrainReport
    where
        F: FnMut(T) -> Option<T>,
    {
        let mut report = DrainReport::default();
        let available_rx = rx.slots();
        if available_rx == 0 {
            return report;
        }
        let available_retire = retired_tx.slots();
        if available_retire == 0 {
            report.stopped_by_retire_full = true;
            return report;
        }
        let limit = self
            .max_items_per_callback
            .min(available_rx)
            .min(available_retire);
        if let Ok(chunk) = rx.read_chunk(limit) {
            for item in chunk {
                report.drained += 1;
                if let Some(old) = apply_and_swap(item)
                    && retired_tx.push(old).is_ok()
                {
                    report.retired_pushed += 1;
                }
            }
        }
        if available_rx > limit {
            if available_retire <= limit && available_retire < self.max_items_per_callback {
                report.stopped_by_retire_full = true;
            } else {
                report.stopped_by_budget = true;
            }
        }
        report
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XrunPublishDelta {
    pub delta_xruns: u64,
    pub total_xruns: u64,
    pub burst_events: u64,
    pub max_single_burst: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct XrunBurstCoalescer {
    min_publish_interval_callbacks: u32,
    callbacks_since_publish: u32,
    total_xruns: u64,
    pending_xruns: u64,
    burst_events: u64,
    max_single_burst: u64,
}

impl XrunBurstCoalescer {
    pub fn new(min_publish_interval_callbacks: u32) -> Result<Self, BoundedDrainConfigError> {
        if min_publish_interval_callbacks == 0 {
            return Err(BoundedDrainConfigError::ZeroPublishInterval);
        }
        Ok(Self {
            min_publish_interval_callbacks,
            callbacks_since_publish: 0,
            total_xruns: 0,
            pending_xruns: 0,
            burst_events: 0,
            max_single_burst: 0,
        })
    }

    #[inline]
    pub fn record_burst(&mut self, xruns: u64) {
        if xruns == 0 {
            return;
        }
        self.total_xruns = self.total_xruns.saturating_add(xruns);
        self.pending_xruns = self.pending_xruns.saturating_add(xruns);
        self.burst_events = self.burst_events.saturating_add(1);
        if xruns > self.max_single_burst {
            self.max_single_burst = xruns;
        }
    }

    #[inline]
    pub fn poll_publish(&mut self) -> Option<XrunPublishDelta> {
        self.callbacks_since_publish = self.callbacks_since_publish.saturating_add(1);
        if self.pending_xruns == 0
            || self.callbacks_since_publish < self.min_publish_interval_callbacks
        {
            return None;
        }
        self.flush_pending()
    }

    #[inline]
    pub fn flush_pending(&mut self) -> Option<XrunPublishDelta> {
        if self.pending_xruns == 0 {
            return None;
        }
        let delta = XrunPublishDelta {
            delta_xruns: self.pending_xruns,
            total_xruns: self.total_xruns,
            burst_events: self.burst_events,
            max_single_burst: self.max_single_burst,
        };
        self.pending_xruns = 0;
        self.callbacks_since_publish = 0;
        Some(delta)
    }

    pub const fn total_xruns(&self) -> u64 {
        self.total_xruns
    }

    pub const fn pending_xruns(&self) -> u64 {
        self.pending_xruns
    }

    pub const fn max_single_burst(&self) -> u64 {
        self.max_single_burst
    }

    pub fn reset(&mut self) {
        self.callbacks_since_publish = 0;
        self.total_xruns = 0;
        self.pending_xruns = 0;
        self.burst_events = 0;
        self.max_single_burst = 0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EqualPowerPlanCrossfader {
    default_fade_frames: usize,
    total_frames: usize,
    position: usize,
    step_cos: f64,
    step_sin: f64,
    gain_old: f64,
    gain_new: f64,
}

impl EqualPowerPlanCrossfader {
    pub fn new(default_fade_frames: usize) -> Result<Self, BoundedDrainConfigError> {
        if default_fade_frames == 0 {
            return Err(BoundedDrainConfigError::ZeroCrossfadeFrames);
        }
        Ok(Self {
            default_fade_frames,
            total_frames: 0,
            position: 0,
            step_cos: 1.0,
            step_sin: 0.0,
            gain_old: 0.0,
            gain_new: 1.0,
        })
    }

    pub fn trigger(&mut self) {
        let _ = self.trigger_with_frames(self.default_fade_frames);
    }

    pub fn trigger_with_frames(
        &mut self,
        fade_frames: usize,
    ) -> Result<(), BoundedDrainConfigError> {
        if fade_frames == 0 {
            return Err(BoundedDrainConfigError::ZeroCrossfadeFrames);
        }
        let angle_step = FRAC_PI_2 / (fade_frames as f64);
        self.total_frames = fade_frames;
        self.position = 0;
        self.step_cos = angle_step.cos();
        self.step_sin = angle_step.sin();
        self.gain_old = 1.0;
        self.gain_new = 0.0;
        Ok(())
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        self.position < self.total_frames
    }

    #[inline]
    pub const fn remaining_frames(&self) -> usize {
        self.total_frames.saturating_sub(self.position)
    }

    #[inline]
    pub fn gains_at(step: usize, total_steps: usize) -> (f64, f64) {
        if total_steps == 0 || step >= total_steps {
            return (0.0, 1.0);
        }
        let theta = FRAC_PI_2 * (step as f64) / (total_steps as f64);
        (theta.cos(), theta.sin())
    }

    #[inline]
    pub fn next_gains(&mut self) -> (f64, f64) {
        if !self.is_active() {
            return (0.0, 1.0);
        }
        let current = (self.gain_old, self.gain_new);
        self.position += 1;
        if self.position >= self.total_frames {
            self.gain_old = 0.0;
            self.gain_new = 1.0;
        } else {
            let next_old = self.gain_old * self.step_cos - self.gain_new * self.step_sin;
            let next_new = self.gain_old * self.step_sin + self.gain_new * self.step_cos;
            self.gain_old = next_old.clamp(0.0, 1.0);
            self.gain_new = next_new.clamp(0.0, 1.0);
        }
        current
    }

    pub fn mix_block_f32_in_place(
        &mut self,
        old_l: &[f32],
        old_r: &[f32],
        new_l: &mut [f32],
        new_r: &mut [f32],
    ) -> usize {
        let frames = old_l
            .len()
            .min(old_r.len())
            .min(new_l.len())
            .min(new_r.len());
        let mut mixed = 0usize;
        for i in 0..frames {
            if !self.is_active() {
                break;
            }
            let (g_old, g_new) = self.next_gains();
            new_l[i] = (f64::from(old_l[i]) * g_old + f64::from(new_l[i]) * g_new) as f32;
            new_r[i] = (f64::from(old_r[i]) * g_old + f64::from(new_r[i]) * g_new) as f32;
            mixed += 1;
        }
        mixed
    }

    pub fn mix_block_f64_in_place(
        &mut self,
        old_l: &[f64],
        old_r: &[f64],
        new_l: &mut [f64],
        new_r: &mut [f64],
    ) -> usize {
        let frames = old_l
            .len()
            .min(old_r.len())
            .min(new_l.len())
            .min(new_r.len());
        let mut mixed = 0usize;
        for i in 0..frames {
            if !self.is_active() {
                break;
            }
            let (g_old, g_new) = self.next_gains();
            new_l[i] = old_l[i] * g_old + new_l[i] * g_new;
            new_r[i] = old_r[i] * g_old + new_r[i] * g_new;
            mixed += 1;
        }
        mixed
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use rtrb::RingBuffer;

    use super::{
        BoundedBatchDrainer, BoundedDrainConfig, BoundedDrainConfigError, EqualPowerPlanCrossfader,
        XrunBurstCoalescer,
    };
    use crate::rt_safety::alloc_guard::RtZeroAllocVerifier;

    #[test]
    fn rejects_zero_config_parameters() {
        assert_eq!(
            BoundedDrainConfig::new(0),
            Err(BoundedDrainConfigError::ZeroBatchBudget)
        );
        assert!(matches!(
            XrunBurstCoalescer::new(0),
            Err(BoundedDrainConfigError::ZeroPublishInterval)
        ));
        assert!(matches!(
            EqualPowerPlanCrossfader::new(0),
            Err(BoundedDrainConfigError::ZeroCrossfadeFrames)
        ));
    }

    #[test]
    fn burst_10000_xruns_and_4096_patches_bounded_drain_under_5_us() {
        let (mut patch_tx, mut patch_rx) = RingBuffer::<u64>::new(4096);
        let (mut retire_tx, mut retire_rx) = RingBuffer::<u64>::new(4096);
        for i in 0_u64..4096 {
            assert!(patch_tx.push(i).is_ok());
        }

        let Ok(cfg) = BoundedDrainConfig::new(16) else {
            return;
        };
        let drainer = BoundedBatchDrainer::new(cfg);
        let Ok(mut coalescer) = XrunBurstCoalescer::new(8) else {
            return;
        };

        let mut active_slot = 0_u64;
        let _warmup = drainer.drain_rtrb_with_retire(&mut patch_rx, &mut retire_tx, |incoming| {
            let prev = active_slot;
            active_slot = incoming;
            Some(prev)
        });
        let rounds: u128 = 64;
        let run_res = RtZeroAllocVerifier::run(|| {
            let mut last_report = super::DrainReport::default();
            let mut last_published = None;
            let start = Instant::now();
            for round in 0..rounds {
                if round == 0 {
                    coalescer.record_burst(10_000);
                }
                last_report =
                    drainer.drain_rtrb_with_retire(&mut patch_rx, &mut retire_tx, |incoming| {
                        let prev = active_slot;
                        active_slot = incoming;
                        Some(prev)
                    });
                if let Some(delta) = coalescer.poll_publish() {
                    last_published = Some(delta);
                }
            }
            let avg_ns = start.elapsed().as_nanos() / rounds;
            (last_report, last_published, avg_ns)
        });

        assert!(run_res.is_ok());
        if let Ok(((report, published, avg_ns), snap)) = run_res {
            assert_eq!(snap.alloc_calls, 0);
            assert_eq!(snap.alloc_bytes, 0);
            assert_eq!(report.drained, 16);
            assert_eq!(report.retired_pushed, 16);
            assert!(report.stopped_by_budget);
            assert!(!report.stopped_by_retire_full);
            assert!(published.is_some());
            if let Some(delta) = published {
                assert_eq!(delta.delta_xruns, 10_000);
                assert_eq!(delta.total_xruns, 10_000);
                assert_eq!(delta.burst_events, 1);
                assert_eq!(delta.max_single_burst, 10_000);
            }
            assert_eq!(coalescer.total_xruns(), 10_000);
            assert_eq!(coalescer.pending_xruns(), 0);
            assert!(
                avg_ns < 5_000,
                "bounded drain + 10000 xrun coalesce exceeded 5us: {}ns",
                avg_ns
            );
        }

        let mut retired_count = 0usize;
        while retire_rx.pop().is_ok() {
            retired_count += 1;
        }
        assert_eq!(retired_count, 16 + (rounds as usize) * 16);
    }

    #[test]
    fn equal_power_cosine_crossfader_preserves_unity_midpoint_energy() {
        let Ok(mut fader) = EqualPowerPlanCrossfader::new(64) else {
            return;
        };
        fader.trigger();

        let mut midpoint_gains = (0.0_f64, 0.0_f64);
        let mut max_energy_err = 0.0_f64;

        let res = RtZeroAllocVerifier::run(|| {
            for step in 0..64 {
                let (g_old, g_new) = fader.next_gains();
                let energy = g_old * g_old + g_new * g_new;
                let err = (energy - 1.0).abs();
                if err > max_energy_err {
                    max_energy_err = err;
                }
                if step == 32 {
                    midpoint_gains = (g_old, g_new);
                }
            }
            fader.is_active()
        });

        assert!(res.is_ok());
        if let Ok((still_active, snap)) = res {
            assert!(!still_active);
            assert_eq!(snap.alloc_calls, 0);
            assert_eq!(snap.alloc_bytes, 0);
        }

        let expected_mid = std::f64::consts::FRAC_1_SQRT_2;
        assert!((midpoint_gains.0 - expected_mid).abs() < 1e-12);
        assert!((midpoint_gains.1 - expected_mid).abs() < 1e-12);
        let midpoint_energy =
            midpoint_gains.0 * midpoint_gains.0 + midpoint_gains.1 * midpoint_gains.1;
        assert!((midpoint_energy - 1.0).abs() < 1e-12);
        assert!(max_energy_err < 1e-12);
    }

    #[test]
    fn equal_power_crossfader_mixes_stereo_blocks_in_place() {
        let Ok(mut fader) = EqualPowerPlanCrossfader::new(64) else {
            return;
        };
        fader.trigger();
        let old_l = [1.0_f32; 64];
        let old_r = [1.0_f32; 64];
        let mut new_l = [0.0_f32; 64];
        let mut new_r = [0.0_f32; 64];

        let mixed = fader.mix_block_f32_in_place(&old_l, &old_r, &mut new_l, &mut new_r);
        assert_eq!(mixed, 64);
        assert!(!fader.is_active());
        assert!((new_l[0] - 1.0).abs() < 1e-6);
        assert!((new_l[32] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert!(new_l[63] < 0.05);
    }
}
