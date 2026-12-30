use std::f64::consts::TAU;

use crate::nodes::{NoteSource, SynthPolyParams, Waveform, midi_note_to_hz};
use crate::simd_kernels::block_smoother::SIMD_LANE_WIDTH;

pub const SOA_MAX_VOICES: usize = 16;

const RELEASE_STOP_EPS: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum VoiceEnvStage {
    Idle = 0,
    Attack = 1,
    Decay = 2,
    Sustain = 3,
    Release = 4,
    HardFade = 5,
}

#[derive(Debug, Clone)]
pub struct SoaVoiceBank {
    params: SynthPolyParams,
    sample_rate_hz: f64,
    inv_sr: f64,
    stage: [VoiceEnvStage; SOA_MAX_VOICES],
    pitch: [u8; SOA_MAX_VOICES],
    source: [NoteSource; SOA_MAX_VOICES],
    velocity_gain: [f64; SOA_MAX_VOICES],
    phase_l: [f64; SOA_MAX_VOICES],
    phase_r: [f64; SOA_MAX_VOICES],
    inc_l: [f64; SOA_MAX_VOICES],
    inc_r: [f64; SOA_MAX_VOICES],
    env: [f64; SOA_MAX_VOICES],
    hard_fade_step: [f64; SOA_MAX_VOICES],
    trigger_order: [u64; SOA_MAX_VOICES],
    release_order: [u64; SOA_MAX_VOICES],
    trigger_counter: u64,
    release_counter: u64,
}

impl SoaVoiceBank {
    pub fn new(params: SynthPolyParams, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(1.0);
        Self {
            params,
            sample_rate_hz: sr,
            inv_sr: 1.0 / sr,
            stage: [VoiceEnvStage::Idle; SOA_MAX_VOICES],
            pitch: [0; SOA_MAX_VOICES],
            source: [NoteSource::Sequence; SOA_MAX_VOICES],
            velocity_gain: [0.0; SOA_MAX_VOICES],
            phase_l: [0.0; SOA_MAX_VOICES],
            phase_r: [0.0; SOA_MAX_VOICES],
            inc_l: [0.0; SOA_MAX_VOICES],
            inc_r: [0.0; SOA_MAX_VOICES],
            env: [0.0; SOA_MAX_VOICES],
            hard_fade_step: [0.0; SOA_MAX_VOICES],
            trigger_order: [0; SOA_MAX_VOICES],
            release_order: [0; SOA_MAX_VOICES],
            trigger_counter: 0,
            release_counter: 0,
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.stage
            .iter()
            .filter(|&&s| s != VoiceEnvStage::Idle)
            .count()
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        let slot = self.select_voice_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let base_hz = midi_note_to_hz(pitch);
        let half_detune = self.params.detune_cents * 0.5;
        let ratio_l = 2.0_f64.powf(-half_detune / 1200.0);
        let ratio_r = 2.0_f64.powf(half_detune / 1200.0);
        self.stage[slot] = VoiceEnvStage::Attack;
        self.pitch[slot] = pitch;
        self.source[slot] = source;
        self.velocity_gain[slot] = f64::from(velocity) / 127.0;
        self.phase_l[slot] = 0.0;
        self.phase_r[slot] = 0.0;
        self.inc_l[slot] = base_hz * ratio_l * self.inv_sr;
        self.inc_r[slot] = base_hz * ratio_r * self.inv_sr;
        self.env[slot] = 0.0;
        self.hard_fade_step[slot] = 0.0;
        self.trigger_order[slot] = self.trigger_counter;
        self.release_order[slot] = 0;
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        for slot in 0..SOA_MAX_VOICES {
            if self.pitch[slot] == pitch
                && self.source[slot] == source
                && matches!(
                    self.stage[slot],
                    VoiceEnvStage::Attack | VoiceEnvStage::Decay | VoiceEnvStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                self.stage[slot] = VoiceEnvStage::Release;
                self.release_order[slot] = self.release_counter;
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for slot in 0..SOA_MAX_VOICES {
            if self.source[slot] == NoteSource::Sequence
                && matches!(
                    self.stage[slot],
                    VoiceEnvStage::Attack | VoiceEnvStage::Decay | VoiceEnvStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                self.stage[slot] = VoiceEnvStage::Release;
                self.release_order[slot] = self.release_counter;
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for slot in 0..SOA_MAX_VOICES {
            if matches!(
                self.stage[slot],
                VoiceEnvStage::Attack | VoiceEnvStage::Decay | VoiceEnvStage::Sustain
            ) {
                self.release_counter = self.release_counter.wrapping_add(1);
                self.stage[slot] = VoiceEnvStage::Release;
                self.release_order[slot] = self.release_counter;
            }
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        let frames = fade_frames.max(1) as f64;
        for slot in 0..SOA_MAX_VOICES {
            if self.stage[slot] != VoiceEnvStage::Idle {
                self.stage[slot] = VoiceEnvStage::HardFade;
                self.hard_fade_step[slot] = self.env[slot] / frames;
            }
        }
    }

    pub fn render_block(&mut self, out_l: &mut [f64], out_r: &mut [f64]) {
        let len = out_l.len().min(out_r.len());
        let out_l = &mut out_l[..len];
        let out_r = &mut out_r[..len];
        out_l.fill(0.0);
        out_r.fill(0.0);

        let sr = self.sample_rate_hz;
        let attack_step = 1.0 / ((self.params.attack_ms.max(0.5) * 0.001) * sr).max(1.0);
        let decay_step = (1.0 - self.params.sustain).max(0.0)
            / ((self.params.decay_ms.max(1.0) * 0.001) * sr).max(1.0);
        let release_rate = 1.0 / ((self.params.release_ms.max(1.0) * 0.001) * sr).max(1.0);
        let sustain = self.params.sustain;
        let waveform = self.params.waveform;
        let gain = self.params.gain * 0.22;

        for slot in 0..SOA_MAX_VOICES {
            if self.stage[slot] == VoiceEnvStage::Idle {
                continue;
            }
            let inc_l = self.inc_l[slot];
            let inc_r = self.inc_r[slot];
            let vel_gain = self.velocity_gain[slot] * gain;
            let hard_step = self.hard_fade_step[slot];
            let mut phase_l = self.phase_l[slot];
            let mut phase_r = self.phase_r[slot];
            let mut env = self.env[slot];
            let mut stage = self.stage[slot];
            let mut cursor = 0usize;

            while cursor < len && stage != VoiceEnvStage::Idle {
                let rem = len - cursor;
                match stage {
                    VoiceEnvStage::Idle => break,
                    VoiceEnvStage::Attack => {
                        let gap = 1.0 - env;
                        if gap <= attack_step {
                            env = 1.0;
                            stage = VoiceEnvStage::Decay;
                            render_single_sample(
                                waveform,
                                &mut out_l[cursor],
                                &mut out_r[cursor],
                                &mut phase_l,
                                &mut phase_r,
                                inc_l,
                                inc_r,
                                env * vel_gain,
                            );
                            cursor += 1;
                        } else {
                            let steps = ((gap / attack_step).floor() as usize).max(1).min(rem);
                            let seg_end = cursor + steps;
                            render_segment_linear_env(
                                waveform,
                                &mut out_l[cursor..seg_end],
                                &mut out_r[cursor..seg_end],
                                &mut phase_l,
                                &mut phase_r,
                                inc_l,
                                inc_r,
                                env + attack_step,
                                attack_step,
                                vel_gain,
                            );
                            env += attack_step * (steps as f64);
                            if env >= 1.0 {
                                env = 1.0;
                                stage = VoiceEnvStage::Decay;
                            }
                            cursor = seg_end;
                        }
                    }
                    VoiceEnvStage::Decay => {
                        if decay_step <= 0.0 || env <= sustain {
                            env = sustain;
                            stage = VoiceEnvStage::Sustain;
                            render_single_sample(
                                waveform,
                                &mut out_l[cursor],
                                &mut out_r[cursor],
                                &mut phase_l,
                                &mut phase_r,
                                inc_l,
                                inc_r,
                                env * vel_gain,
                            );
                            cursor += 1;
                        } else {
                            let gap = env - sustain;
                            if gap <= decay_step {
                                env = sustain;
                                stage = VoiceEnvStage::Sustain;
                                render_single_sample(
                                    waveform,
                                    &mut out_l[cursor],
                                    &mut out_r[cursor],
                                    &mut phase_l,
                                    &mut phase_r,
                                    inc_l,
                                    inc_r,
                                    env * vel_gain,
                                );
                                cursor += 1;
                            } else {
                                let steps = ((gap / decay_step).floor() as usize).max(1).min(rem);
                                let seg_end = cursor + steps;
                                render_segment_linear_env(
                                    waveform,
                                    &mut out_l[cursor..seg_end],
                                    &mut out_r[cursor..seg_end],
                                    &mut phase_l,
                                    &mut phase_r,
                                    inc_l,
                                    inc_r,
                                    env - decay_step,
                                    -decay_step,
                                    vel_gain,
                                );
                                env -= decay_step * (steps as f64);
                                if env <= sustain {
                                    env = sustain;
                                    stage = VoiceEnvStage::Sustain;
                                }
                                cursor = seg_end;
                            }
                        }
                    }
                    VoiceEnvStage::Sustain => {
                        env = sustain;
                        render_segment_const_env(
                            waveform,
                            &mut out_l[cursor..len],
                            &mut out_r[cursor..len],
                            &mut phase_l,
                            &mut phase_r,
                            inc_l,
                            inc_r,
                            env * vel_gain,
                        );
                        cursor = len;
                    }
                    VoiceEnvStage::Release => {
                        let gap = env - RELEASE_STOP_EPS;
                        if gap <= release_rate {
                            env = 0.0;
                            stage = VoiceEnvStage::Idle;
                            break;
                        }
                        let steps = ((gap / release_rate).floor() as usize).min(rem);
                        if steps == 0 {
                            env = 0.0;
                            stage = VoiceEnvStage::Idle;
                            break;
                        }
                        let seg_end = cursor + steps;
                        render_segment_linear_env(
                            waveform,
                            &mut out_l[cursor..seg_end],
                            &mut out_r[cursor..seg_end],
                            &mut phase_l,
                            &mut phase_r,
                            inc_l,
                            inc_r,
                            env - release_rate,
                            -release_rate,
                            vel_gain,
                        );
                        env -= release_rate * (steps as f64);
                        cursor = seg_end;
                        if cursor < len && env - release_rate <= RELEASE_STOP_EPS {
                            env = 0.0;
                            stage = VoiceEnvStage::Idle;
                            break;
                        }
                    }
                    VoiceEnvStage::HardFade => {
                        if hard_step <= 0.0 {
                            if env <= RELEASE_STOP_EPS {
                                env = 0.0;
                                stage = VoiceEnvStage::Idle;
                                break;
                            }
                            render_segment_const_env(
                                waveform,
                                &mut out_l[cursor..len],
                                &mut out_r[cursor..len],
                                &mut phase_l,
                                &mut phase_r,
                                inc_l,
                                inc_r,
                                env * vel_gain,
                            );
                            cursor = len;
                        } else {
                            let gap = env - RELEASE_STOP_EPS;
                            if gap <= hard_step {
                                env = 0.0;
                                stage = VoiceEnvStage::Idle;
                                break;
                            }
                            let steps = ((gap / hard_step).floor() as usize).min(rem);
                            if steps == 0 {
                                env = 0.0;
                                stage = VoiceEnvStage::Idle;
                                break;
                            }
                            let seg_end = cursor + steps;
                            render_segment_linear_env(
                                waveform,
                                &mut out_l[cursor..seg_end],
                                &mut out_r[cursor..seg_end],
                                &mut phase_l,
                                &mut phase_r,
                                inc_l,
                                inc_r,
                                env - hard_step,
                                -hard_step,
                                vel_gain,
                            );
                            env -= hard_step * (steps as f64);
                            cursor = seg_end;
                            if cursor < len && env - hard_step <= RELEASE_STOP_EPS {
                                env = 0.0;
                                stage = VoiceEnvStage::Idle;
                                break;
                            }
                        }
                    }
                }
            }

            self.phase_l[slot] = phase_l;
            self.phase_r[slot] = phase_r;
            self.env[slot] = env;
            self.stage[slot] = stage;
        }
    }

    fn select_voice_slot(&self) -> usize {
        for (slot, &stage) in self.stage.iter().enumerate() {
            if stage == VoiceEnvStage::Idle {
                return slot;
            }
        }
        let mut best_release: Option<(usize, u64)> = None;
        for slot in 0..SOA_MAX_VOICES {
            if matches!(
                self.stage[slot],
                VoiceEnvStage::Release | VoiceEnvStage::HardFade
            ) {
                let order = self.release_order[slot];
                if best_release.is_none_or(|(_, best)| order < best) {
                    best_release = Some((slot, order));
                }
            }
        }
        if let Some((slot, _)) = best_release {
            return slot;
        }
        let mut oldest_slot = 0usize;
        let mut oldest_order = self.trigger_order[0];
        for (slot, &order) in self.trigger_order.iter().enumerate().skip(1) {
            if order < oldest_order {
                oldest_order = order;
                oldest_slot = slot;
            }
        }
        oldest_slot
    }
}

#[inline]
fn wrap_unit(x: f64) -> f64 {
    x - x.floor()
}

#[inline]
fn eval_wave_scalar(waveform: Waveform, phase: f64) -> f64 {
    match waveform {
        Waveform::Sine => (TAU * phase).sin(),
        Waveform::Saw => 2.0 * phase - 1.0,
        Waveform::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Waveform::Triangle => {
            if phase < 0.5 {
                4.0 * phase - 1.0
            } else {
                3.0 - 4.0 * phase
            }
        }
    }
}

#[inline]
#[expect(clippy::too_many_arguments)]
fn render_single_sample(
    waveform: Waveform,
    out_l: &mut f64,
    out_r: &mut f64,
    phase_l: &mut f64,
    phase_r: &mut f64,
    inc_l: f64,
    inc_r: f64,
    amp: f64,
) {
    let ol = eval_wave_scalar(waveform, *phase_l);
    let or = eval_wave_scalar(waveform, *phase_r);
    *phase_l = wrap_unit(*phase_l + inc_l);
    *phase_r = wrap_unit(*phase_r + inc_r);
    *out_l += ol * amp;
    *out_r += or * amp;
}

#[inline]
#[expect(clippy::too_many_arguments)]
fn render_segment_const_env(
    waveform: Waveform,
    out_l: &mut [f64],
    out_r: &mut [f64],
    phase_l: &mut f64,
    phase_r: &mut f64,
    inc_l: f64,
    inc_r: f64,
    amp: f64,
) {
    render_segment_linear_env(
        waveform, out_l, out_r, phase_l, phase_r, inc_l, inc_r, amp, 0.0, 1.0,
    );
}

#[inline]
#[expect(clippy::too_many_arguments)]
fn render_segment_linear_env(
    waveform: Waveform,
    out_l: &mut [f64],
    out_r: &mut [f64],
    phase_l: &mut f64,
    phase_r: &mut f64,
    inc_l: f64,
    inc_r: f64,
    env_start: f64,
    env_step: f64,
    scale: f64,
) {
    let amp_start = env_start * scale;
    let amp_step = env_step * scale;
    match waveform {
        Waveform::Saw => render_saw_vec(
            out_l, out_r, phase_l, phase_r, inc_l, inc_r, amp_start, amp_step,
        ),
        Waveform::Square => render_square_vec(
            out_l, out_r, phase_l, phase_r, inc_l, inc_r, amp_start, amp_step,
        ),
        Waveform::Triangle => render_triangle_vec(
            out_l, out_r, phase_l, phase_r, inc_l, inc_r, amp_start, amp_step,
        ),
        Waveform::Sine => render_sine_vec(
            out_l, out_r, phase_l, phase_r, inc_l, inc_r, amp_start, amp_step,
        ),
    }
}

#[inline]
#[expect(clippy::too_many_arguments)]
fn render_saw_vec(
    out_l: &mut [f64],
    out_r: &mut [f64],
    phase_l: &mut f64,
    phase_r: &mut f64,
    inc_l: f64,
    inc_r: f64,
    amp_start: f64,
    amp_step: f64,
) {
    let mut pl = *phase_l;
    let mut pr = *phase_r;
    let mut amp_base = amp_start;
    let offsets = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let step_l_chunk = inc_l * (SIMD_LANE_WIDTH as f64);
    let step_r_chunk = inc_r * (SIMD_LANE_WIDTH as f64);
    let amp_chunk = amp_step * (SIMD_LANE_WIDTH as f64);

    let (chunks_l, rem_l) = out_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (chunks_r, rem_r) = out_r.as_chunks_mut::<SIMD_LANE_WIDTH>();
    for (cl, cr) in chunks_l.iter_mut().zip(chunks_r.iter_mut()) {
        for lane in 0..SIMD_LANE_WIDTH {
            let k = offsets[lane];
            let p_l = wrap_unit(pl + inc_l * k);
            let p_r = wrap_unit(pr + inc_r * k);
            let amp = amp_base + amp_step * k;
            cl[lane] += (2.0 * p_l - 1.0) * amp;
            cr[lane] += (2.0 * p_r - 1.0) * amp;
        }
        pl = wrap_unit(pl + step_l_chunk);
        pr = wrap_unit(pr + step_r_chunk);
        amp_base += amp_chunk;
    }
    for (l_slot, r_slot) in rem_l.iter_mut().zip(rem_r.iter_mut()) {
        *l_slot += (2.0 * pl - 1.0) * amp_base;
        *r_slot += (2.0 * pr - 1.0) * amp_base;
        pl = wrap_unit(pl + inc_l);
        pr = wrap_unit(pr + inc_r);
        amp_base += amp_step;
    }
    *phase_l = pl;
    *phase_r = pr;
}

#[inline]
#[expect(clippy::too_many_arguments)]
fn render_square_vec(
    out_l: &mut [f64],
    out_r: &mut [f64],
    phase_l: &mut f64,
    phase_r: &mut f64,
    inc_l: f64,
    inc_r: f64,
    amp_start: f64,
    amp_step: f64,
) {
    let mut pl = *phase_l;
    let mut pr = *phase_r;
    let mut amp_base = amp_start;
    let offsets = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let step_l_chunk = inc_l * (SIMD_LANE_WIDTH as f64);
    let step_r_chunk = inc_r * (SIMD_LANE_WIDTH as f64);
    let amp_chunk = amp_step * (SIMD_LANE_WIDTH as f64);

    let (chunks_l, rem_l) = out_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (chunks_r, rem_r) = out_r.as_chunks_mut::<SIMD_LANE_WIDTH>();
    for (cl, cr) in chunks_l.iter_mut().zip(chunks_r.iter_mut()) {
        for lane in 0..SIMD_LANE_WIDTH {
            let k = offsets[lane];
            let p_l = wrap_unit(pl + inc_l * k);
            let p_r = wrap_unit(pr + inc_r * k);
            let amp = amp_base + amp_step * k;
            let ol = if p_l < 0.5 { 1.0 } else { -1.0 };
            let or = if p_r < 0.5 { 1.0 } else { -1.0 };
            cl[lane] += ol * amp;
            cr[lane] += or * amp;
        }
        pl = wrap_unit(pl + step_l_chunk);
        pr = wrap_unit(pr + step_r_chunk);
        amp_base += amp_chunk;
    }
    for (l_slot, r_slot) in rem_l.iter_mut().zip(rem_r.iter_mut()) {
        let ol = if pl < 0.5 { 1.0 } else { -1.0 };
        let or = if pr < 0.5 { 1.0 } else { -1.0 };
        *l_slot += ol * amp_base;
        *r_slot += or * amp_base;
        pl = wrap_unit(pl + inc_l);
        pr = wrap_unit(pr + inc_r);
        amp_base += amp_step;
    }
    *phase_l = pl;
    *phase_r = pr;
}

#[inline]
#[expect(clippy::too_many_arguments)]
fn render_triangle_vec(
    out_l: &mut [f64],
    out_r: &mut [f64],
    phase_l: &mut f64,
    phase_r: &mut f64,
    inc_l: f64,
    inc_r: f64,
    amp_start: f64,
    amp_step: f64,
) {
    let mut pl = *phase_l;
    let mut pr = *phase_r;
    let mut amp_base = amp_start;
    let offsets = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let step_l_chunk = inc_l * (SIMD_LANE_WIDTH as f64);
    let step_r_chunk = inc_r * (SIMD_LANE_WIDTH as f64);
    let amp_chunk = amp_step * (SIMD_LANE_WIDTH as f64);

    let (chunks_l, rem_l) = out_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (chunks_r, rem_r) = out_r.as_chunks_mut::<SIMD_LANE_WIDTH>();
    for (cl, cr) in chunks_l.iter_mut().zip(chunks_r.iter_mut()) {
        for lane in 0..SIMD_LANE_WIDTH {
            let k = offsets[lane];
            let p_l = wrap_unit(pl + inc_l * k);
            let p_r = wrap_unit(pr + inc_r * k);
            let amp = amp_base + amp_step * k;
            let ol = 1.0 - 4.0 * (p_l - 0.5).abs();
            let or = 1.0 - 4.0 * (p_r - 0.5).abs();
            cl[lane] += ol * amp;
            cr[lane] += or * amp;
        }
        pl = wrap_unit(pl + step_l_chunk);
        pr = wrap_unit(pr + step_r_chunk);
        amp_base += amp_chunk;
    }
    for (l_slot, r_slot) in rem_l.iter_mut().zip(rem_r.iter_mut()) {
        let ol = 1.0 - 4.0 * (pl - 0.5).abs();
        let or = 1.0 - 4.0 * (pr - 0.5).abs();
        *l_slot += ol * amp_base;
        *r_slot += or * amp_base;
        pl = wrap_unit(pl + inc_l);
        pr = wrap_unit(pr + inc_r);
        amp_base += amp_step;
    }
    *phase_l = pl;
    *phase_r = pr;
}

#[inline]
#[expect(clippy::too_many_arguments)]
fn render_sine_vec(
    out_l: &mut [f64],
    out_r: &mut [f64],
    phase_l: &mut f64,
    phase_r: &mut f64,
    inc_l: f64,
    inc_r: f64,
    amp_start: f64,
    amp_step: f64,
) {
    let mut pl = *phase_l;
    let mut pr = *phase_r;
    let mut amp_base = amp_start;
    let offsets = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let step_l_chunk = inc_l * (SIMD_LANE_WIDTH as f64);
    let step_r_chunk = inc_r * (SIMD_LANE_WIDTH as f64);
    let amp_chunk = amp_step * (SIMD_LANE_WIDTH as f64);

    let mut cos_l_tab = [0.0_f64; SIMD_LANE_WIDTH];
    let mut sin_l_tab = [0.0_f64; SIMD_LANE_WIDTH];
    let mut cos_r_tab = [0.0_f64; SIMD_LANE_WIDTH];
    let mut sin_r_tab = [0.0_f64; SIMD_LANE_WIDTH];
    let wl = TAU * inc_l;
    let wr = TAU * inc_r;
    for lane in 0..SIMD_LANE_WIDTH {
        let k = offsets[lane];
        let (sl, cl) = (wl * k).sin_cos();
        let (sr, cr) = (wr * k).sin_cos();
        sin_l_tab[lane] = sl;
        cos_l_tab[lane] = cl;
        sin_r_tab[lane] = sr;
        cos_r_tab[lane] = cr;
    }

    let (chunks_l, rem_l) = out_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (chunks_r, rem_r) = out_r.as_chunks_mut::<SIMD_LANE_WIDTH>();
    for (cl, cr) in chunks_l.iter_mut().zip(chunks_r.iter_mut()) {
        let (s0_l, c0_l) = (TAU * pl).sin_cos();
        let (s0_r, c0_r) = (TAU * pr).sin_cos();
        for lane in 0..SIMD_LANE_WIDTH {
            let amp = amp_base + amp_step * offsets[lane];
            let ol = s0_l * cos_l_tab[lane] + c0_l * sin_l_tab[lane];
            let or = s0_r * cos_r_tab[lane] + c0_r * sin_r_tab[lane];
            cl[lane] += ol * amp;
            cr[lane] += or * amp;
        }
        pl = wrap_unit(pl + step_l_chunk);
        pr = wrap_unit(pr + step_r_chunk);
        amp_base += amp_chunk;
    }
    for (l_slot, r_slot) in rem_l.iter_mut().zip(rem_r.iter_mut()) {
        *l_slot += (TAU * pl).sin() * amp_base;
        *r_slot += (TAU * pr).sin() * amp_base;
        pl = wrap_unit(pl + inc_l);
        pr = wrap_unit(pr + inc_r);
        amp_base += amp_step;
    }
    *phase_l = pl;
    *phase_r = pr;
}

#[cfg(test)]
mod tests {
    use assert_no_alloc::assert_no_alloc;

    use crate::BLOCK_FRAMES;
    use crate::nodes::SynthPoly;

    use super::*;

    fn assert_waveform_parity(waveform: Waveform) {
        let params = SynthPolyParams {
            waveform,
            attack_ms: 4.0,
            decay_ms: 12.0,
            sustain: 0.6,
            release_ms: 15.0,
            detune_cents: 12.0,
            gain: 0.85,
        };
        let sr = 48_000.0;
        let mut scalar = SynthPoly::new(params, sr);
        let mut soa = SoaVoiceBank::new(params, sr);

        let notes = [48_u8, 52, 55, 60, 64, 67, 71, 74];
        for (idx, &pitch) in notes.iter().enumerate() {
            let vel = 80 + (idx as u8) * 5;
            scalar.note_on(pitch, vel, NoteSource::Sequence);
            soa.note_on(pitch, vel, NoteSource::Sequence);
        }

        let mut max_diff = 0.0_f64;
        for block in 0..40 {
            if block == 20 {
                for &pitch in &notes[..4] {
                    scalar.note_off(pitch, NoteSource::Sequence);
                    soa.note_off(pitch, NoteSource::Sequence);
                }
            }
            if block == 30 {
                scalar.hard_fade(32);
                soa.hard_fade(32);
            }

            let mut s_l = [0.0_f64; BLOCK_FRAMES];
            let mut s_r = [0.0_f64; BLOCK_FRAMES];
            scalar.render_range(&mut s_l, &mut s_r, 0, 64);

            let mut v_l = [0.0_f64; 64];
            let mut v_r = [0.0_f64; 64];
            assert_no_alloc(|| {
                soa.render_block(&mut v_l, &mut v_r);
            });

            for i in 0..64 {
                max_diff = max_diff
                    .max((s_l[i] - v_l[i]).abs())
                    .max((s_r[i] - v_r[i]).abs());
            }
        }
        assert!(
            max_diff <= 1e-6,
            "waveform={waveform:?} max_diff={max_diff}"
        );
    }

    #[test]
    fn all_waveforms_match_scalar_synth_poly_within_1e_6() {
        assert_waveform_parity(Waveform::Sine);
        assert_waveform_parity(Waveform::Saw);
        assert_waveform_parity(Waveform::Square);
        assert_waveform_parity(Waveform::Triangle);
    }
}
