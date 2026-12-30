use super::pickup_stage::{PickupNonlinearityStage, PickupSwitchFilter};
use super::preamp_tremolo::PreampTremoloStage;
use super::tine_voice::TineVoiceBank;
use super::{
    EPNO_DSP_HARMONIC_BINS, ElectricPianoMeterSnapshot, ElectricPianoRtParams, sanitize_params,
};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;

fn sanitize_sample_rate(sample_rate_hz: f32) -> f64 {
    let sr = f64::from(sample_rate_hz);
    if sr.is_finite() && sr > 0.0 {
        sr.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
    } else {
        DEFAULT_SAMPLE_RATE_HZ
    }
}

fn sanitize_f32_sample(value: f64) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let out = value as f32;
    if out.is_finite() && !out.is_subnormal() {
        out
    } else {
        0.0
    }
}

pub struct ElectricPianoDspEngine {
    params: ElectricPianoRtParams,
    voice_bank: TineVoiceBank,
    pickup_nl: PickupNonlinearityStage,
    pickup_filter: PickupSwitchFilter,
    preamp_tremolo: PreampTremoloStage,
    last_meter: ElectricPianoMeterSnapshot,
}

impl ElectricPianoDspEngine {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        Self {
            params: sanitize_params(ElectricPianoRtParams::default()),
            voice_bank: TineVoiceBank::new(sr),
            pickup_nl: PickupNonlinearityStage::new(sr),
            pickup_filter: PickupSwitchFilter::new(sr),
            preamp_tremolo: PreampTremoloStage::new(sr),
            last_meter: ElectricPianoMeterSnapshot::default(),
        }
    }

    pub fn reset(&mut self) {
        self.voice_bank.reset();
        self.pickup_nl.reset();
        self.pickup_filter.reset();
        self.preamp_tremolo.reset();
        self.last_meter = ElectricPianoMeterSnapshot::default();
    }

    pub fn set_params(&mut self, params: ElectricPianoRtParams) {
        self.params = sanitize_params(params);
    }

    pub fn note_on(&mut self, midi_note: u8, velocity: f32) {
        self.voice_bank.note_on(midi_note, velocity, &self.params);
    }

    pub fn note_off(&mut self, midi_note: u8) {
        self.voice_bank.note_off(midi_note, &self.params);
    }

    pub fn set_sustain_pedal(&mut self, down: bool) {
        self.voice_bank.set_sustain_pedal(down, &self.params);
    }

    pub fn process_block(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> ElectricPianoMeterSnapshot {
        let frames = out_l.len().min(out_r.len());
        self.process_frames(out_l, out_r, frames)
    }

    pub fn render_offline(
        &mut self,
        frames: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> ElectricPianoMeterSnapshot {
        let count = frames.min(out_l.len()).min(out_r.len());
        self.process_frames(out_l, out_r, count)
    }

    pub fn meter_snapshot(&self) -> ElectricPianoMeterSnapshot {
        self.last_meter
    }

    fn process_frames(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
        frames: usize,
    ) -> ElectricPianoMeterSnapshot {
        if frames == 0 {
            return self.last_meter;
        }

        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        let mut max_disp = 0.0_f64;
        let mut harmonic_peaks = [0.0_f64; EPNO_DSP_HARMONIC_BINS];

        for (dst_l, dst_r) in out_l.iter_mut().zip(out_r.iter_mut()).take(frames) {
            let voice = self.voice_bank.process_sample(&self.params);
            let (nl_l, nl_r) = self
                .pickup_nl
                .process_sample(voice.left, voice.right, &self.params);
            let (sw_l, sw_r) = self.pickup_filter.process_sample(nl_l, nl_r, &self.params);
            let (fin_l, fin_r) = self.preamp_tremolo.process_sample(sw_l, sw_r, &self.params);

            let s_l = sanitize_f32_sample(fin_l);
            let s_r = sanitize_f32_sample(fin_r);
            *dst_l = s_l;
            *dst_r = s_r;

            peak_l = peak_l.max(s_l.abs());
            peak_r = peak_r.max(s_r.abs());
            if voice.displacement.abs() > max_disp.abs() {
                max_disp = voice.displacement;
            }
            for (dst, &val) in harmonic_peaks.iter_mut().zip(voice.harmonic_bins.iter()) {
                if val > *dst {
                    *dst = val;
                }
            }
        }

        let mut harmonic_levels = [0.0_f32; EPNO_DSP_HARMONIC_BINS];
        for (dst, &val) in harmonic_levels.iter_mut().zip(harmonic_peaks.iter()) {
            *dst = sanitize_f32_sample(val.clamp(0.0, 1.0));
        }

        let snapshot = ElectricPianoMeterSnapshot {
            tine_displacement: sanitize_f32_sample(max_disp.clamp(-2.0, 2.0)),
            harmonic_levels,
            tremolo_phase_rad: self.preamp_tremolo.tremolo_phase_rad(),
            active_voices: self.voice_bank.active_voice_count(),
            bark_intensity: self.pickup_nl.bark_intensity(),
            output_peak_l: sanitize_f32_sample(f64::from(peak_l)),
            output_peak_r: sanitize_f32_sample(f64::from(peak_r)),
        };
        self.last_meter = snapshot;
        snapshot
    }
}
