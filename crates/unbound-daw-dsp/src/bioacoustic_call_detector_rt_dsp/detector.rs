use crate::bioacoustic_call_detector_rt_dsp::config::{
    CallDetectorConfig, CallEventClass, DetectorConfigError, MAX_CALL_BANDS, MAX_RT_EVENT_CAPACITY,
    RtCallEvent, RtSoundscapeTelemetry,
};
use crate::bioacoustic_call_detector_rt_dsp::filter::{
    BiquadBandpass, INITIAL_NOISE_FLOOR_VAR, MIN_POWER_FLOOR, clamp_coeff, power_to_snr_db,
    sanitize_sample,
};

const ENVELOPE_ALPHA: f32 = 0.02;
const CHIRP_SLOPE_THRESHOLD_HZ_PER_MS: f32 = 15.0;
const BROADBAND_PEAK_RATIO_THRESHOLD: f32 = 0.35;
const ANTHRO_DOMINANCE_RATIO: f32 = 1.5;

pub struct BioacousticCallDetectorRt {
    config: CallDetectorConfig,
    sample_cursor: u64,
    noise_floor_var: f32,
    biophony_energy_acc: f32,
    anthrophony_energy_acc: f32,
    in_event: bool,
    event_start_sample: u64,
    event_peak_snr_db: f32,
    event_start_freq_hz: f32,
    event_last_freq_hz: f32,
    event_peak_freq_hz: f32,
    event_peak_band_energy: f32,
    event_total_band_energy: f32,
    event_bio_energy_sum: f32,
    event_anthro_energy_sum: f32,
    ring_head: usize,
    ring_tail: usize,
    ring_len: usize,
    dropped_events: u32,
    events: [RtCallEvent; MAX_RT_EVENT_CAPACITY],
    band_energies: [f32; MAX_CALL_BANDS],
    biophony_filter: BiquadBandpass,
    anthrophony_filter: BiquadBandpass,
    band_filters: [BiquadBandpass; MAX_CALL_BANDS],
    attack_coeff: f32,
    release_coeff: f32,
}

impl BioacousticCallDetectorRt {
    pub fn new(config: CallDetectorConfig) -> Result<Self, DetectorConfigError> {
        config.validate()?;
        let biophony_filter = BiquadBandpass::design(
            config.sample_rate_hz,
            config.biophony_low_hz,
            config.biophony_high_hz,
        );
        let anthrophony_filter = BiquadBandpass::design(
            config.sample_rate_hz,
            config.anthrophony_low_hz,
            config.anthrophony_high_hz,
        );
        let mut band_filters = [BiquadBandpass::silent(); MAX_CALL_BANDS];
        let band_span = config.biophony_high_hz - config.biophony_low_hz;
        let band_width = band_span / (MAX_CALL_BANDS as f32);
        let mut idx = 0_usize;
        while idx < MAX_CALL_BANDS {
            let low = config.biophony_low_hz + band_width * (idx as f32);
            let high = (low + band_width).min(config.sample_rate_hz * 0.495);
            band_filters[idx] = BiquadBandpass::design(config.sample_rate_hz, low, high);
            idx += 1;
        }
        let attack_coeff = clamp_coeff(config.noise_floor_attack_coeff);
        let release_coeff = clamp_coeff(config.noise_floor_release_coeff);
        Ok(Self {
            config,
            sample_cursor: 0,
            noise_floor_var: INITIAL_NOISE_FLOOR_VAR,
            biophony_energy_acc: 0.0,
            anthrophony_energy_acc: 0.0,
            in_event: false,
            event_start_sample: 0,
            event_peak_snr_db: 0.0,
            event_start_freq_hz: biophony_filter.center_hz(),
            event_last_freq_hz: biophony_filter.center_hz(),
            event_peak_freq_hz: biophony_filter.center_hz(),
            event_peak_band_energy: 0.0,
            event_total_band_energy: 0.0,
            event_bio_energy_sum: 0.0,
            event_anthro_energy_sum: 0.0,
            ring_head: 0,
            ring_tail: 0,
            ring_len: 0,
            dropped_events: 0,
            events: [RtCallEvent::empty(); MAX_RT_EVENT_CAPACITY],
            band_energies: [0.0; MAX_CALL_BANDS],
            biophony_filter,
            anthrophony_filter,
            band_filters,
            attack_coeff,
            release_coeff,
        })
    }

    pub fn reset(&mut self) {
        self.sample_cursor = 0;
        self.noise_floor_var = INITIAL_NOISE_FLOOR_VAR;
        self.biophony_energy_acc = 0.0;
        self.anthrophony_energy_acc = 0.0;
        self.in_event = false;
        self.event_start_sample = 0;
        self.event_peak_snr_db = 0.0;
        self.event_start_freq_hz = self.biophony_filter.center_hz();
        self.event_last_freq_hz = self.biophony_filter.center_hz();
        self.event_peak_freq_hz = self.biophony_filter.center_hz();
        self.event_peak_band_energy = 0.0;
        self.event_total_band_energy = 0.0;
        self.event_bio_energy_sum = 0.0;
        self.event_anthro_energy_sum = 0.0;
        self.ring_head = 0;
        self.ring_tail = 0;
        self.ring_len = 0;
        self.dropped_events = 0;
        self.band_energies = [0.0; MAX_CALL_BANDS];
        self.biophony_filter.reset();
        self.anthrophony_filter.reset();
        for filter in &mut self.band_filters {
            filter.reset();
        }
    }

    pub fn process_block(&mut self, samples: &[f32]) -> RtSoundscapeTelemetry {
        for &raw in samples {
            let clean = sanitize_sample(raw);
            let bio = self.biophony_filter.process(clean);
            let anthro = self.anthrophony_filter.process(clean);
            let bio_power = bio * bio;
            let anthro_power = anthro * anthro;

            self.biophony_energy_acc += (bio_power - self.biophony_energy_acc) * ENVELOPE_ALPHA;
            self.anthrophony_energy_acc +=
                (anthro_power - self.anthrophony_energy_acc) * ENVELOPE_ALPHA;

            let mut dominant_idx = 0_usize;
            let mut dominant_energy = 0.0_f32;
            let mut total_band_energy = 0.0_f32;
            let mut idx = 0_usize;
            while idx < MAX_CALL_BANDS {
                let y = self.band_filters[idx].process(clean);
                let p = y * y;
                let next_e =
                    self.band_energies[idx] + (p - self.band_energies[idx]) * ENVELOPE_ALPHA;
                self.band_energies[idx] = sanitize_sample(next_e).max(0.0);
                let e = self.band_energies[idx];
                total_band_energy += e;
                if e > dominant_energy {
                    dominant_energy = e;
                    dominant_idx = idx;
                }
                idx += 1;
            }
            let dominant_freq = self.band_filters[dominant_idx].center_hz();
            let snr_db = power_to_snr_db(self.biophony_energy_acc, self.noise_floor_var);

            if !self.in_event {
                let coeff = if self.biophony_energy_acc > self.noise_floor_var {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                let next_floor = self.noise_floor_var
                    + (self.biophony_energy_acc - self.noise_floor_var) * coeff;
                if next_floor.is_finite() {
                    self.noise_floor_var = next_floor.max(MIN_POWER_FLOOR);
                }
                if snr_db >= self.config.snr_trigger_db {
                    self.in_event = true;
                    self.event_start_sample = self.sample_cursor;
                    self.event_peak_snr_db = snr_db;
                    self.event_start_freq_hz = dominant_freq;
                    self.event_last_freq_hz = dominant_freq;
                    self.event_peak_freq_hz = dominant_freq;
                    self.event_peak_band_energy = dominant_energy;
                    self.event_total_band_energy = total_band_energy;
                    self.event_bio_energy_sum = bio_power;
                    self.event_anthro_energy_sum = anthro_power;
                }
            } else {
                if snr_db > self.event_peak_snr_db {
                    self.event_peak_snr_db = snr_db;
                }
                self.event_last_freq_hz = dominant_freq;
                if dominant_energy > self.event_peak_band_energy {
                    self.event_peak_band_energy = dominant_energy;
                    self.event_peak_freq_hz = dominant_freq;
                }
                self.event_total_band_energy += total_band_energy;
                self.event_bio_energy_sum += bio_power;
                self.event_anthro_energy_sum += anthro_power;

                if snr_db <= self.config.snr_release_db {
                    self.finalize_event();
                }
            }

            self.sample_cursor = self.sample_cursor.saturating_add(1);
        }
        self.telemetry()
    }

    fn finalize_event(&mut self) {
        self.in_event = false;
        let duration_u64 = self.sample_cursor.saturating_sub(self.event_start_sample);
        if duration_u64 < u64::from(self.config.min_event_samples) {
            return;
        }
        let duration_samples = duration_u64.min(u64::from(u32::MAX)) as u32;
        let duration_ms =
            ((duration_samples as f32) * 1000.0 / self.config.sample_rate_hz).max(1.0e-3);
        let chirp_slope_hz_per_ms =
            (self.event_last_freq_hz - self.event_start_freq_hz) / duration_ms;
        let peak_ratio = if self.event_total_band_energy > MIN_POWER_FLOOR {
            self.event_peak_band_energy
                / (self.event_total_band_energy / (duration_samples as f32)).max(MIN_POWER_FLOOR)
        } else {
            1.0
        };
        let class =
            if self.event_anthro_energy_sum > self.event_bio_energy_sum * ANTHRO_DOMINANCE_RATIO {
                CallEventClass::AnthrophonyHum
            } else if chirp_slope_hz_per_ms.abs() >= CHIRP_SLOPE_THRESHOLD_HZ_PER_MS {
                CallEventClass::BiophonyChirp
            } else if peak_ratio < BROADBAND_PEAK_RATIO_THRESHOLD {
                CallEventClass::BroadbandTransient
            } else {
                CallEventClass::BiophonyNarrowband
            };

        let event = RtCallEvent {
            start_sample: self.event_start_sample,
            duration_samples,
            peak_freq_hz: self.event_peak_freq_hz,
            chirp_slope_hz_per_ms,
            peak_snr_db: self.event_peak_snr_db,
            class,
        };
        self.push_event(event);
    }

    #[inline]
    fn push_event(&mut self, event: RtCallEvent) {
        if self.ring_len >= MAX_RT_EVENT_CAPACITY {
            self.dropped_events = self.dropped_events.saturating_add(1);
            return;
        }
        self.events[self.ring_head] = event;
        self.ring_head = (self.ring_head + 1) % MAX_RT_EVENT_CAPACITY;
        self.ring_len += 1;
    }

    pub fn pop_event(&mut self) -> Option<RtCallEvent> {
        if self.ring_len == 0 {
            return None;
        }
        let item = self.events[self.ring_tail];
        self.ring_tail = (self.ring_tail + 1) % MAX_RT_EVENT_CAPACITY;
        self.ring_len -= 1;
        Some(item)
    }

    pub fn telemetry(&self) -> RtSoundscapeTelemetry {
        let bio_e = self.biophony_energy_acc.max(0.0);
        let anthro_e = self.anthrophony_energy_acc.max(0.0);
        let denom = bio_e + anthro_e;
        let estimated_ndsi = if denom > MIN_POWER_FLOOR {
            ((bio_e - anthro_e) / denom).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        RtSoundscapeTelemetry {
            biophony_rms: bio_e.sqrt(),
            anthrophony_rms: anthro_e.sqrt(),
            noise_floor_rms: self.noise_floor_var.max(0.0).sqrt(),
            estimated_ndsi,
            active_event_count: self.ring_len as u32,
            dropped_event_count: self.dropped_events,
        }
    }
}
