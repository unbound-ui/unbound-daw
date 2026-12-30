use crate::smoother::flush_denormal;

use super::plan_dto::{MSEG_CHANNEL_COUNT, MsegChannelPlan, MsegLoopMode};

#[derive(Clone, Copy, Debug)]
pub struct MsegChannelState {
    seg_idx: usize,
    seg_elapsed_sec: f32,
    seg_start_level: f32,
    current_level: f32,
    released: bool,
    finished: bool,
}

impl Default for MsegChannelState {
    fn default() -> Self {
        Self {
            seg_idx: 0,
            seg_elapsed_sec: 0.0,
            seg_start_level: 0.0,
            current_level: 0.0,
            released: false,
            finished: true,
        }
    }
}

impl MsegChannelState {
    pub fn trigger(&mut self, plan: &MsegChannelPlan) {
        self.seg_idx = 0;
        self.seg_elapsed_sec = 0.0;
        let initial = plan.points[0].level;
        self.seg_start_level = initial;
        self.current_level = initial;
        self.released = false;
        self.finished = !plan.enabled;
    }

    pub fn note_off(&mut self, plan: &MsegChannelPlan) {
        if self.released || !plan.enabled {
            return;
        }
        self.released = true;
        if plan.loop_mode == MsegLoopMode::FreeLoop {
            return;
        }
        let count = (plan.point_count as usize).max(2);
        let rel = (plan.release_idx as usize).min(count - 1);
        if rel < count - 1 {
            self.seg_idx = rel;
            self.seg_elapsed_sec = 0.0;
            self.seg_start_level = self.current_level;
            self.finished = false;
        } else {
            self.finished = true;
        }
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn current_level(&self) -> f32 {
        self.current_level
    }

    pub fn next_sample(&mut self, plan: &MsegChannelPlan, dt_sec: f32, tempo_bpm: f32) -> f32 {
        if !plan.enabled {
            return 0.0;
        }
        if self.finished {
            return self.current_level;
        }
        let count = (plan.point_count as usize).max(2);
        let time_scale = if plan.tempo_sync {
            (tempo_bpm / 60.0).clamp(0.1, 10.0)
        } else {
            1.0
        };
        let step = dt_sec * time_scale;
        self.seg_elapsed_sec += step;

        let mut safety = 0;
        while safety < 64 {
            safety += 1;
            let next_idx = self.seg_idx + 1;
            if next_idx >= count {
                self.current_level = plan.points[count - 1].level;
                self.finished = true;
                break;
            }
            let p0 = plan.points[self.seg_idx];
            let p1 = plan.points[next_idx];
            let seg_dur = (p1.time_sec - p0.time_sec).max(1e-5);
            if self.seg_elapsed_sec < seg_dur {
                let u = (self.seg_elapsed_sec / seg_dur).clamp(0.0, 1.0);
                let shaped = apply_tension_curve(u, p0.tension);
                let level = self.seg_start_level + (p1.level - self.seg_start_level) * shaped;
                self.current_level = flush_denormal(level as f64) as f32;
                break;
            }
            self.seg_elapsed_sec -= seg_dur;
            self.seg_idx = next_idx;
            self.seg_start_level = p1.level;
            self.current_level = p1.level;

            let loop_end = (plan.loop_end_idx as usize).min(count - 1);
            let loop_start = (plan.loop_start_idx as usize).min(loop_end);
            match plan.loop_mode {
                MsegLoopMode::SustainLoop => {
                    if !self.released && self.seg_idx >= loop_end && loop_end > loop_start {
                        self.seg_idx = loop_start;
                        self.seg_start_level = plan.points[loop_start].level;
                        self.current_level = self.seg_start_level;
                    }
                }
                MsegLoopMode::FreeLoop => {
                    if self.seg_idx >= loop_end && loop_end > loop_start {
                        self.seg_idx = loop_start;
                        self.seg_start_level = plan.points[loop_start].level;
                        self.current_level = self.seg_start_level;
                    }
                }
                MsegLoopMode::OneShot => {
                    let rel = (plan.release_idx as usize).min(count - 1);
                    if !self.released && self.seg_idx >= rel && rel < count - 1 {
                        self.seg_elapsed_sec = 0.0;
                        break;
                    }
                }
            }
            if self.seg_idx >= count - 1 {
                self.finished = true;
                break;
            }
        }
        self.current_level
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MsegBankState {
    pub channels: [MsegChannelState; MSEG_CHANNEL_COUNT],
}

impl Default for MsegBankState {
    fn default() -> Self {
        Self {
            channels: [MsegChannelState::default(); MSEG_CHANNEL_COUNT],
        }
    }
}

impl MsegBankState {
    pub fn trigger_all(&mut self, plans: &[MsegChannelPlan; MSEG_CHANNEL_COUNT]) {
        for i in 0..MSEG_CHANNEL_COUNT {
            self.channels[i].trigger(&plans[i]);
        }
    }

    pub fn note_off_all(&mut self, plans: &[MsegChannelPlan; MSEG_CHANNEL_COUNT]) {
        for i in 0..MSEG_CHANNEL_COUNT {
            self.channels[i].note_off(&plans[i]);
        }
    }

    pub fn step_all(
        &mut self,
        plans: &[MsegChannelPlan; MSEG_CHANNEL_COUNT],
        dt_sec: f32,
        tempo_bpm: f32,
    ) -> [f32; MSEG_CHANNEL_COUNT] {
        let mut out = [0.0; MSEG_CHANNEL_COUNT];
        for i in 0..MSEG_CHANNEL_COUNT {
            out[i] = self.channels[i].next_sample(&plans[i], dt_sec, tempo_bpm);
        }
        out
    }
}

#[inline]
pub fn apply_tension_curve(u: f32, tension: f32) -> f32 {
    let uc = u.clamp(0.0, 1.0);
    let tc = tension.clamp(-1.0, 1.0);
    if tc.abs() < 1e-4 {
        return uc;
    }
    let k = tc * 4.0;
    let denom = k.exp() - 1.0;
    if denom.abs() < 1e-6 {
        uc
    } else {
        ((k * uc).exp() - 1.0) / denom
    }
}
