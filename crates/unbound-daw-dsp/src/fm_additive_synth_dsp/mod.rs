pub mod additive_rt;
pub mod mseg_rt;
pub mod operator_rt;
pub mod plan_dto;
pub mod telemetry;
pub mod voice_pool;

#[cfg(test)]
mod tests;

use std::f64::consts::TAU;

use crate::smoother::flush_denormal;

use operator_rt::BandlimitedTables;
use telemetry::TelemetryRecorder;
use voice_pool::{VoicePool, VoiceRenderContext};

pub use plan_dto::{
    ADDITIVE_HARMONIC_COUNT, AdditiveHarmonicPlan, BANDLIMITED_MIP_LEVELS, BANDLIMITED_TABLE_SIZE,
    FM_MAX_VOICES, FM_OPERATOR_COUNT, FmAdditiveCompiledPlan, FmModulationMode, FmOperatorPlan,
    FmRoutingMatrixPlan, LISSAJOUS_SCOPE_POINTS, MSEG_CHANNEL_COUNT, MSEG_MAX_POINTS,
    MsegChannelPlan, MsegLoopMode, MsegPoint, MsegTarget, OperatorFreqMode, OperatorWaveform,
    OversampleFactor,
};
pub use telemetry::FmAdditiveMeterSnapshot;

const EVENT_QUEUE_CAPACITY: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FmSynthEvent {
    NoteOn {
        note: u8,
        velocity: f32,
        sample_offset: usize,
    },
    NoteOff {
        note: u8,
        sample_offset: usize,
    },
    PitchBend {
        semitones: f32,
    },
    ModWheel {
        value: f32,
    },
    AllNotesOff,
}

#[derive(Clone, Copy, Debug)]
struct DcBlockerStereo {
    r: f64,
    x_prev_l: f64,
    y_prev_l: f64,
    x_prev_r: f64,
    y_prev_r: f64,
}

impl DcBlockerStereo {
    fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(8000.0);
        let r = (1.0 - (TAU * 5.0 / sr)).clamp(0.95, 0.9999);
        Self {
            r,
            x_prev_l: 0.0,
            y_prev_l: 0.0,
            x_prev_r: 0.0,
            y_prev_r: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev_l = 0.0;
        self.y_prev_l = 0.0;
        self.x_prev_r = 0.0;
        self.y_prev_r = 0.0;
    }

    #[inline]
    fn process(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let xl = if in_l.is_finite() { in_l as f64 } else { 0.0 };
        let xr = if in_r.is_finite() { in_r as f64 } else { 0.0 };
        let yl = flush_denormal(xl - self.x_prev_l + self.r * self.y_prev_l);
        let yr = flush_denormal(xr - self.x_prev_r + self.r * self.y_prev_r);
        self.x_prev_l = xl;
        self.y_prev_l = yl;
        self.x_prev_r = xr;
        self.y_prev_r = yr;
        (yl as f32, yr as f32)
    }
}

#[derive(Clone, Debug)]
pub struct FmAdditiveSynthEngine {
    sample_rate: f32,
    plan: FmAdditiveCompiledPlan,
    tables: BandlimitedTables,
    voice_pool: VoicePool,
    dc_blocker: DcBlockerStereo,
    telemetry: TelemetryRecorder,
    pitch_bend_semitones: f32,
    mod_wheel: f32,
    event_queue: [FmSynthEvent; EVENT_QUEUE_CAPACITY],
    event_count: usize,
}

impl FmAdditiveSynthEngine {
    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate.clamp(8000, 384000)) as f32;
        Self {
            sample_rate: sr,
            plan: FmAdditiveCompiledPlan::default().sanitized(),
            tables: BandlimitedTables::new(),
            voice_pool: VoicePool::default(),
            dc_blocker: DcBlockerStereo::new(sr as f64),
            telemetry: TelemetryRecorder::default(),
            pitch_bend_semitones: 0.0,
            mod_wheel: 0.0,
            event_queue: [FmSynthEvent::AllNotesOff; EVENT_QUEUE_CAPACITY],
            event_count: 0,
        }
    }

    pub fn load_plan(&mut self, plan: &FmAdditiveCompiledPlan) {
        self.plan = plan.sanitized();
    }

    pub fn reset(&mut self) {
        self.voice_pool.reset();
        self.dc_blocker.reset();
        self.telemetry.reset();
        self.pitch_bend_semitones = 0.0;
        self.mod_wheel = 0.0;
        self.event_count = 0;
    }

    pub fn push_event(&mut self, event: FmSynthEvent) {
        if self.event_count < EVENT_QUEUE_CAPACITY {
            self.event_queue[self.event_count] = event;
            self.event_count += 1;
        }
    }

    pub fn process_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len());
        if frames == 0 {
            self.event_count = 0;
            return;
        }

        let master_gain = 10.0_f32.powf(self.plan.master_gain_db / 20.0);
        let mut block_peak_l = 0.0_f32;
        let mut block_peak_r = 0.0_f32;
        let mut op_peaks = [0.0_f32; FM_OPERATOR_COUNT];
        let mut harmonic_accum = [0.0_f32; ADDITIVE_HARMONIC_COUNT];

        for i in 0..frames {
            for ev_idx in 0..self.event_count {
                let ev = self.event_queue[ev_idx];
                if event_sample_offset(ev) == i {
                    self.apply_event(ev);
                }
            }
            let (l, r) = self.render_frame(master_gain, &mut op_peaks, &mut harmonic_accum);
            out_l[i] = l;
            out_r[i] = r;
            block_peak_l = block_peak_l.max(l.abs());
            block_peak_r = block_peak_r.max(r.abs());
            self.telemetry.push_lissajous_sample(l, r);
        }

        for ev_idx in 0..self.event_count {
            let ev = self.event_queue[ev_idx];
            if event_sample_offset(ev) >= frames {
                self.apply_event(ev);
            }
        }
        self.event_count = 0;

        self.telemetry.finish_block(
            self.voice_pool.active_count(),
            block_peak_l,
            block_peak_r,
            &op_peaks,
            &harmonic_accum,
        );
    }

    pub fn process_offline(
        &mut self,
        events: &[FmSynthEvent],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = out_l.len().min(out_r.len());
        if frames == 0 {
            return;
        }

        let master_gain = 10.0_f32.powf(self.plan.master_gain_db / 20.0);
        let mut block_peak_l = 0.0_f32;
        let mut block_peak_r = 0.0_f32;
        let mut op_peaks = [0.0_f32; FM_OPERATOR_COUNT];
        let mut harmonic_accum = [0.0_f32; ADDITIVE_HARMONIC_COUNT];

        for i in 0..frames {
            for &ev in events {
                if event_sample_offset(ev) == i {
                    self.apply_event(ev);
                }
            }
            let (l, r) = self.render_frame(master_gain, &mut op_peaks, &mut harmonic_accum);
            out_l[i] = l;
            out_r[i] = r;
            block_peak_l = block_peak_l.max(l.abs());
            block_peak_r = block_peak_r.max(r.abs());
            self.telemetry.push_lissajous_sample(l, r);
        }

        for &ev in events {
            if event_sample_offset(ev) >= frames {
                self.apply_event(ev);
            }
        }

        self.telemetry.finish_block(
            self.voice_pool.active_count(),
            block_peak_l,
            block_peak_r,
            &op_peaks,
            &harmonic_accum,
        );
    }

    pub fn meter_snapshot(&self) -> FmAdditiveMeterSnapshot {
        self.telemetry.snapshot()
    }

    fn apply_event(&mut self, event: FmSynthEvent) {
        match event {
            FmSynthEvent::NoteOn {
                note,
                velocity,
                sample_offset: _,
            } => {
                let vel = if velocity.is_finite() {
                    velocity.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if vel <= 1e-6 {
                    self.voice_pool.note_off(&self.plan, note);
                } else {
                    self.voice_pool.note_on(
                        &self.plan,
                        note,
                        vel,
                        self.sample_rate,
                        self.pitch_bend_semitones,
                    );
                }
            }
            FmSynthEvent::NoteOff {
                note,
                sample_offset: _,
            } => {
                self.voice_pool.note_off(&self.plan, note);
            }
            FmSynthEvent::PitchBend { semitones } => {
                self.pitch_bend_semitones = if semitones.is_finite() {
                    semitones.clamp(-48.0, 48.0)
                } else {
                    0.0
                };
            }
            FmSynthEvent::ModWheel { value } => {
                self.mod_wheel = if value.is_finite() {
                    value.clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
            FmSynthEvent::AllNotesOff => {
                self.voice_pool.all_notes_off(&self.plan);
            }
        }
    }

    #[inline]
    fn render_frame(
        &mut self,
        master_gain: f32,
        op_peaks: &mut [f32; FM_OPERATOR_COUNT],
        harmonic_accum: &mut [f32; ADDITIVE_HARMONIC_COUNT],
    ) -> (f32, f32) {
        let (raw_l, raw_r) = self.voice_pool.render_sample(
            &self.tables,
            &self.plan,
            VoiceRenderContext {
                sample_rate: self.sample_rate,
                pitch_bend_semitones: self.pitch_bend_semitones,
                mod_wheel: self.mod_wheel,
            },
            op_peaks,
            harmonic_accum,
        );
        let (dc_l, dc_r) = self
            .dc_blocker
            .process(raw_l * master_gain, raw_r * master_gain);
        let out_l = soft_clip_clean(dc_l);
        let out_r = soft_clip_clean(dc_r);
        (out_l, out_r)
    }
}

#[inline]
fn event_sample_offset(event: FmSynthEvent) -> usize {
    match event {
        FmSynthEvent::NoteOn { sample_offset, .. }
        | FmSynthEvent::NoteOff { sample_offset, .. } => sample_offset,
        FmSynthEvent::PitchBend { .. }
        | FmSynthEvent::ModWheel { .. }
        | FmSynthEvent::AllNotesOff => 0,
    }
}

#[inline]
fn soft_clip_clean(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let y = if x.abs() <= 1.0 {
        x
    } else {
        x.signum() * (1.0 + (x.abs() - 1.0).tanh() * 0.25)
    };
    flush_denormal(y as f64) as f32
}
