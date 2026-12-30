use std::f64::consts::FRAC_PI_2;

use super::plan::CompiledCompPlan;

#[derive(Debug, Clone, PartialEq)]
pub struct CompingBounceOutput {
    pub sample_rate_hz: u32,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

#[inline]
pub fn equal_power_crossfade_gains(progress: f64) -> (f32, f32) {
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let angle = t * FRAC_PI_2;
    let out_gain = angle.cos() as f32;
    let in_gain = angle.sin() as f32;
    (out_gain, in_gain)
}

#[derive(Debug, Clone)]
pub struct CompingAudioRenderer {
    plan: CompiledCompPlan,
}

impl CompingAudioRenderer {
    pub fn new(plan: CompiledCompPlan) -> Self {
        Self { plan }
    }

    pub fn plan(&self) -> &CompiledCompPlan {
        &self.plan
    }

    pub fn set_audition_source_index(&mut self, index: Option<usize>) {
        self.plan.audition_source_index = index;
    }

    #[inline]
    pub fn render_sample(&self, frame: usize) -> (f32, f32) {
        if frame >= self.plan.total_frames {
            return (0.0, 0.0);
        }

        if let Some(audition_idx) = self.plan.audition_source_index {
            return self
                .plan
                .sources
                .get(audition_idx)
                .map_or((0.0, 0.0), |src| src.sample_at(frame));
        }

        for seam in &self.plan.seams {
            if frame >= seam.start_frame && frame < seam.end_frame {
                let span = seam.end_frame.saturating_sub(seam.start_frame);
                if span > 0 {
                    let progress = (frame - seam.start_frame) as f64 / (span as f64);
                    let (g_out, g_in) = equal_power_crossfade_gains(progress);
                    let (fl, fr) = self
                        .plan
                        .sources
                        .get(seam.from_source_index)
                        .map_or((0.0, 0.0), |src| src.sample_at(frame));
                    let (tl, tr) = self
                        .plan
                        .sources
                        .get(seam.to_source_index)
                        .map_or((0.0, 0.0), |src| src.sample_at(frame));
                    return (fl * g_out + tl * g_in, fr * g_out + tr * g_in);
                }
            }
        }

        let region_idx = self.plan.regions.partition_point(|r| r.end_frame <= frame);
        if let Some(region) = self.plan.regions.get(region_idx)
            && frame >= region.start_frame
            && frame < region.end_frame
        {
            return self
                .plan
                .sources
                .get(region.source_index)
                .map_or((0.0, 0.0), |src| src.sample_at(frame));
        }

        (0.0, 0.0)
    }

    pub fn render_block(&self, start_frame: usize, out_left: &mut [f32], out_right: &mut [f32]) {
        let len = out_left.len().min(out_right.len());
        let mut idx = 0;
        while idx < len {
            let (l, r) = self.render_sample(start_frame.saturating_add(idx));
            out_left[idx] = l;
            out_right[idx] = r;
            idx += 1;
        }
    }

    pub fn render_offline_bounce(&self, frame_count: usize) -> CompingBounceOutput {
        let count = frame_count.min(self.plan.total_frames);
        let mut left = vec![0.0_f32; count];
        let mut right = vec![0.0_f32; count];
        self.render_block(0, &mut left, &mut right);
        CompingBounceOutput {
            sample_rate_hz: self.plan.sample_rate_hz,
            left,
            right,
        }
    }
}
