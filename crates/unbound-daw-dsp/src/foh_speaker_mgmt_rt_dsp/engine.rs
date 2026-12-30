use super::crossover_lr4::FourWayCrossover;
use super::delay_line::FractionalDelayLine;
use super::dual_limiter::DualStageLimiter;
use super::params::{
    FOH_AIR_SHELF_FREQ_HZ, FOH_WAY_COUNT, FohPeqBandConfig, FohProcessorConfig,
    FohProcessorTelemetry, FohSpeakerDspError, FohWayTelemetry, PeqFilterKind, db_to_linear_f32,
    linear_to_dbfs, sanitize_sample, validate_config, validate_sample_rate,
};
use super::peq_allpass::{PeqBandFilter, PeqChain};

const OFFLINE_BLOCK_FRAMES: usize = 128;

pub struct FohSpeakerMgmtDsp {
    sample_rate_hz: u32,
    config: FohProcessorConfig,
    input_trim_lin: f32,
    air_shelf: PeqBandFilter,
    crossover: FourWayCrossover,
    peqs: [PeqChain; FOH_WAY_COUNT],
    delays: [FractionalDelayLine; FOH_WAY_COUNT],
    limiters: [DualStageLimiter; FOH_WAY_COUNT],
    way_gains_lin: [f32; FOH_WAY_COUNT],
    last_telemetry: FohProcessorTelemetry,
}

impl FohSpeakerMgmtDsp {
    pub fn new(
        sample_rate_hz: u32,
        config: FohProcessorConfig,
    ) -> Result<Self, FohSpeakerDspError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_config(sample_rate_hz, &config)?;

        let mut air_shelf = PeqBandFilter::bypassed();
        configure_air_shelf(
            &mut air_shelf,
            sample_rate_hz,
            config.air_absorption_shelf_db,
        );

        let crossover = FourWayCrossover::new(sample_rate_hz, &config.ways);

        let mut peqs = [PeqChain::bypassed(); FOH_WAY_COUNT];
        for (chain, way) in peqs.iter_mut().zip(config.ways.iter()) {
            chain.update(sample_rate_hz, &way.peq_bands);
        }

        let mut d0 = FractionalDelayLine::new();
        let mut d1 = FractionalDelayLine::new();
        let mut d2 = FractionalDelayLine::new();
        let mut d3 = FractionalDelayLine::new();
        d0.set_delay_ms(sample_rate_hz, config.ways[0].delay_ms);
        d1.set_delay_ms(sample_rate_hz, config.ways[1].delay_ms);
        d2.set_delay_ms(sample_rate_hz, config.ways[2].delay_ms);
        d3.set_delay_ms(sample_rate_hz, config.ways[3].delay_ms);

        let limiters = [
            DualStageLimiter::new(sample_rate_hz, &config.ways[0].limiter),
            DualStageLimiter::new(sample_rate_hz, &config.ways[1].limiter),
            DualStageLimiter::new(sample_rate_hz, &config.ways[2].limiter),
            DualStageLimiter::new(sample_rate_hz, &config.ways[3].limiter),
        ];

        let way_gains_lin = compute_way_gains(&config);

        Ok(Self {
            sample_rate_hz,
            config,
            input_trim_lin: db_to_linear_f32(config.input_trim_db),
            air_shelf,
            crossover,
            peqs,
            delays: [d0, d1, d2, d3],
            limiters,
            way_gains_lin,
            last_telemetry: FohProcessorTelemetry::default(),
        })
    }

    pub fn reset(&mut self) {
        self.air_shelf.reset();
        self.crossover.reset();
        for chain in &mut self.peqs {
            chain.reset();
        }
        for delay in &mut self.delays {
            delay.reset();
        }
        for limiter in &mut self.limiters {
            limiter.reset();
        }
        self.last_telemetry = FohProcessorTelemetry::default();
    }

    pub fn update_config(&mut self, config: FohProcessorConfig) -> Result<(), FohSpeakerDspError> {
        validate_config(self.sample_rate_hz, &config)?;
        self.config = config;
        self.input_trim_lin = db_to_linear_f32(config.input_trim_db);
        configure_air_shelf(
            &mut self.air_shelf,
            self.sample_rate_hz,
            config.air_absorption_shelf_db,
        );
        self.crossover.update(self.sample_rate_hz, &config.ways);
        for (idx, way) in config.ways.iter().enumerate() {
            self.peqs[idx].update(self.sample_rate_hz, &way.peq_bands);
            self.delays[idx].set_delay_ms(self.sample_rate_hz, way.delay_ms);
            self.limiters[idx].update(self.sample_rate_hz, &way.limiter);
        }
        self.way_gains_lin = compute_way_gains(&config);
        Ok(())
    }

    pub fn process_block(
        &mut self,
        mono_input: &[f32],
        way_outputs: [&mut [f32]; FOH_WAY_COUNT],
    ) -> Result<FohProcessorTelemetry, FohSpeakerDspError> {
        let len = mono_input.len();
        for out_buf in &way_outputs {
            if out_buf.len() != len {
                return Err(FohSpeakerDspError::BufferLengthMismatch);
            }
        }

        let [out0, out1, out2, out3] = way_outputs;
        let mut input_peak = 0.0_f32;
        let mut way_in_peaks = [0.0_f32; FOH_WAY_COUNT];
        let mut way_out_peaks = [0.0_f32; FOH_WAY_COUNT];
        let mut way_out_sum_sq = [0.0_f64; FOH_WAY_COUNT];
        let mut max_thermal_gr = [0.0_f32; FOH_WAY_COUNT];
        let mut max_peak_gr = [0.0_f32; FOH_WAY_COUNT];
        let mut engaged = [false; FOH_WAY_COUNT];
        let mut clipped_samples = 0_u64;

        let master_mute = self.config.master_mute;
        let trim = self.input_trim_lin;

        for i in 0..len {
            let clean_in = sanitize_sample(mono_input[i]) * trim;
            let abs_in = clean_in.abs();
            if abs_in > input_peak {
                input_peak = abs_in;
            }

            let shelf_out = self.air_shelf.process_sample(clean_in as f64);
            let split = self.crossover.process_sample(shelf_out);

            let mut way_samples = [0.0_f32; FOH_WAY_COUNT];
            for w in 0..FOH_WAY_COUNT {
                let way_in = sanitize_sample(split[w] as f32);
                let abs_way_in = way_in.abs();
                if abs_way_in > way_in_peaks[w] {
                    way_in_peaks[w] = abs_way_in;
                }

                let eq_out = self.peqs[w].process_sample(split[w]);
                let gained = sanitize_sample((eq_out as f32) * self.way_gains_lin[w]);
                let delayed = self.delays[w].process_sample(gained);
                let limited = self.limiters[w].process_sample(delayed);

                let final_sample = if master_mute || self.config.ways[w].muted {
                    0.0
                } else {
                    limited
                };

                let abs_out = final_sample.abs();
                if abs_out > way_out_peaks[w] {
                    way_out_peaks[w] = abs_out;
                }
                if abs_out > 1.0 {
                    clipped_samples = clipped_samples.saturating_add(1);
                }
                way_out_sum_sq[w] += (final_sample as f64) * (final_sample as f64);

                let t_gr = self.limiters[w].thermal_gr_db();
                if t_gr > max_thermal_gr[w] {
                    max_thermal_gr[w] = t_gr;
                }
                let p_gr = self.limiters[w].peak_gr_db();
                if p_gr > max_peak_gr[w] {
                    max_peak_gr[w] = p_gr;
                }
                if self.limiters[w].engaged() {
                    engaged[w] = true;
                }

                way_samples[w] = final_sample;
            }

            out0[i] = way_samples[0];
            out1[i] = way_samples[1];
            out2[i] = way_samples[2];
            out3[i] = way_samples[3];
        }

        let inv_len = if len > 0 { 1.0 / (len as f64) } else { 0.0 };
        let mut ways_telemetry = [FohWayTelemetry::default(); FOH_WAY_COUNT];
        for w in 0..FOH_WAY_COUNT {
            let rms_lin = (way_out_sum_sq[w] * inv_len).sqrt() as f32;
            ways_telemetry[w] = FohWayTelemetry {
                input_peak_dbfs: linear_to_dbfs(way_in_peaks[w]),
                output_peak_dbfs: linear_to_dbfs(way_out_peaks[w]),
                output_rms_dbfs: linear_to_dbfs(rms_lin),
                thermal_gr_db: max_thermal_gr[w],
                peak_gr_db: max_peak_gr[w],
                limiter_engaged: engaged[w],
            };
        }

        let telemetry = FohProcessorTelemetry {
            input_peak_dbfs: linear_to_dbfs(input_peak),
            ways: ways_telemetry,
            clipped_samples,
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
        let mut out0 = vec![0.0_f32; len];
        let mut out1 = vec![0.0_f32; len];
        let mut out2 = vec![0.0_f32; len];
        let mut out3 = vec![0.0_f32; len];

        let mut offset = 0usize;
        let mut last_telemetry = FohProcessorTelemetry::default();
        while offset < len {
            let end = (offset + OFFLINE_BLOCK_FRAMES).min(len);
            last_telemetry = engine.process_block(
                &mono_input[offset..end],
                [
                    &mut out0[offset..end],
                    &mut out1[offset..end],
                    &mut out2[offset..end],
                    &mut out3[offset..end],
                ],
            )?;
            offset = end;
        }

        Ok(([out0, out1, out2, out3], last_telemetry))
    }

    pub fn telemetry_snapshot(&self) -> FohProcessorTelemetry {
        self.last_telemetry
    }
}

fn configure_air_shelf(filter: &mut PeqBandFilter, sample_rate_hz: u32, shelf_db: f32) {
    let cfg = FohPeqBandConfig {
        kind: if shelf_db.abs() > 1.0e-5 {
            PeqFilterKind::HighShelf
        } else {
            PeqFilterKind::Bypass
        },
        freq_hz: FOH_AIR_SHELF_FREQ_HZ as f32,
        gain_db: shelf_db,
        q: 0.707_106_77,
    };
    filter.configure(sample_rate_hz as f64, &cfg);
}

fn compute_way_gains(config: &FohProcessorConfig) -> [f32; FOH_WAY_COUNT] {
    let mut gains = [1.0_f32; FOH_WAY_COUNT];
    for (idx, way) in config.ways.iter().enumerate() {
        let sign = if way.polarity_inverted { -1.0 } else { 1.0 };
        gains[idx] = sign * db_to_linear_f32(way.gain_db);
    }
    gains
}
