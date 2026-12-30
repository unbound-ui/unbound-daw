use std::f64::consts::TAU;
use std::time::Instant;

use crate::BLOCK_FRAMES;
use crate::mastering_chain::{
    MasteringLimiter, MasteringLimiterConfig, SidechainCompressor, SidechainCompressorConfig,
    SidechainSource,
};
use crate::mod_matrix_rt::{
    CompiledTrackMacroBank, CompiledTrackModMatrix, MAX_TRACK_MOD_SOURCES, ModCurveKind,
    ModPolarity, ModRouteConfig, ModScope, ModSourceConfig, ModTargetDescriptor, MpeAxis,
    MpeInputFrame,
};
use crate::nodes::{
    NoteSource, ParametricEq, ParametricEqParams, SynthPoly, SynthPolyParams, Waveform,
};
use crate::simd_kernels::block_smoother::{
    BranchlessBlockSmoother, EngineScratchBuffers, mix_add_stereo_pan_send,
};
use crate::simd_kernels::route_mod_eval::{DEFAULT_MOD_CONTROL_INTERVAL, RouteDrivenModEvaluator};
use crate::simd_kernels::sliding_max_limiter::{FastMasteringLimiter, FastSidechainCompressor};
use crate::simd_kernels::soa_voice_bank::SoaVoiceBank;
use crate::simd_kernels::stereo_biquad::StereoThreeBandEq;
use crate::smoother::ParamSmoother;

pub const BENCH_TRACK_COUNT: usize = 64;
pub const BENCH_BLOCK_FRAMES: usize = 64;
pub const BENCH_SAMPLE_RATE_HZ: f64 = 48_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bench64TrackConfig {
    pub track_count: usize,
    pub block_frames: usize,
    pub blocks: usize,
    pub sample_rate_hz: f64,
}

impl Default for Bench64TrackConfig {
    fn default() -> Self {
        Self {
            track_count: BENCH_TRACK_COUNT,
            block_frames: BENCH_BLOCK_FRAMES,
            blocks: 16,
            sample_rate_hz: BENCH_SAMPLE_RATE_HZ,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bench64TrackReport {
    pub scalar_elapsed_us: f64,
    pub simd_elapsed_us: f64,
    pub audio_duration_us: f64,
    pub scalar_rtf: f64,
    pub simd_rtf: f64,
    pub rtf_improvement_pct: f64,
    pub max_abs_diff: f64,
    pub synth_max_abs_diff: f64,
    pub eq_max_abs_diff: f64,
    pub comp_max_abs_diff: f64,
    pub mod_max_abs_diff: f64,
    pub limiter_max_abs_diff: f64,
}

struct ScalarTrackBench {
    synth: SynthPoly,
    eq: ParametricEq,
    comp: SidechainCompressor,
    mod_matrix: CompiledTrackModMatrix,
    gain_l: ParamSmoother,
    gain_r: ParamSmoother,
    send_gain: ParamSmoother,
    buf_l: [f64; BLOCK_FRAMES],
    buf_r: [f64; BLOCK_FRAMES],
    eq_l: [f64; BLOCK_FRAMES],
    eq_r: [f64; BLOCK_FRAMES],
    cmp_l: [f64; BLOCK_FRAMES],
    cmp_r: [f64; BLOCK_FRAMES],
}

struct SimdTrackBench {
    synth: SoaVoiceBank,
    eq: StereoThreeBandEq,
    comp: FastSidechainCompressor,
    mod_eval: RouteDrivenModEvaluator,
    gain_l: BranchlessBlockSmoother,
    gain_r: BranchlessBlockSmoother,
    send_gain: BranchlessBlockSmoother,
}

fn build_track_mod_specs() -> (
    Vec<ModSourceConfig>,
    Vec<ModRouteConfig>,
    Vec<ModTargetDescriptor>,
) {
    let sources = vec![
        ModSourceConfig::Mpe {
            axis: MpeAxis::ModWheelCc1,
            curve: ModCurveKind::Linear,
            smooth_ms: 0.0,
        },
        ModSourceConfig::Mpe {
            axis: MpeAxis::PitchBend,
            curve: ModCurveKind::Linear,
            smooth_ms: 0.0,
        },
        ModSourceConfig::Mpe {
            axis: MpeAxis::ChannelPressure,
            curve: ModCurveKind::Linear,
            smooth_ms: 0.0,
        },
        ModSourceConfig::Mpe {
            axis: MpeAxis::SlideCc74,
            curve: ModCurveKind::Linear,
            smooth_ms: 0.0,
        },
    ];
    let targets: Vec<ModTargetDescriptor> = (0..16_u64)
        .map(|i| ModTargetDescriptor {
            node_idx: (i % 4) as u8,
            param_hash: 1000 + i,
            base_norm: 0.5,
            param_min: if i % 2 == 0 { 40.0 } else { 0.0 },
            param_max: if i % 2 == 0 { 16_000.0 } else { 1.0 },
            param_log_scale: i % 2 == 0,
            smooth_ms: 5.0,
        })
        .collect();
    let routes: Vec<ModRouteConfig> = (0..16)
        .map(|i| ModRouteConfig {
            source_idx: (i % 4) as u8,
            via_source_idx: None,
            target_node_idx: (i % 4) as u8,
            target_param_hash: 1000 + i as u64,
            param_min: if i % 2 == 0 { 40.0 } else { 0.0 },
            param_max: if i % 2 == 0 { 16_000.0 } else { 1.0 },
            param_log_scale: i % 2 == 0,
            depth: 0.25,
            polarity: ModPolarity::Bipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
            enabled: true,
        })
        .collect();
    (sources, routes, targets)
}

fn default_limiter_config() -> MasteringLimiterConfig {
    MasteringLimiterConfig {
        enabled: true,
        drive_db: 3.0,
        ceiling_dbtp: -1.0,
        release_ms: 80.0,
        tape_warmth: 0.2,
        dc_block_enabled: true,
        smoothing_tau_ms: 5.0,
    }
}

fn default_compressor_config() -> SidechainCompressorConfig {
    SidechainCompressorConfig {
        enabled: true,
        sidechain_source: SidechainSource::Internal,
        threshold_db: -18.0,
        ratio: 3.5,
        attack_ms: 6.0,
        release_ms: 80.0,
        knee_db: 6.0,
        makeup_gain_db: 1.5,
        dry_wet: 0.75,
        sidechain_hpf_hz: 80.0,
        smoothing_tau_ms: 5.0,
    }
}

pub fn run_64track_benchmark(config: Bench64TrackConfig) -> Option<Bench64TrackReport> {
    let frames = config.block_frames.clamp(1, BLOCK_FRAMES);
    let sr = config.sample_rate_hz.max(8_000.0);
    let (mod_sources, mod_routes, mod_targets) = build_track_mod_specs();
    let comp_cfg = default_compressor_config();
    let lim_cfg = default_limiter_config();

    let mut scalar_tracks = Vec::with_capacity(config.track_count);
    let mut simd_tracks = Vec::with_capacity(config.track_count);

    for t_idx in 0..config.track_count {
        let waveform = match t_idx % 4 {
            0 => Waveform::Saw,
            1 => Waveform::Triangle,
            2 => Waveform::Square,
            _ => Waveform::Sine,
        };
        let synth_params = SynthPolyParams {
            waveform,
            attack_ms: 4.0,
            decay_ms: 20.0,
            sustain: 0.65,
            release_ms: 40.0,
            detune_cents: 8.0,
            gain: 0.08,
        };
        let eq_params = ParametricEqParams {
            low_freq_hz: 110.0,
            low_gain_db: 2.0,
            mid_freq_hz: 1_200.0,
            mid_gain_db: -2.5,
            mid_q: 1.4,
            high_freq_hz: 7_500.0,
            high_gain_db: 1.5,
            output_gain_db: 0.0,
            mix: 0.9,
        };

        let mut s_synth = SynthPoly::new(synth_params, sr);
        let mut v_synth = SoaVoiceBank::new(synth_params, sr);
        let base_note = 48 + ((t_idx % 12) as u8);
        for voice_offset in [0_u8, 4, 7, 11] {
            s_synth.note_on(base_note + voice_offset, 96, NoteSource::Sequence);
            v_synth.note_on(base_note + voice_offset, 96, NoteSource::Sequence);
        }

        let s_comp = SidechainCompressor::new(comp_cfg, sr).ok()?;
        let v_comp = FastSidechainCompressor::new(comp_cfg, sr).ok()?;
        let s_mod = CompiledTrackModMatrix::compile(
            sr,
            120.0,
            &mod_sources,
            &mod_routes,
            &mod_targets,
            CompiledTrackMacroBank::empty(sr).ok()?,
        )
        .ok()?;
        let v_mod = RouteDrivenModEvaluator::compile(
            sr,
            mod_sources.len(),
            &mod_routes,
            &mod_targets,
            DEFAULT_MOD_CONTROL_INTERVAL,
        )
        .ok()?;

        let mut s_gl = ParamSmoother::new(0.7, 8.0, sr);
        let mut s_gr = ParamSmoother::new(0.7, 8.0, sr);
        let mut s_gs = ParamSmoother::new(0.2, 8.0, sr);
        s_gl.set_target(0.85);
        s_gr.set_target(0.65);
        s_gs.set_target(0.3);

        let mut v_gl = BranchlessBlockSmoother::new(0.7, 8.0, sr);
        let mut v_gr = BranchlessBlockSmoother::new(0.7, 8.0, sr);
        let mut v_gs = BranchlessBlockSmoother::new(0.2, 8.0, sr);
        v_gl.set_target(0.85);
        v_gr.set_target(0.65);
        v_gs.set_target(0.3);

        scalar_tracks.push(ScalarTrackBench {
            synth: s_synth,
            eq: ParametricEq::new(eq_params, sr),
            comp: s_comp,
            mod_matrix: s_mod,
            gain_l: s_gl,
            gain_r: s_gr,
            send_gain: s_gs,
            buf_l: [0.0; BLOCK_FRAMES],
            buf_r: [0.0; BLOCK_FRAMES],
            eq_l: [0.0; BLOCK_FRAMES],
            eq_r: [0.0; BLOCK_FRAMES],
            cmp_l: [0.0; BLOCK_FRAMES],
            cmp_r: [0.0; BLOCK_FRAMES],
        });

        simd_tracks.push(SimdTrackBench {
            synth: v_synth,
            eq: StereoThreeBandEq::new(eq_params, sr),
            comp: v_comp,
            mod_eval: v_mod,
            gain_l: v_gl,
            gain_r: v_gr,
            send_gain: v_gs,
        });
    }

    let mut scalar_limiter = MasteringLimiter::new(lim_cfg, sr).ok()?;
    let mut simd_limiter = FastMasteringLimiter::new(lim_cfg, sr).ok()?;

    let mut scalar_master_history_l = Vec::with_capacity(config.blocks * frames);
    let mut scalar_master_history_r = Vec::with_capacity(config.blocks * frames);
    let mut simd_master_history_l = Vec::with_capacity(config.blocks * frames);
    let mut simd_master_history_r = Vec::with_capacity(config.blocks * frames);

    let mut source_frames_buf = [[0.0_f64; MAX_TRACK_MOD_SOURCES]; BLOCK_FRAMES];
    let mut mpe_frames = [MpeInputFrame::zeroed(); BLOCK_FRAMES];

    let mut synth_max_abs_diff = 0.0_f64;
    let mut eq_max_abs_diff = 0.0_f64;
    let mut comp_max_abs_diff = 0.0_f64;
    let mut mod_max_abs_diff = 0.0_f64;

    let mut scalar_bus_l = [0.0_f64; BLOCK_FRAMES];
    let mut scalar_bus_r = [0.0_f64; BLOCK_FRAMES];
    let mut scalar_send_l = [0.0_f64; BLOCK_FRAMES];
    let mut scalar_send_r = [0.0_f64; BLOCK_FRAMES];
    let mut scalar_out_l = [0.0_f64; BLOCK_FRAMES];
    let mut scalar_out_r = [0.0_f64; BLOCK_FRAMES];

    let mut simd_bus_l = [0.0_f64; BLOCK_FRAMES];
    let mut simd_bus_r = [0.0_f64; BLOCK_FRAMES];
    let mut simd_send_l = [0.0_f64; BLOCK_FRAMES];
    let mut simd_send_r = [0.0_f64; BLOCK_FRAMES];
    let mut simd_out_l = [0.0_f64; BLOCK_FRAMES];
    let mut simd_out_r = [0.0_f64; BLOCK_FRAMES];
    let mut scratch = EngineScratchBuffers::new();
    let mut eq_tmp_l = [0.0_f64; BLOCK_FRAMES];
    let mut eq_tmp_r = [0.0_f64; BLOCK_FRAMES];

    let mut scalar_elapsed_us = 0.0_f64;
    let mut simd_elapsed_us = 0.0_f64;

    for block_idx in 0..config.blocks {
        let base_frame = (block_idx * frames) as u64;
        for i in 0..frames {
            let t = (base_frame + i as u64) as f64 / sr;
            let mw = 0.5 + 0.4 * (TAU * 2.0 * t).sin();
            let pb = 0.6 * (TAU * 1.5 * t).sin();
            let cp = 0.5 + 0.3 * (TAU * 3.0 * t).cos();
            let sl = 0.5 + 0.35 * (TAU * 4.0 * t).sin();
            mpe_frames[i] = MpeInputFrame {
                channel_pressure: cp,
                poly_aftertouch: 0.0,
                slide_cc74: sl,
                pitch_bend: pb,
                velocity: 0.0,
                release_velocity: 0.0,
                key_track: 0.0,
                mod_wheel_cc1: mw,
            };
            source_frames_buf[i][0] = mw;
            source_frames_buf[i][1] = pb;
            source_frames_buf[i][2] = cp;
            source_frames_buf[i][3] = sl;
        }

        let t0 = Instant::now();
        scalar_bus_l[..frames].fill(0.0);
        scalar_bus_r[..frames].fill(0.0);
        scalar_send_l[..frames].fill(0.0);
        scalar_send_r[..frames].fill(0.0);
        for track in &mut scalar_tracks {
            for (i, mpe) in mpe_frames.iter().enumerate().take(frames) {
                track
                    .mod_matrix
                    .process_sample(base_frame + i as u64, 0.0, mpe);
            }
            track
                .synth
                .render_range(&mut track.buf_l, &mut track.buf_r, 0, frames);
            track.eq.process_range(
                &track.buf_l,
                &track.buf_r,
                &mut track.eq_l,
                &mut track.eq_r,
                0,
                frames,
            );
            let _ = track.comp.process_block(
                &track.eq_l[..frames],
                &track.eq_r[..frames],
                None,
                &mut track.cmp_l[..frames],
                &mut track.cmp_r[..frames],
            );
            for i in 0..frames {
                let gl = track.gain_l.next();
                let gr = track.gain_r.next();
                let gs = track.send_gain.next();
                scalar_bus_l[i] += track.cmp_l[i] * gl;
                scalar_bus_r[i] += track.cmp_r[i] * gr;
                scalar_send_l[i] += track.cmp_l[i] * gs;
                scalar_send_r[i] += track.cmp_r[i] * gs;
            }
        }
        for i in 0..frames {
            let (ol, or) = scalar_limiter.process_frame(
                scalar_bus_l[i] + scalar_send_l[i] * 0.25,
                scalar_bus_r[i] + scalar_send_r[i] * 0.25,
            );
            scalar_out_l[i] = ol;
            scalar_out_r[i] = or;
        }
        scalar_elapsed_us += t0.elapsed().as_secs_f64() * 1_000_000.0;

        let t1 = Instant::now();
        simd_bus_l[..frames].fill(0.0);
        simd_bus_r[..frames].fill(0.0);
        simd_send_l[..frames].fill(0.0);
        simd_send_r[..frames].fill(0.0);
        for (idx, track) in simd_tracks.iter_mut().enumerate() {
            for src_frame in source_frames_buf.iter().take(frames) {
                track.mod_eval.evaluate_sample(src_frame);
            }
            track.synth.render_block(
                &mut scratch.track_l[..frames],
                &mut scratch.track_r[..frames],
            );
            track.eq.process_block(
                &scratch.track_l[..frames],
                &scratch.track_r[..frames],
                &mut eq_tmp_l[..frames],
                &mut eq_tmp_r[..frames],
            );
            track.comp.process_block(
                &eq_tmp_l[..frames],
                &eq_tmp_r[..frames],
                &eq_tmp_l[..frames],
                &eq_tmp_r[..frames],
                &mut scratch.aux_l[..frames],
                &mut scratch.aux_r[..frames],
            );
            let gl = track.gain_l.advance_block(frames);
            let gr = track.gain_r.advance_block(frames);
            let gs = track.send_gain.advance_block(frames);
            mix_add_stereo_pan_send(
                &mut simd_bus_l[..frames],
                &mut simd_bus_r[..frames],
                &mut simd_send_l[..frames],
                &mut simd_send_r[..frames],
                &scratch.aux_l[..frames],
                &scratch.aux_r[..frames],
                gl,
                gr,
                gs,
            );
            if idx == 0 {
                for i in 0..frames {
                    synth_max_abs_diff = synth_max_abs_diff
                        .max((scalar_tracks[0].buf_l[i] - scratch.track_l[i]).abs())
                        .max((scalar_tracks[0].buf_r[i] - scratch.track_r[i]).abs());
                    eq_max_abs_diff = eq_max_abs_diff
                        .max((scalar_tracks[0].eq_l[i] - eq_tmp_l[i]).abs())
                        .max((scalar_tracks[0].eq_r[i] - eq_tmp_r[i]).abs());
                    comp_max_abs_diff = comp_max_abs_diff
                        .max((scalar_tracks[0].cmp_l[i] - scratch.aux_l[i]).abs())
                        .max((scalar_tracks[0].cmp_r[i] - scratch.aux_r[i]).abs());
                }
                for (tgt_idx, target) in scalar_tracks[0]
                    .mod_matrix
                    .targets
                    .iter()
                    .enumerate()
                    .take(mod_targets.len())
                {
                    let sv = target.last_physical_value;
                    let vv = track.mod_eval.target_physical_value(tgt_idx).unwrap_or(0.0);
                    mod_max_abs_diff = mod_max_abs_diff.max((sv - vv).abs());
                }
            }
        }
        for i in 0..frames {
            scratch.track_l[i] = simd_bus_l[i] + simd_send_l[i] * 0.25;
            scratch.track_r[i] = simd_bus_r[i] + simd_send_r[i] * 0.25;
        }
        simd_limiter.process_block(
            &scratch.track_l[..frames],
            &scratch.track_r[..frames],
            &mut simd_out_l[..frames],
            &mut simd_out_r[..frames],
        );
        simd_elapsed_us += t1.elapsed().as_secs_f64() * 1_000_000.0;

        scalar_master_history_l.extend_from_slice(&scalar_out_l[..frames]);
        scalar_master_history_r.extend_from_slice(&scalar_out_r[..frames]);
        simd_master_history_l.extend_from_slice(&simd_out_l[..frames]);
        simd_master_history_r.extend_from_slice(&simd_out_r[..frames]);
    }

    let mut limiter_max_abs_diff = 0.0_f64;
    for i in 0..scalar_master_history_l.len() {
        limiter_max_abs_diff = limiter_max_abs_diff
            .max((scalar_master_history_l[i] - simd_master_history_l[i]).abs())
            .max((scalar_master_history_r[i] - simd_master_history_r[i]).abs());
    }

    let audio_duration_us = ((config.blocks * frames) as f64 / sr) * 1_000_000.0;
    let scalar_rtf = scalar_elapsed_us / audio_duration_us.max(1e-9);
    let simd_rtf = simd_elapsed_us / audio_duration_us.max(1e-9);
    let rtf_improvement_pct = if scalar_rtf > 0.0 {
        (1.0 - simd_rtf / scalar_rtf) * 100.0
    } else {
        0.0
    };

    Some(Bench64TrackReport {
        scalar_elapsed_us,
        simd_elapsed_us,
        audio_duration_us,
        scalar_rtf,
        simd_rtf,
        rtf_improvement_pct,
        max_abs_diff: limiter_max_abs_diff,
        synth_max_abs_diff,
        eq_max_abs_diff,
        comp_max_abs_diff,
        mod_max_abs_diff,
        limiter_max_abs_diff,
    })
}

#[cfg(test)]
mod tests {
    use assert_no_alloc::assert_no_alloc;

    use super::*;

    #[test]
    fn composite_64track_64sample_parity_and_benchmark() {
        let cfg = Bench64TrackConfig {
            track_count: BENCH_TRACK_COUNT,
            block_frames: BENCH_BLOCK_FRAMES,
            blocks: 24,
            sample_rate_hz: BENCH_SAMPLE_RATE_HZ,
        };
        let report = run_64track_benchmark(cfg).expect("benchmark succeeds");
        eprintln!(
            "BENCH_64TRACK scalar_us={:.2} simd_us={:.2} audio_us={:.2} scalar_rtf={:.4} simd_rtf={:.4} improvement_pct={:.2}% synth_diff={:.3e} eq_diff={:.3e} comp_diff={:.3e} mod_diff={:.3e} limiter_diff={:.3e}",
            report.scalar_elapsed_us,
            report.simd_elapsed_us,
            report.audio_duration_us,
            report.scalar_rtf,
            report.simd_rtf,
            report.rtf_improvement_pct,
            report.synth_max_abs_diff,
            report.eq_max_abs_diff,
            report.comp_max_abs_diff,
            report.mod_max_abs_diff,
            report.limiter_max_abs_diff,
        );
        assert!(
            report.synth_max_abs_diff <= 1e-6,
            "synth_max_abs_diff={}",
            report.synth_max_abs_diff
        );
        assert!(
            report.eq_max_abs_diff <= 1e-6,
            "eq_max_abs_diff={}",
            report.eq_max_abs_diff
        );
        assert!(
            report.comp_max_abs_diff <= 1e-6,
            "comp_max_abs_diff={}",
            report.comp_max_abs_diff
        );
        assert!(
            report.mod_max_abs_diff <= 1e-6,
            "mod_max_abs_diff={}",
            report.mod_max_abs_diff
        );
        assert!(
            report.limiter_max_abs_diff <= 1e-6,
            "limiter_max_abs_diff={}",
            report.limiter_max_abs_diff
        );
        assert!(
            report.max_abs_diff <= 1e-6,
            "composite max_abs_diff={}",
            report.max_abs_diff
        );
        assert!(report.simd_elapsed_us < report.scalar_elapsed_us);
        #[cfg(not(debug_assertions))]
        {
            assert!(
                report.rtf_improvement_pct >= 30.0,
                "expected >= 30% RTF improvement, got {:.2}% (scalar_rtf={:.4}, simd_rtf={:.4})",
                report.rtf_improvement_pct,
                report.scalar_rtf,
                report.simd_rtf
            );
        }
    }

    #[test]
    fn full_64track_simd_hot_path_zero_alloc_stress() {
        let sr = BENCH_SAMPLE_RATE_HZ;
        let frames = BENCH_BLOCK_FRAMES;
        let (mod_sources, mod_routes, mod_targets) = build_track_mod_specs();
        let comp_cfg = default_compressor_config();
        let lim_cfg = default_limiter_config();

        let mut tracks = Vec::with_capacity(BENCH_TRACK_COUNT);
        for t_idx in 0..BENCH_TRACK_COUNT {
            let synth_params = SynthPolyParams {
                waveform: Waveform::Saw,
                attack_ms: 4.0,
                decay_ms: 20.0,
                sustain: 0.65,
                release_ms: 40.0,
                detune_cents: 8.0,
                gain: 0.08,
            };
            let mut synth = SoaVoiceBank::new(synth_params, sr);
            synth.note_on(48 + ((t_idx % 12) as u8), 100, NoteSource::Sequence);
            let eq = StereoThreeBandEq::new(ParametricEqParams::default(), sr);
            let comp = FastSidechainCompressor::new(comp_cfg, sr).expect("valid comp");
            let mod_eval = RouteDrivenModEvaluator::compile(
                sr,
                mod_sources.len(),
                &mod_routes,
                &mod_targets,
                DEFAULT_MOD_CONTROL_INTERVAL,
            )
            .expect("valid mod");
            let mut gl = BranchlessBlockSmoother::new(0.7, 8.0, sr);
            let mut gr = BranchlessBlockSmoother::new(0.7, 8.0, sr);
            let mut gs = BranchlessBlockSmoother::new(0.2, 8.0, sr);
            gl.set_target(0.85);
            gr.set_target(0.65);
            gs.set_target(0.3);
            tracks.push(SimdTrackBench {
                synth,
                eq,
                comp,
                mod_eval,
                gain_l: gl,
                gain_r: gr,
                send_gain: gs,
            });
        }
        let mut limiter = FastMasteringLimiter::new(lim_cfg, sr).expect("valid limiter");
        let mut scratch = EngineScratchBuffers::new();
        let mut eq_l = [0.0_f64; BENCH_BLOCK_FRAMES];
        let mut eq_r = [0.0_f64; BENCH_BLOCK_FRAMES];
        let mut bus_l = [0.0_f64; BENCH_BLOCK_FRAMES];
        let mut bus_r = [0.0_f64; BENCH_BLOCK_FRAMES];
        let mut send_l = [0.0_f64; BENCH_BLOCK_FRAMES];
        let mut send_r = [0.0_f64; BENCH_BLOCK_FRAMES];
        let mut out_l = [0.0_f64; BENCH_BLOCK_FRAMES];
        let mut out_r = [0.0_f64; BENCH_BLOCK_FRAMES];
        let src_vals = [0.5_f64; MAX_TRACK_MOD_SOURCES];

        assert_no_alloc(|| {
            for _ in 0..8 {
                bus_l.fill(0.0);
                bus_r.fill(0.0);
                send_l.fill(0.0);
                send_r.fill(0.0);
                for track in &mut tracks {
                    for _ in 0..frames {
                        track.mod_eval.evaluate_sample(&src_vals);
                    }
                    track.synth.render_block(
                        &mut scratch.track_l[..frames],
                        &mut scratch.track_r[..frames],
                    );
                    track.eq.process_block(
                        &scratch.track_l[..frames],
                        &scratch.track_r[..frames],
                        &mut eq_l,
                        &mut eq_r,
                    );
                    track.comp.process_block(
                        &eq_l,
                        &eq_r,
                        &eq_l,
                        &eq_r,
                        &mut scratch.aux_l[..frames],
                        &mut scratch.aux_r[..frames],
                    );
                    let gl = track.gain_l.advance_block(frames);
                    let gr = track.gain_r.advance_block(frames);
                    let gs = track.send_gain.advance_block(frames);
                    mix_add_stereo_pan_send(
                        &mut bus_l,
                        &mut bus_r,
                        &mut send_l,
                        &mut send_r,
                        &scratch.aux_l[..frames],
                        &scratch.aux_r[..frames],
                        gl,
                        gr,
                        gs,
                    );
                }
                for i in 0..frames {
                    scratch.track_l[i] = bus_l[i] + send_l[i] * 0.25;
                    scratch.track_r[i] = bus_r[i] + send_r[i] * 0.25;
                }
                limiter.process_block(
                    &scratch.track_l[..frames],
                    &scratch.track_r[..frames],
                    &mut out_l,
                    &mut out_r,
                );
            }
        });
        assert!(out_l.iter().all(|s| s.is_finite()));
        assert!(out_r.iter().all(|s| s.is_finite()));
    }
}
