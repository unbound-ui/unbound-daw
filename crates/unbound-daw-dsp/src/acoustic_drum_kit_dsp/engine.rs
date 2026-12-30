use super::cymbal_hihat::CymbalHiHatVoice;
use super::membrane_shell::MembraneShellVoice;
use super::mic_bleed_mixer::MultiMicBleedMixer;
use super::snare_wires::SnareWireResonator;
use super::{
    AcousticDrumDspParams, AcousticDrumMeterSnapshot, DrumHitEvent, flush_denormal, sanitize_range,
};

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;

pub struct AcousticDrumKitDsp {
    sample_rate_hz: f32,
    meter_decay_coeff: f32,
    params: AcousticDrumDspParams,
    kick: MembraneShellVoice,
    snare: MembraneShellVoice,
    hihat: CymbalHiHatVoice,
    high_tom: MembraneShellVoice,
    mid_tom: MembraneShellVoice,
    floor_tom: MembraneShellVoice,
    crash: CymbalHiHatVoice,
    ride: CymbalHiHatVoice,
    snare_wires: SnareWireResonator,
    mixer: MultiMicBleedMixer,
    meter: AcousticDrumMeterSnapshot,
}

impl AcousticDrumKitDsp {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        let params = AcousticDrumDspParams::default();
        let mut engine = Self {
            sample_rate_hz: sr,
            meter_decay_coeff: compute_meter_decay(sr),
            params,
            kick: MembraneShellVoice::new(sr, 0),
            snare: MembraneShellVoice::new(sr, 1),
            hihat: CymbalHiHatVoice::new(sr, 2),
            high_tom: MembraneShellVoice::new(sr, 3),
            mid_tom: MembraneShellVoice::new(sr, 4),
            floor_tom: MembraneShellVoice::new(sr, 5),
            crash: CymbalHiHatVoice::new(sr, 6),
            ride: CymbalHiHatVoice::new(sr, 7),
            snare_wires: SnareWireResonator::new(sr),
            mixer: MultiMicBleedMixer::new(sr),
            meter: AcousticDrumMeterSnapshot::default(),
        };
        engine.mixer.update_geometry(&engine.params);
        engine
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        let sr = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        self.sample_rate_hz = sr;
        self.meter_decay_coeff = compute_meter_decay(sr);
        self.kick.set_sample_rate(sr);
        self.snare.set_sample_rate(sr);
        self.hihat.set_sample_rate(sr);
        self.high_tom.set_sample_rate(sr);
        self.mid_tom.set_sample_rate(sr);
        self.floor_tom.set_sample_rate(sr);
        self.crash.set_sample_rate(sr);
        self.ride.set_sample_rate(sr);
        self.snare_wires.set_sample_rate(sr);
        self.mixer.set_sample_rate(sr);
        self.mixer.update_geometry(&self.params);
    }

    pub fn reset(&mut self) {
        self.kick.reset();
        self.snare.reset();
        self.hihat.reset();
        self.high_tom.reset();
        self.mid_tom.reset();
        self.floor_tom.reset();
        self.crash.reset();
        self.ride.reset();
        self.snare_wires.reset();
        self.mixer.reset();
        self.meter = AcousticDrumMeterSnapshot::default();
    }

    pub fn update_params(&mut self, params: &AcousticDrumDspParams) {
        self.params = params.clone();
        self.mixer.update_geometry(&self.params);
        if sanitize_range(self.params.global_bleed_scale, 0.0, 2.0, 0.5) <= 0.0 {
            for (i, row) in self.meter.bleed_energy_matrix.iter_mut().enumerate() {
                for (j, cell) in row.iter_mut().enumerate() {
                    if i != j {
                        *cell = 0.0;
                    }
                }
            }
        }
        if sanitize_range(self.params.pieces[1].snare_sympathetic_gain, 0.0, 2.0, 0.0) <= 0.0 {
            self.meter.snare_sympathetic_level = 0.0;
        }
    }

    pub fn trigger_hit(&mut self, event: DrumHitEvent) {
        let idx = event.piece_index as usize;
        if idx >= 8 {
            return;
        }
        let vel = sanitize_range(event.velocity, 0.0, 1.0, 0.0);
        if vel <= 0.0 {
            return;
        }
        let piece_params = &self.params.pieces[idx];
        if piece_params.muted {
            return;
        }
        let radius = sanitize_range(event.strike_radius, 0.0, 1.0, piece_params.strike_radius);
        match idx {
            0 => self.kick.trigger(vel, radius, piece_params),
            1 => {
                self.snare.trigger(vel, radius, piece_params);
                self.snare_wires
                    .trigger_direct(vel, piece_params.snare_wire_tension);
            }
            2 => {
                let openness =
                    sanitize_range(event.hihat_openness, 0.0, 1.0, piece_params.hihat_openness);
                self.hihat.trigger(vel, radius, openness, piece_params);
            }
            3 => self.high_tom.trigger(vel, radius, piece_params),
            4 => self.mid_tom.trigger(vel, radius, piece_params),
            5 => self.floor_tom.trigger(vel, radius, piece_params),
            6 => self.crash.trigger(vel, radius, 1.0, piece_params),
            7 => self.ride.trigger(vel, radius, 1.0, piece_params),
            _ => {}
        }
    }

    pub fn choke_hihat(&mut self, decay_ms: f32) {
        self.hihat.choke(decay_ms);
    }

    pub fn process_stereo(
        &mut self,
        events: &[DrumHitEvent],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = out_l.len().min(out_r.len());
        let decay = self.meter_decay_coeff;
        let global_bleed = sanitize_range(self.params.global_bleed_scale, 0.0, 2.0, 0.5);

        for frame_idx in 0..frames {
            for ev in events {
                if ev.sample_offset == frame_idx {
                    self.trigger_hit(*ev);
                }
            }

            let (kick_top, _) = self.kick.process_sample(&self.params.pieces[0]);
            let (snare_top, snare_bot_body) = self.snare.process_sample(&self.params.pieces[1]);
            let hihat_sig = self.hihat.process_sample(&self.params.pieces[2]);
            let (high_tom_sig, _) = self.high_tom.process_sample(&self.params.pieces[3]);
            let (mid_tom_sig, _) = self.mid_tom.process_sample(&self.params.pieces[4]);
            let (floor_tom_sig, _) = self.floor_tom.process_sample(&self.params.pieces[5]);
            let crash_sig = self.crash.process_sample(&self.params.pieces[6]);
            let ride_sig = self.ride.process_sample(&self.params.pieces[7]);

            let (wire_audio, symp_level) = self.snare_wires.process_sample(
                kick_top,
                floor_tom_sig,
                self.params.pieces[1].snare_wire_tension,
                self.params.pieces[1].snare_sympathetic_gain,
            );

            let piece_gains = [
                sanitize_range(self.params.pieces[0].gain_linear, 0.0, 4.0, 1.0),
                sanitize_range(self.params.pieces[1].gain_linear, 0.0, 4.0, 0.95),
                sanitize_range(self.params.pieces[2].gain_linear, 0.0, 4.0, 0.75),
                sanitize_range(self.params.pieces[3].gain_linear, 0.0, 4.0, 0.85),
                sanitize_range(self.params.pieces[4].gain_linear, 0.0, 4.0, 0.88),
                sanitize_range(self.params.pieces[5].gain_linear, 0.0, 4.0, 0.92),
                sanitize_range(self.params.pieces[6].gain_linear, 0.0, 4.0, 0.72),
                sanitize_range(self.params.pieces[7].gain_linear, 0.0, 4.0, 0.74),
            ];

            let snare_gain = piece_gains[1];
            let piece_signals = [
                flush_denormal(kick_top * piece_gains[0]),
                flush_denormal((snare_top + wire_audio * 0.25) * snare_gain),
                flush_denormal(hihat_sig * piece_gains[2]),
                flush_denormal(high_tom_sig * piece_gains[3]),
                flush_denormal(mid_tom_sig * piece_gains[4]),
                flush_denormal(floor_tom_sig * piece_gains[5]),
                flush_denormal(crash_sig * piece_gains[6]),
                flush_denormal(ride_sig * piece_gains[7]),
            ];
            let snare_bottom_signal =
                flush_denormal((snare_bot_body * 0.95 + wire_audio * 0.65) * snare_gain);

            let (l, r, mic_peaks, bleed_frame) =
                self.mixer
                    .process_frame(&piece_signals, snare_bottom_signal, &self.params);

            out_l[frame_idx] = l;
            out_r[frame_idx] = r;

            for i in 0..8 {
                let p_abs = piece_signals[i].abs();
                self.meter.piece_levels[i] =
                    flush_denormal((self.meter.piece_levels[i] * decay).max(p_abs));
                self.meter.mic_peaks[i] =
                    flush_denormal((self.meter.mic_peaks[i] * decay).max(mic_peaks[i]));
                for j in 0..8 {
                    if i != j && global_bleed <= 0.0 {
                        self.meter.bleed_energy_matrix[i][j] = 0.0;
                    } else {
                        self.meter.bleed_energy_matrix[i][j] = flush_denormal(
                            (self.meter.bleed_energy_matrix[i][j] * decay).max(bleed_frame[i][j]),
                        );
                    }
                }
            }

            if sanitize_range(self.params.pieces[1].snare_sympathetic_gain, 0.0, 2.0, 0.0) <= 0.0 {
                self.meter.snare_sympathetic_level = 0.0;
            } else {
                self.meter.snare_sympathetic_level =
                    flush_denormal((self.meter.snare_sympathetic_level * decay).max(symp_level));
            }
            self.meter.output_peak_l =
                flush_denormal((self.meter.output_peak_l * decay).max(l.abs()));
            self.meter.output_peak_r =
                flush_denormal((self.meter.output_peak_r * decay).max(r.abs()));
        }

        let mut active = 0_u8;
        if self.kick.is_active() {
            active += 1;
        }
        if self.snare.is_active() || self.snare_wires.is_active() {
            active += 1;
        }
        if self.hihat.is_active() {
            active += 1;
        }
        if self.high_tom.is_active() {
            active += 1;
        }
        if self.mid_tom.is_active() {
            active += 1;
        }
        if self.floor_tom.is_active() {
            active += 1;
        }
        if self.crash.is_active() {
            active += 1;
        }
        if self.ride.is_active() {
            active += 1;
        }
        self.meter.active_voices = active;
    }

    pub fn render_offline_stereo(
        sample_rate_hz: f32,
        params: &AcousticDrumDspParams,
        events: &[DrumHitEvent],
        num_frames: usize,
    ) -> (Vec<f32>, Vec<f32>) {
        let mut engine = Self::new(sample_rate_hz);
        engine.update_params(params);
        let mut out_l = vec![0.0_f32; num_frames];
        let mut out_r = vec![0.0_f32; num_frames];
        engine.process_stereo(events, &mut out_l, &mut out_r);
        (out_l, out_r)
    }

    pub fn meter_snapshot(&self) -> AcousticDrumMeterSnapshot {
        self.meter
    }
}

#[inline]
fn compute_meter_decay(sample_rate_hz: f32) -> f32 {
    (-1.0 / (0.22 * sample_rate_hz)).exp().clamp(0.0, 0.99995)
}
