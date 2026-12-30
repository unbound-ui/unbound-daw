use crate::foh_speaker_mgmt_rt_dsp::crossover_lr4::FourWayLr4Crossover;
use crate::foh_speaker_mgmt_rt_dsp::delay_line::FractionalDelayLine;
use crate::foh_speaker_mgmt_rt_dsp::dual_limiter::DualStageLimiter;
use crate::foh_speaker_mgmt_rt_dsp::params::{
    FOH_WAY_COUNT, FohProcessorConfig, FohProcessorTelemetry, FohSpeakerDspError, FohWayTelemetry,
    db_to_lin_f64, lin_to_dbfs_f32, sanitize_sample_f64, validate_config,
};
use crate::foh_speaker_mgmt_rt_dsp::peq_allpass::PeqAllpassChain;

pub struct FohSpeakerMgmtDsp {
    sample_rate_hz: u32,
    input_trim_lin: f64,
    master_mute: bool,
    way_gain_lin: [f64; FOH_WAY_COUNT],
    way_muted: [bool; FOH_WAY_COUNT],
    crossover: FourWayLr4Crossover,
    peq_chains: [PeqAllpassChain; FOH_WAY_COUNT],
    delays: [FractionalDelayLine; FOH_WAY_COUNT],
    limiters: [DualStageLimiter; FOH_WAY_COUNT],
    last_telemetry: FohProcessorTelemetry,
    cumulative_clipped: u64,
}

impl FohSpeakerMgmtDsp {
    pub fn new(
        sample_rate_hz: u32,
        config: FohProcessorConfig,
    ) -> Result<Self, FohSpeakerDspError> {
        validate_config(sample_rate_hz, &config)?;
        let mut engine = Self {
            sample_rate_hz,
            input_trim_lin: 1.0,
            master_mute: false,
            way_gain_lin: [1.0; FOH_WAY_COUNT],
            way_muted: [false; FOH_WAY_COUNT],
            crossover: FourWayLr4Crossover::default(),
            peq_chains: [PeqAllpassChain::default(); FOH_WAY_COUNT],
            delays: [
                FractionalDelayLine::new(),
                FractionalDelayLine::new(),
                FractionalDelayLine::new(),
                FractionalDelayLine::new(),
            ],
            limiters: [DualStageLimiter::default(); FOH_WAY_COUNT],
            last_telemetry: FohProcessorTelemetry::default(),
            cumulative_clipped: 0,
        };
        engine.apply_config(&config);
        Ok(engine)
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        for chain in &mut self.peq_chains {
            chain.reset();
        }
        for delay in &mut self.delays {
            delay.reset();
        }
        for limiter in &mut self.limiters {
            limiter.reset();
        }
        self.last_telemetry = FohProcessorTelemetry::default();
        self.cumulative_clipped = 0;
    }

    pub fn update_config(&mut self, config: FohProcessorConfig) -> Result<(), FohSpeakerDspError> {
        validate_config(self.sample_rate_hz, &config)?;
        self.apply_config(&config);
        Ok(())
    }

    pub fn process_block(
        &mut self,
        mono_input: &[f32],
        way_outputs: [&mut [f32]; FOH_WAY_COUNT],
    ) -> Result<FohProcessorTelemetry, FohSpeakerDspError> {
        let len = mono_input.len();
        for buf in &way_outputs {
            if buf.len() != len {
                return Err(FohSpeakerDspError::BufferLengthMismatch);
            }
        }

        let mut input_peak = 0.0_f64;
        let mut way_in_peak = [0.0_f64; FOH_WAY_COUNT];
        let mut way_out_peak = [0.0_f64; FOH_WAY_COUNT];
        let mut way_out_sq_sum = [0.0_f64; FOH_WAY_COUNT];
        let mut way_thermal_gr = [0.0_f64; FOH_WAY_COUNT];
        let mut way_peak_gr = [0.0_f64; FOH_WAY_COUNT];

        for (i, &raw) in mono_input.iter().enumerate() {
            let x = sanitize_sample_f64(raw);
            let abs_x = x.abs();
            if abs_x > input_peak {
                input_peak = abs_x;
            }
            let trimmed = x * self.input_trim_lin;
            let bands = self.crossover.process(trimmed);

            for w in 0..FOH_WAY_COUNT {
                let eq_out = self.peq_chains[w].process(bands[w]);
                let delayed = self.delays[w].process(eq_out);
                let gained = delayed * self.way_gain_lin[w];
                let abs_in = gained.abs();
                if abs_in > way_in_peak[w] {
                    way_in_peak[w] = abs_in;
                }
                let (limited, therm_gr, pk_gr) = self.limiters[w].process(gained);
                if therm_gr > way_thermal_gr[w] {
                    way_thermal_gr[w] = therm_gr;
                }
                if pk_gr > way_peak_gr[w] {
                    way_peak_gr[w] = pk_gr;
                }
                let final_sample = if self.master_mute || self.way_muted[w] {
                    0.0_f64
                } else {
                    limited
                };
                let abs_out = final_sample.abs();
                if abs_out > way_out_peak[w] {
                    way_out_peak[w] = abs_out;
                }
                way_out_sq_sum[w] += final_sample * final_sample;
                if abs_out > 1.0 {
                    self.cumulative_clipped = self.cumulative_clipped.saturating_add(1);
                }
                way_outputs[w][i] = final_sample as f32;
            }
        }

        let inv_len = if len > 0 { 1.0 / len as f64 } else { 0.0 };
        let mut ways_telemetry = [FohWayTelemetry::default(); FOH_WAY_COUNT];
        for w in 0..FOH_WAY_COUNT {
            let rms = (way_out_sq_sum[w] * inv_len).sqrt();
            let therm = way_thermal_gr[w] as f32;
            let peak = way_peak_gr[w] as f32;
            ways_telemetry[w] = FohWayTelemetry {
                input_peak_dbfs: lin_to_dbfs_f32(way_in_peak[w]),
                output_peak_dbfs: lin_to_dbfs_f32(way_out_peak[w]),
                output_rms_dbfs: lin_to_dbfs_f32(rms),
                thermal_gr_db: therm,
                peak_gr_db: peak,
                limiter_engaged: therm > 0.01 || peak > 0.01,
            };
        }

        let telemetry = FohProcessorTelemetry {
            input_peak_dbfs: lin_to_dbfs_f32(input_peak),
            ways: ways_telemetry,
            clipped_samples: self.cumulative_clipped,
        };
        self.last_telemetry = telemetry;
        Ok(telemetry)
    }

    pub fn render_offline(
        sample_rate_hz: u32,
        config: FohProcessorConfig,
        mono_input: &[f32],
    ) -> Result<([Vec<f32>; FOH_WAY_COUNT], FohProcessorTelemetry), FohSpeakerDspError> {
        let mut engine = Self::new(sample_rate_hz, config)?;
        let len = mono_input.len();
        let mut w0 = vec![0.0_f32; len];
        let mut w1 = vec![0.0_f32; len];
        let mut w2 = vec![0.0_f32; len];
        let mut w3 = vec![0.0_f32; len];
        let telemetry = engine.process_block(mono_input, [&mut w0, &mut w1, &mut w2, &mut w3])?;
        Ok(([w0, w1, w2, w3], telemetry))
    }

    pub fn telemetry_snapshot(&self) -> FohProcessorTelemetry {
        self.last_telemetry
    }

    fn apply_config(&mut self, config: &FohProcessorConfig) {
        self.input_trim_lin = db_to_lin_f64(config.input_trim_db as f64);
        self.master_mute = config.master_mute;
        self.crossover.configure(self.sample_rate_hz, &config.ways);
        for (w, cfg) in config.ways.iter().enumerate() {
            let sign = if cfg.polarity_inverted { -1.0 } else { 1.0 };
            self.way_gain_lin[w] = sign * db_to_lin_f64(cfg.gain_db as f64);
            self.way_muted[w] = cfg.muted;
            let air_db = if w == FOH_WAY_COUNT - 1 {
                config.air_absorption_shelf_db
            } else {
                0.0
            };
            self.peq_chains[w].configure(self.sample_rate_hz, &cfg.peq_bands, air_db);
            self.delays[w].set_delay_ms(self.sample_rate_hz, cfg.delay_ms);
            self.limiters[w].configure(self.sample_rate_hz, &cfg.limiter);
        }
    }
}
