use crate::BLOCK_FRAMES;
use crate::nodes::NoteSource;
use crate::simd_kernels::{SOA_MAX_VOICES, SoaVoiceBank};

pub const POLY_MAX_VOICES: usize = SOA_MAX_VOICES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waveform {
    Sine,
    Saw,
    Square,
    Triangle,
}

#[derive(Debug, Clone, Copy)]
pub struct SynthPolyParams {
    pub waveform: Waveform,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
    pub detune_cents: f64,
    pub gain: f64,
}

#[derive(Debug, Clone)]
pub struct SynthPoly {
    bank: SoaVoiceBank,
    sequence_pitches: [u64; 4],
}

impl SynthPoly {
    pub fn new(params: SynthPolyParams, sample_rate_hz: f64) -> Self {
        Self {
            bank: SoaVoiceBank::new(params, sample_rate_hz),
            sequence_pitches: [0; 4],
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.bank.active_voice_count()
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        self.bank.note_on(pitch, velocity, source);
        if source == NoteSource::Sequence {
            let word_idx = usize::from(pitch >> 6);
            let bit = 1_u64 << (pitch & 63);
            self.sequence_pitches[word_idx] |= bit;
        }
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        self.bank.note_off(pitch, source);
        if source == NoteSource::Sequence {
            let word_idx = usize::from(pitch >> 6);
            let bit = 1_u64 << (pitch & 63);
            self.sequence_pitches[word_idx] &= !bit;
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for (word_idx, word) in self.sequence_pitches.iter_mut().enumerate() {
            let mut bits = *word;
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                let pitch = ((word_idx << 6) | tz) as u8;
                self.bank.note_off(pitch, NoteSource::Sequence);
                bits &= bits - 1;
            }
            *word = 0;
        }
    }

    pub fn all_notes_off(&mut self) {
        self.bank.all_notes_off();
        self.sequence_pitches = [0; 4];
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        self.bank.hard_fade(fade_frames);
        self.sequence_pitches = [0; 4];
    }

    pub fn render_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        self.bank
            .render_block(&mut out_l[start..end], &mut out_r[start..end]);
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use assert_no_alloc::assert_no_alloc;

    use crate::nodes::midi_note_to_hz;

    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ScalarEnvStage {
        Idle,
        Attack,
        Decay,
        Sustain,
        Release,
        HardFade,
    }

    #[derive(Debug, Clone, Copy)]
    struct ScalarVoice {
        stage: ScalarEnvStage,
        pitch: u8,
        source: NoteSource,
        velocity_gain: f64,
        phase_l: f64,
        phase_r: f64,
        freq_l: f64,
        freq_r: f64,
        env: f64,
        hard_fade_step: f64,
        trigger_order: u64,
        release_order: u64,
    }

    impl ScalarVoice {
        const fn idle() -> Self {
            Self {
                stage: ScalarEnvStage::Idle,
                pitch: 0,
                source: NoteSource::Sequence,
                velocity_gain: 0.0,
                phase_l: 0.0,
                phase_r: 0.0,
                freq_l: 0.0,
                freq_r: 0.0,
                env: 0.0,
                hard_fade_step: 0.0,
                trigger_order: 0,
                release_order: 0,
            }
        }
    }

    struct ScalarSynthPolyRef {
        params: SynthPolyParams,
        sample_rate_hz: f64,
        voices: [ScalarVoice; POLY_MAX_VOICES],
        trigger_counter: u64,
        release_counter: u64,
    }

    impl ScalarSynthPolyRef {
        fn new(params: SynthPolyParams, sample_rate_hz: f64) -> Self {
            Self {
                params,
                sample_rate_hz,
                voices: [ScalarVoice::idle(); POLY_MAX_VOICES],
                trigger_counter: 0,
                release_counter: 0,
            }
        }

        fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
            let slot = self.select_voice_slot();
            self.trigger_counter = self.trigger_counter.wrapping_add(1);
            let base_hz = midi_note_to_hz(pitch);
            let half_detune = self.params.detune_cents * 0.5;
            let ratio_l = 2.0_f64.powf(-half_detune / 1200.0);
            let ratio_r = 2.0_f64.powf(half_detune / 1200.0);
            self.voices[slot] = ScalarVoice {
                stage: ScalarEnvStage::Attack,
                pitch,
                source,
                velocity_gain: f64::from(velocity) / 127.0,
                phase_l: 0.0,
                phase_r: 0.0,
                freq_l: base_hz * ratio_l,
                freq_r: base_hz * ratio_r,
                env: 0.0,
                hard_fade_step: 0.0,
                trigger_order: self.trigger_counter,
                release_order: 0,
            };
        }

        fn note_off(&mut self, pitch: u8, source: NoteSource) {
            for voice in &mut self.voices {
                if voice.pitch == pitch
                    && voice.source == source
                    && matches!(
                        voice.stage,
                        ScalarEnvStage::Attack | ScalarEnvStage::Decay | ScalarEnvStage::Sustain
                    )
                {
                    self.release_counter = self.release_counter.wrapping_add(1);
                    voice.stage = ScalarEnvStage::Release;
                    voice.release_order = self.release_counter;
                }
            }
        }

        fn release_sequence_notes(&mut self) {
            for voice in &mut self.voices {
                if voice.source == NoteSource::Sequence
                    && matches!(
                        voice.stage,
                        ScalarEnvStage::Attack | ScalarEnvStage::Decay | ScalarEnvStage::Sustain
                    )
                {
                    self.release_counter = self.release_counter.wrapping_add(1);
                    voice.stage = ScalarEnvStage::Release;
                    voice.release_order = self.release_counter;
                }
            }
        }

        fn all_notes_off(&mut self) {
            for voice in &mut self.voices {
                if matches!(
                    voice.stage,
                    ScalarEnvStage::Attack | ScalarEnvStage::Decay | ScalarEnvStage::Sustain
                ) {
                    self.release_counter = self.release_counter.wrapping_add(1);
                    voice.stage = ScalarEnvStage::Release;
                    voice.release_order = self.release_counter;
                }
            }
        }

        fn hard_fade(&mut self, fade_frames: usize) {
            let frames = fade_frames.max(1) as f64;
            for voice in &mut self.voices {
                if voice.stage != ScalarEnvStage::Idle {
                    voice.stage = ScalarEnvStage::HardFade;
                    voice.hard_fade_step = voice.env / frames;
                }
            }
        }

        fn render_range(
            &mut self,
            out_l: &mut [f64; BLOCK_FRAMES],
            out_r: &mut [f64; BLOCK_FRAMES],
            start: usize,
            end: usize,
        ) {
            out_l[start..end].fill(0.0);
            out_r[start..end].fill(0.0);

            let sr = self.sample_rate_hz;
            let attack_step = 1.0 / ((self.params.attack_ms.max(0.5) * 0.001) * sr).max(1.0);
            let decay_step = (1.0 - self.params.sustain).max(0.0)
                / ((self.params.decay_ms.max(1.0) * 0.001) * sr).max(1.0);
            let release_rate = 1.0 / ((self.params.release_ms.max(1.0) * 0.001) * sr).max(1.0);
            let sustain = self.params.sustain;
            let waveform = self.params.waveform;
            let gain = self.params.gain * 0.22;

            for voice in &mut self.voices {
                if voice.stage == ScalarEnvStage::Idle {
                    continue;
                }
                let inc_l = voice.freq_l / sr;
                let inc_r = voice.freq_r / sr;
                for i in start..end {
                    match voice.stage {
                        ScalarEnvStage::Idle => break,
                        ScalarEnvStage::Attack => {
                            voice.env += attack_step;
                            if voice.env >= 1.0 {
                                voice.env = 1.0;
                                voice.stage = ScalarEnvStage::Decay;
                            }
                        }
                        ScalarEnvStage::Decay => {
                            voice.env -= decay_step;
                            if voice.env <= sustain {
                                voice.env = sustain;
                                voice.stage = ScalarEnvStage::Sustain;
                            }
                        }
                        ScalarEnvStage::Sustain => {
                            voice.env = sustain;
                        }
                        ScalarEnvStage::Release => {
                            voice.env -= release_rate;
                            if voice.env <= 1e-6 {
                                voice.env = 0.0;
                                voice.stage = ScalarEnvStage::Idle;
                                break;
                            }
                        }
                        ScalarEnvStage::HardFade => {
                            voice.env -= voice.hard_fade_step;
                            if voice.env <= 1e-6 {
                                voice.env = 0.0;
                                voice.stage = ScalarEnvStage::Idle;
                                break;
                            }
                        }
                    }

                    let osc_l = eval_scalar_waveform(waveform, voice.phase_l);
                    let osc_r = eval_scalar_waveform(waveform, voice.phase_r);
                    voice.phase_l = (voice.phase_l + inc_l).fract();
                    voice.phase_r = (voice.phase_r + inc_r).fract();

                    let amp = voice.env * voice.velocity_gain * gain;
                    out_l[i] += osc_l * amp;
                    out_r[i] += osc_r * amp;
                }
            }
        }

        fn select_voice_slot(&self) -> usize {
            if let Some((idx, _)) = self
                .voices
                .iter()
                .enumerate()
                .find(|(_, v)| v.stage == ScalarEnvStage::Idle)
            {
                return idx;
            }
            if let Some((idx, _)) = self
                .voices
                .iter()
                .enumerate()
                .filter(|(_, v)| {
                    matches!(v.stage, ScalarEnvStage::Release | ScalarEnvStage::HardFade)
                })
                .min_by_key(|(_, v)| v.release_order)
            {
                return idx;
            }
            self.voices
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| v.trigger_order)
                .map_or(0, |(idx, _)| idx)
        }
    }

    fn eval_scalar_waveform(waveform: Waveform, phase: f64) -> f64 {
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

    fn assert_waveform_numerical_equivalence(waveform: Waveform) {
        let params = SynthPolyParams {
            waveform,
            attack_ms: 128.0 / 48.0,
            decay_ms: 12.0,
            sustain: 0.6,
            release_ms: 15.0,
            detune_cents: 12.0,
            gain: 0.85,
        };
        let sr = 48_000.0;
        let mut scalar = ScalarSynthPolyRef::new(params, sr);
        let mut simd = SynthPoly::new(params, sr);

        let seq_notes = [48_u8, 52, 55, 60, 64, 67];
        let live_notes = [71_u8, 74];
        for (idx, &pitch) in seq_notes.iter().enumerate() {
            let vel = 85 + (idx as u8) * 6;
            scalar.note_on(pitch, vel, NoteSource::Sequence);
            simd.note_on(pitch, vel, NoteSource::Sequence);
        }
        for (idx, &pitch) in live_notes.iter().enumerate() {
            let vel = 96 + (idx as u8) * 8;
            scalar.note_on(pitch, vel, NoteSource::Live);
            simd.note_on(pitch, vel, NoteSource::Live);
        }

        let mut max_diff = 0.0_f64;
        for block in 0..36 {
            if block == 10 {
                scalar.note_off(52, NoteSource::Sequence);
                simd.note_off(52, NoteSource::Sequence);
            }
            if block == 16 {
                scalar.release_sequence_notes();
                simd.release_sequence_notes();
            }
            if block == 24 {
                scalar.all_notes_off();
                simd.all_notes_off();
            }
            if block == 28 {
                scalar.note_on(62, 110, NoteSource::Live);
                simd.note_on(62, 110, NoteSource::Live);
            }
            if block == 30 {
                scalar.hard_fade(24);
                simd.hard_fade(24);
            }

            let mut s_l = [0.75_f64; BLOCK_FRAMES];
            let mut s_r = [-0.75_f64; BLOCK_FRAMES];
            let mut v_l = [0.75_f64; BLOCK_FRAMES];
            let mut v_r = [-0.75_f64; BLOCK_FRAMES];

            if block % 3 == 0 {
                scalar.render_range(&mut s_l, &mut s_r, 0, BLOCK_FRAMES);
                simd.render_range(&mut v_l, &mut v_r, 0, BLOCK_FRAMES);
            } else {
                scalar.render_range(&mut s_l, &mut s_r, 7, 73);
                simd.render_range(&mut v_l, &mut v_r, 7, 73);
                assert_eq!(v_l[0], 0.75);
                assert_eq!(v_r[0], -0.75);
                assert_eq!(v_l[127], 0.75);
                assert_eq!(v_r[127], -0.75);
                scalar.render_range(&mut s_l, &mut s_r, 73, BLOCK_FRAMES);
                simd.render_range(&mut v_l, &mut v_r, 73, BLOCK_FRAMES);
            }

            for i in 0..BLOCK_FRAMES {
                max_diff = max_diff
                    .max((s_l[i] - v_l[i]).abs())
                    .max((s_r[i] - v_r[i]).abs());
            }
        }

        assert!(
            max_diff < 1e-5,
            "waveform={waveform:?} max_diff={max_diff} exceeded 1e-5"
        );
    }

    #[test]
    fn simd_synth_poly_matches_scalar_reference_all_waveforms() {
        assert_waveform_numerical_equivalence(Waveform::Sine);
        assert_waveform_numerical_equivalence(Waveform::Saw);
        assert_waveform_numerical_equivalence(Waveform::Square);
        assert_waveform_numerical_equivalence(Waveform::Triangle);
    }

    #[test]
    fn synth_poly_voice_stealing_matches_scalar_reference() {
        let params = SynthPolyParams {
            waveform: Waveform::Saw,
            attack_ms: 4.0,
            decay_ms: 20.0,
            sustain: 0.65,
            release_ms: 40.0,
            detune_cents: 8.0,
            gain: 0.8,
        };
        let sr = 48_000.0;
        let mut scalar = ScalarSynthPolyRef::new(params, sr);
        let mut simd = SynthPoly::new(params, sr);

        for pitch in 48_u8..(48 + (POLY_MAX_VOICES as u8) + 4) {
            scalar.note_on(pitch, 100, NoteSource::Sequence);
            simd.note_on(pitch, 100, NoteSource::Sequence);
        }
        assert_eq!(simd.active_voice_count(), POLY_MAX_VOICES);

        scalar.note_off(52, NoteSource::Sequence);
        simd.note_off(52, NoteSource::Sequence);
        scalar.note_on(84, 115, NoteSource::Live);
        simd.note_on(84, 115, NoteSource::Live);
        assert_eq!(simd.active_voice_count(), POLY_MAX_VOICES);

        let mut max_diff = 0.0_f64;
        for _ in 0..16 {
            let mut s_l = [0.0_f64; BLOCK_FRAMES];
            let mut s_r = [0.0_f64; BLOCK_FRAMES];
            let mut v_l = [0.0_f64; BLOCK_FRAMES];
            let mut v_r = [0.0_f64; BLOCK_FRAMES];
            scalar.render_range(&mut s_l, &mut s_r, 0, BLOCK_FRAMES);
            simd.render_range(&mut v_l, &mut v_r, 0, BLOCK_FRAMES);
            for i in 0..BLOCK_FRAMES {
                max_diff = max_diff
                    .max((s_l[i] - v_l[i]).abs())
                    .max((s_r[i] - v_r[i]).abs());
            }
        }
        assert!(max_diff < 1e-5, "max_diff={max_diff} exceeded 1e-5");
    }

    #[test]
    fn synth_poly_render_range_is_zero_alloc() {
        let waveforms = [
            Waveform::Sine,
            Waveform::Saw,
            Waveform::Square,
            Waveform::Triangle,
        ];
        for waveform in waveforms {
            let params = SynthPolyParams {
                waveform,
                attack_ms: 4.0,
                decay_ms: 15.0,
                sustain: 0.65,
                release_ms: 20.0,
                detune_cents: 8.0,
                gain: 0.85,
            };
            let mut synth = SynthPoly::new(params, 48_000.0);
            let mut out_l = [0.0_f64; BLOCK_FRAMES];
            let mut out_r = [0.0_f64; BLOCK_FRAMES];
            let mut peak = 0.0_f64;
            let mut all_finite = true;

            assert_no_alloc(|| {
                for pitch in 48_u8..68_u8 {
                    let source = if pitch % 2 == 0 {
                        NoteSource::Sequence
                    } else {
                        NoteSource::Live
                    };
                    synth.note_on(pitch, 100, source);
                }
                let _ = synth.active_voice_count();
                for block in 0..24 {
                    if block == 6 {
                        synth.note_off(50, NoteSource::Sequence);
                    }
                    if block == 12 {
                        synth.release_sequence_notes();
                    }
                    if block == 16 {
                        synth.all_notes_off();
                    }
                    if block == 20 {
                        synth.hard_fade(16);
                    }
                    synth.render_range(&mut out_l, &mut out_r, 0, 53);
                    synth.render_range(&mut out_l, &mut out_r, 53, BLOCK_FRAMES);
                    for i in 0..BLOCK_FRAMES {
                        if !out_l[i].is_finite() || !out_r[i].is_finite() {
                            all_finite = false;
                        }
                        peak = peak.max(out_l[i].abs()).max(out_r[i].abs());
                    }
                }
            });

            assert!(
                all_finite,
                "waveform={waveform:?} produced non-finite sample"
            );
            assert!(peak > 1e-4, "waveform={waveform:?} peak={peak} too quiet");
        }
    }
}
