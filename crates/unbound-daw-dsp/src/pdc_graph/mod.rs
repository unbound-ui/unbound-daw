pub mod delay_line_f64;
pub mod parallel_mix;
pub mod sidechain_align;
pub mod topology;

use thiserror::Error;

pub use delay_line_f64::{DEFAULT_MAX_PDC_DELAY_SAMPLES, DelayLineF64, StereoDelayLineF64};
pub use parallel_mix::{ParallelMixConfig, ParallelMixTiming, ParallelPdcMixer};
pub use sidechain_align::{SidechainAlignBridge, SidechainAlignPlan, SidechainAlignSpec};
pub use topology::{
    PdcEdgeId, PdcEdgeKind, PdcEdgeSpec, PdcGraphRuntime, PdcGraphSpec, PdcNodeId, PdcNodeKind,
    PdcNodeSpec, SolvedEdgeCompensation, SolvedNodeTiming, SolvedPdcPlan,
};

#[derive(Debug, Clone, Copy)]
pub struct StereoSlice<'a> {
    pub left: &'a [f64],
    pub right: &'a [f64],
}

#[derive(Debug)]
pub struct StereoSliceMut<'a> {
    pub left: &'a mut [f64],
    pub right: &'a mut [f64],
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum PdcGraphError {
    #[error("duplicate pdc node id {}", node_id.0)]
    DuplicateNodeId { node_id: PdcNodeId },
    #[error("duplicate pdc edge id {}", edge_id.0)]
    DuplicateEdgeId { edge_id: PdcEdgeId },
    #[error("unknown pdc node id {}", node_id.0)]
    UnknownNodeId { node_id: PdcNodeId },
    #[error("unknown pdc edge id {}", edge_id.0)]
    UnknownEdgeId { edge_id: PdcEdgeId },
    #[error("invalid pdc runtime node slot {slot}")]
    InvalidNodeSlot { slot: usize },
    #[error("cycle detected in pdc graph involving {} node(s)", nodes.len())]
    CycleDetected { nodes: Vec<PdcNodeId> },
    #[error(
        "edge {} requires {required} samples compensation exceeding limit {limit}",
        edge_id.0
    )]
    CompensationLimitExceeded {
        edge_id: PdcEdgeId,
        required: usize,
        limit: usize,
    },
    #[error("requested delay {requested} exceeds capacity {max_delay_samples}")]
    DelayExceedsCapacity {
        requested: usize,
        max_delay_samples: usize,
    },
    #[error("invalid block size {actual} for max_block_size {max_block_size}")]
    InvalidBlockSize {
        max_block_size: usize,
        actual: usize,
    },
    #[error("buffer length mismatch: expected {expected}, got {actual}")]
    BufferLengthMismatch { expected: usize, actual: usize },
    #[error("invalid non-finite gain {value}")]
    InvalidGain { value: f64 },
    #[error("invalid sample rate {sample_rate_hz}")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("pdc capacity arithmetic overflow")]
    CapacityOverflow,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::f64::consts::PI;

    use assert_no_alloc::assert_no_alloc;

    use super::{
        DEFAULT_MAX_PDC_DELAY_SAMPLES, DelayLineF64, ParallelMixConfig, ParallelPdcMixer,
        PdcEdgeId, PdcEdgeKind, PdcEdgeSpec, PdcGraphError, PdcGraphRuntime, PdcGraphSpec,
        PdcNodeId, PdcNodeKind, PdcNodeSpec, SidechainAlignBridge, SidechainAlignSpec,
        SolvedPdcPlan, StereoDelayLineF64, StereoSlice, StereoSliceMut,
    };

    fn find_peak_sample_index(signal: &[f64]) -> Option<usize> {
        let mut best_idx = None;
        let mut best_abs = 0.0_f64;
        for (idx, &val) in signal.iter().enumerate() {
            let a = val.abs();
            if a > best_abs {
                best_abs = a;
                best_idx = Some(idx);
            }
        }
        if best_abs > 1e-12 { best_idx } else { None }
    }

    fn build_complex_64_track_4_level_graph() -> (PdcGraphSpec, Vec<PdcNodeId>, PdcNodeId, PdcNodeId)
    {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let mut next_edge_id = 1_u64;

        let mut push_edge = |from: PdcNodeId, to: PdcNodeId, kind: PdcEdgeKind, gain: f64| {
            let id = PdcEdgeId(next_edge_id);
            next_edge_id += 1;
            edges.push(PdcEdgeSpec {
                id,
                from,
                to,
                kind,
                gain_linear: gain,
            });
            id
        };

        let mut track_ids = Vec::with_capacity(64);
        for i in 0..64_u64 {
            let id = PdcNodeId(1 + i);
            track_ids.push(id);
            let pre_lat = match i % 4 {
                0 => 0,
                1 => 7,
                2 => 15,
                _ => 23,
            };
            let post_lat = match i % 6 {
                0 => 0,
                1 => 12,
                2 => 31,
                3 => 48,
                4 => 64,
                _ => 19,
            };
            nodes.push(PdcNodeSpec::with_split_latency(
                id,
                PdcNodeKind::Track,
                pre_lat,
                post_lat,
            ));
        }

        let bus_l1_ids: Vec<PdcNodeId> = (0..8_u64).map(|i| PdcNodeId(100 + i)).collect();
        for (idx, &bus_id) in bus_l1_ids.iter().enumerate() {
            let lat = if idx % 2 == 0 { 16 } else { 37 };
            nodes.push(PdcNodeSpec::with_split_latency(
                bus_id,
                PdcNodeKind::GroupBus,
                5,
                lat,
            ));
        }

        let bus_l2_ids: Vec<PdcNodeId> = (0..4_u64).map(|i| PdcNodeId(200 + i)).collect();
        for (idx, &bus_id) in bus_l2_ids.iter().enumerate() {
            let kind = if idx == 1 {
                PdcNodeKind::OversampledProcessor
            } else {
                PdcNodeKind::GroupBus
            };
            let lat = if idx == 1 { 42 } else { 11 * (idx + 1) };
            nodes.push(PdcNodeSpec::new(bus_id, kind, lat));
        }

        let bus_l3_ids = [PdcNodeId(300), PdcNodeId(301)];
        nodes.push(PdcNodeSpec::new(
            bus_l3_ids[0],
            PdcNodeKind::LookaheadProcessor,
            64,
        ));
        nodes.push(PdcNodeSpec::new(bus_l3_ids[1], PdcNodeKind::GroupBus, 18));

        let sidechain_bus_id = PdcNodeId(350);
        nodes.push(PdcNodeSpec::new(
            sidechain_bus_id,
            PdcNodeKind::SidechainProcessor,
            24,
        ));

        let aux_pre_id = PdcNodeId(360);
        nodes.push(PdcNodeSpec::new(aux_pre_id, PdcNodeKind::AuxBus, 29));

        let aux_post_id = PdcNodeId(361);
        nodes.push(PdcNodeSpec::new(
            aux_post_id,
            PdcNodeKind::OversampledProcessor,
            53,
        ));

        let bus_l4_id = PdcNodeId(400);
        nodes.push(PdcNodeSpec::new(
            bus_l4_id,
            PdcNodeKind::LookaheadProcessor,
            64,
        ));

        let master_id = PdcNodeId(500);
        nodes.push(PdcNodeSpec::new(master_id, PdcNodeKind::MasterBus, 64));

        for (i, &track_id) in track_ids.iter().enumerate() {
            let l1_bus = bus_l1_ids[i / 8];
            push_edge(track_id, l1_bus, PdcEdgeKind::MainRoute, 1.0);
            if i % 5 == 0 {
                push_edge(track_id, aux_pre_id, PdcEdgeKind::PreFaderSend, 0.5);
            }
            if i % 7 == 0 {
                push_edge(track_id, aux_post_id, PdcEdgeKind::PostFaderSend, 0.5);
            }
        }

        for (i, &l1_bus) in bus_l1_ids.iter().enumerate() {
            let l2_bus = bus_l2_ids[i / 2];
            push_edge(l1_bus, l2_bus, PdcEdgeKind::MainRoute, 1.0);
            if i == 0 || i == 3 {
                push_edge(l1_bus, aux_pre_id, PdcEdgeKind::PreFaderSend, 0.25);
            }
        }

        push_edge(bus_l2_ids[0], bus_l3_ids[0], PdcEdgeKind::MainRoute, 1.0);
        push_edge(bus_l2_ids[1], bus_l3_ids[0], PdcEdgeKind::MainRoute, 1.0);
        push_edge(bus_l2_ids[2], bus_l3_ids[1], PdcEdgeKind::MainRoute, 1.0);
        push_edge(bus_l2_ids[3], sidechain_bus_id, PdcEdgeKind::MainRoute, 1.0);

        push_edge(
            track_ids[0],
            sidechain_bus_id,
            PdcEdgeKind::SidechainKey,
            1.0,
        );
        push_edge(
            bus_l1_ids[2],
            sidechain_bus_id,
            PdcEdgeKind::SidechainKey,
            0.5,
        );

        push_edge(bus_l3_ids[0], bus_l4_id, PdcEdgeKind::ParallelWet, 0.5);
        push_edge(bus_l3_ids[1], bus_l4_id, PdcEdgeKind::ParallelDry, 0.5);
        push_edge(sidechain_bus_id, bus_l4_id, PdcEdgeKind::MainRoute, 1.0);
        push_edge(aux_pre_id, bus_l4_id, PdcEdgeKind::PostFaderSend, 0.5);
        push_edge(aux_post_id, bus_l4_id, PdcEdgeKind::PostFaderSend, 0.5);

        push_edge(bus_l4_id, master_id, PdcEdgeKind::MainRoute, 1.0);
        push_edge(track_ids[63], master_id, PdcEdgeKind::ParallelDry, 0.25);

        let spec = PdcGraphSpec {
            nodes,
            edges,
            max_compensation_samples: DEFAULT_MAX_PDC_DELAY_SAMPLES,
        };
        (spec, track_ids, sidechain_bus_id, master_id)
    }

    #[test]
    fn complex_64_track_4_level_topology_converges_with_zero_sample_impulse_error() {
        let (spec, track_ids, sidechain_bus_id, master_id) = build_complex_64_track_4_level_graph();
        let solved = SolvedPdcPlan::solve(&spec).expect("solve complex 64-track DAG");

        assert!(solved.total_graph_latency_samples >= 64);

        let block_size = 128;
        let total_frames = solved.total_graph_latency_samples + 256;
        let blocks = total_frames.div_ceil(block_size);
        let mut runtime = PdcGraphRuntime::from_plan(&solved, block_size).expect("build runtime");

        let impulse_block_l: Vec<f64> = (0..block_size)
            .map(|i| if i == 0 { 1.0 } else { 0.0 })
            .collect();
        let zero_block = vec![0.0_f64; block_size];

        let mut master_history = vec![0.0_f64; blocks * block_size];
        let mut sc_main_history = vec![0.0_f64; blocks * block_size];
        let mut sc_key_history = vec![0.0_f64; blocks * block_size];

        let master_slot = runtime.node_slot(master_id).expect("master slot");
        let sc_slot = runtime.node_slot(sidechain_bus_id).expect("sidechain slot");

        let mut track_slots = Vec::with_capacity(track_ids.len());
        for &tid in &track_ids {
            track_slots.push(runtime.node_slot(tid).expect("track slot"));
        }

        let mut arrival_records: BTreeMap<PdcNodeId, Vec<f64>> = BTreeMap::new();
        for &node_id in &solved.topo_order {
            arrival_records.insert(node_id, vec![0.0_f64; blocks * block_size]);
        }

        for b in 0..blocks {
            assert_no_alloc(|| {
                runtime
                    .clear_external_inputs(block_size)
                    .expect("clear inputs");
                if b == 0 {
                    for &slot in &track_slots {
                        runtime
                            .write_external_input(
                                slot,
                                StereoSlice {
                                    left: &impulse_block_l,
                                    right: &impulse_block_l,
                                },
                            )
                            .expect("write impulse");
                    }
                } else {
                    for &slot in &track_slots {
                        runtime
                            .write_external_input(
                                slot,
                                StereoSlice {
                                    left: &zero_block,
                                    right: &zero_block,
                                },
                            )
                            .expect("write silence");
                    }
                }
                runtime.process_block(block_size).expect("process block");
            });

            let base = b * block_size;
            let master_out = runtime
                .node_output(master_slot, block_size)
                .expect("master out");
            master_history[base..base + block_size].copy_from_slice(master_out.left);

            let sc_main = runtime
                .node_main_input(sc_slot, block_size)
                .expect("sc main in");
            sc_main_history[base..base + block_size].copy_from_slice(sc_main.left);

            let sc_key = runtime
                .node_sidechain_key_input(sc_slot, block_size)
                .expect("sc key in");
            sc_key_history[base..base + block_size].copy_from_slice(sc_key.left);

            for (slot, &node_id) in solved.topo_order.iter().enumerate() {
                let main_in = runtime
                    .node_main_input(slot, block_size)
                    .expect("node main in");
                if let Some(hist) = arrival_records.get_mut(&node_id) {
                    hist[base..base + block_size].copy_from_slice(main_in.left);
                }
            }
        }

        let master_timing = solved.node_timing(master_id).expect("master timing");
        let master_peak = find_peak_sample_index(&master_history).expect("master impulse peak");
        assert_eq!(master_peak, master_timing.output_latency_samples);
        for (idx, &sample) in master_history.iter().enumerate() {
            if idx != master_peak {
                assert!(
                    sample.abs() <= 1e-12,
                    "unexpected smeared impulse energy {sample} at sample {idx} (expected single peak at {master_peak})"
                );
            }
        }

        for (&node_id, hist) in &arrival_records {
            let timing = solved.node_timing(node_id).expect("node timing");
            let peak = find_peak_sample_index(hist).expect("node arrival peak");
            assert_eq!(
                peak, timing.input_arrival_latency_samples,
                "node {} arrival mismatch",
                node_id.0
            );
            for (idx, &sample) in hist.iter().enumerate() {
                if idx != peak {
                    assert!(
                        sample.abs() <= 1e-12,
                        "node {} has smeared impulse energy {sample} at {idx}, expected crisp alignment at {peak}",
                        node_id.0
                    );
                }
            }
        }

        let sc_timing = solved.node_timing(sidechain_bus_id).expect("sc timing");
        let sc_main_peak = find_peak_sample_index(&sc_main_history).expect("sc main peak");
        let sc_key_peak = find_peak_sample_index(&sc_key_history).expect("sc key peak");
        assert_eq!(sc_main_peak, sc_timing.input_arrival_latency_samples);
        assert_eq!(sc_key_peak, sc_timing.input_arrival_latency_samples);
        assert_eq!(sc_main_peak, sc_key_peak);
    }

    #[test]
    fn parallel_dry_wet_64_sample_bus_has_flat_frequency_response_within_0_01_db() {
        let sample_rate_hz = 48_000.0;
        let wet_bus_latency = 64_usize;
        let block_size = 128_usize;

        let mut wet_bus_sim =
            StereoDelayLineF64::new(256, block_size, wet_bus_latency).expect("wet bus sim");
        let mut mixer = ParallelPdcMixer::new(ParallelMixConfig {
            dry_path_latency_samples: 0,
            wet_path_latency_samples: wet_bus_latency,
            max_delay_samples: 256,
            max_block_size: block_size,
            sample_rate_hz,
            smoothing_tau_ms: 5.0,
            initial_dry_gain: 0.5,
            initial_wet_gain: 0.5,
        })
        .expect("create parallel mixer");

        let mut test_freqs = Vec::with_capacity(80);
        for k in 0..64 {
            let ratio = k as f64 / 63.0;
            test_freqs.push(20.0 * (20_000.0 / 20.0_f64).powf(ratio));
        }
        for k in 0..16 {
            let notch = ((2 * k + 1) as f64 * sample_rate_hz) / (2.0 * wet_bus_latency as f64);
            if notch <= 20_000.0 {
                test_freqs.push(notch);
            }
        }

        let mut dry_l = vec![0.0_f64; block_size];
        let mut dry_r = vec![0.0_f64; block_size];
        let mut wet_l = vec![0.0_f64; block_size];
        let mut wet_r = vec![0.0_f64; block_size];
        let mut out_l = vec![0.0_f64; block_size];
        let mut out_r = vec![0.0_f64; block_size];

        let mut max_abs_deviation_db = 0.0_f64;
        for &freq_hz in &test_freqs {
            wet_bus_sim.reset();
            mixer.reset();

            let total_blocks = 16;
            let settle_blocks = 4;
            let mut sum_sq_in = 0.0_f64;
            let mut sum_sq_out = 0.0_f64;

            for b in 0..total_blocks {
                for i in 0..block_size {
                    let n = (b * block_size + i) as f64;
                    let s = (2.0 * PI * freq_hz * n / sample_rate_hz).sin();
                    dry_l[i] = s;
                    dry_r[i] = s;
                }

                assert_no_alloc(|| {
                    wet_bus_sim
                        .process_block(
                            StereoSlice {
                                left: &dry_l,
                                right: &dry_r,
                            },
                            StereoSliceMut {
                                left: &mut wet_l,
                                right: &mut wet_r,
                            },
                        )
                        .expect("sim wet bus");
                    mixer
                        .process_block(
                            StereoSlice {
                                left: &dry_l,
                                right: &dry_r,
                            },
                            StereoSlice {
                                left: &wet_l,
                                right: &wet_r,
                            },
                            StereoSliceMut {
                                left: &mut out_l,
                                right: &mut out_r,
                            },
                        )
                        .expect("mix parallel");
                });

                if b >= settle_blocks {
                    for (i, &actual) in out_l.iter().enumerate() {
                        let n_delayed = (b * block_size + i - wet_bus_latency) as f64;
                        let expected = (2.0 * PI * freq_hz * n_delayed / sample_rate_hz).sin();
                        sum_sq_in += expected * expected;
                        sum_sq_out += actual * actual;
                        assert!(
                            (actual - expected).abs() <= 1e-12,
                            "phase/amplitude mismatch at {freq_hz:.2} Hz: got {actual}, expected {expected}"
                        );
                    }
                }
            }

            let rms_in = (sum_sq_in / ((total_blocks - settle_blocks) * block_size) as f64).sqrt();
            let rms_out =
                (sum_sq_out / ((total_blocks - settle_blocks) * block_size) as f64).sqrt();
            let gain_db = 20.0 * (rms_out / rms_in).log10();
            max_abs_deviation_db = max_abs_deviation_db.max(gain_db.abs());
            assert!(
                gain_db.abs() <= 0.01,
                "frequency {freq_hz:.2} Hz deviated by {gain_db:.6} dB (limit +-0.01 dB)"
            );
        }
        assert!(max_abs_deviation_db <= 0.01);
    }

    #[test]
    fn parallel_automated_mode_preserves_zero_sample_phase_alignment_and_zero_alloc() {
        let block_size = 128;
        let wet_latency = 64;
        let mut wet_sim = StereoDelayLineF64::new(256, block_size, wet_latency).expect("wet sim");
        let mut mixer = ParallelPdcMixer::new(ParallelMixConfig {
            dry_path_latency_samples: 0,
            wet_path_latency_samples: wet_latency,
            max_delay_samples: 256,
            max_block_size: block_size,
            sample_rate_hz: 48_000.0,
            smoothing_tau_ms: 2.0,
            initial_dry_gain: 0.2,
            initial_wet_gain: 0.8,
        })
        .expect("mixer");

        let mut dry_l = vec![0.0_f64; block_size];
        let mut dry_r = vec![0.0_f64; block_size];
        let mut wet_l = vec![0.0_f64; block_size];
        let mut wet_r = vec![0.0_f64; block_size];
        let mut out_l = vec![0.0_f64; block_size];
        let mut out_r = vec![0.0_f64; block_size];
        let dry_curve: Vec<f64> = (0..block_size)
            .map(|i| 0.2 + 0.6 * (i as f64 / block_size as f64))
            .collect();
        let wet_curve: Vec<f64> = dry_curve.iter().map(|&g| 1.0 - g).collect();

        dry_l[10] = 1.0;
        dry_r[10] = 1.0;

        assert_no_alloc(|| {
            wet_sim
                .process_block(
                    StereoSlice {
                        left: &dry_l,
                        right: &dry_r,
                    },
                    StereoSliceMut {
                        left: &mut wet_l,
                        right: &mut wet_r,
                    },
                )
                .expect("wet sim");
            mixer
                .process_block_automated(
                    StereoSlice {
                        left: &dry_l,
                        right: &dry_r,
                    },
                    StereoSlice {
                        left: &wet_l,
                        right: &wet_r,
                    },
                    &dry_curve,
                    &wet_curve,
                    StereoSliceMut {
                        left: &mut out_l,
                        right: &mut out_r,
                    },
                )
                .expect("automated mix");
        });

        let expected_idx = 10 + wet_latency;
        let peak_idx = find_peak_sample_index(&out_l).expect("peak");
        assert_eq!(peak_idx, expected_idx);
        for (idx, &v) in out_l.iter().enumerate() {
            if idx != expected_idx {
                assert!(v.abs() <= 1e-12, "smeared energy {v} at {idx}");
            }
        }
    }

    #[test]
    fn sidechain_key_vs_main_trigger_alignment_has_zero_sample_offset() {
        let block_size = 128;
        let main_latency = 96_usize;
        let key_latency = 17_usize;

        let mut main_path_sim =
            StereoDelayLineF64::new(256, block_size, main_latency).expect("main sim");
        let mut key_path_sim =
            StereoDelayLineF64::new(256, block_size, key_latency).expect("key sim");
        let mut bridge = SidechainAlignBridge::new(SidechainAlignSpec {
            main_path_latency_samples: main_latency,
            key_path_latency_samples: key_latency,
            max_delay_samples: 256,
            max_block_size: block_size,
        })
        .expect("bridge");

        assert_eq!(bridge.plan().aligned_latency_samples, 96);
        assert_eq!(bridge.plan().main_compensation_samples, 0);
        assert_eq!(bridge.plan().key_compensation_samples, 79);

        let blocks = 4;
        let mut src_l = vec![0.0_f64; block_size];
        let mut src_r = vec![0.0_f64; block_size];
        let mut raw_main_l = vec![0.0_f64; block_size];
        let mut raw_main_r = vec![0.0_f64; block_size];
        let mut raw_key_l = vec![0.0_f64; block_size];
        let mut raw_key_r = vec![0.0_f64; block_size];
        let mut aligned_main_l = vec![0.0_f64; block_size];
        let mut aligned_main_r = vec![0.0_f64; block_size];
        let mut aligned_key_l = vec![0.0_f64; block_size];
        let mut aligned_key_r = vec![0.0_f64; block_size];

        let mut main_stream = vec![0.0_f64; blocks * block_size];
        let mut key_stream = vec![0.0_f64; blocks * block_size];

        for b in 0..blocks {
            src_l.fill(0.0);
            src_r.fill(0.0);
            if b == 0 {
                src_l[20] = 1.0;
                src_r[20] = 1.0;
            }

            assert_no_alloc(|| {
                main_path_sim
                    .process_block(
                        StereoSlice {
                            left: &src_l,
                            right: &src_r,
                        },
                        StereoSliceMut {
                            left: &mut raw_main_l,
                            right: &mut raw_main_r,
                        },
                    )
                    .expect("main sim");
                key_path_sim
                    .process_block(
                        StereoSlice {
                            left: &src_l,
                            right: &src_r,
                        },
                        StereoSliceMut {
                            left: &mut raw_key_l,
                            right: &mut raw_key_r,
                        },
                    )
                    .expect("key sim");
                bridge
                    .align_block(
                        StereoSlice {
                            left: &raw_main_l,
                            right: &raw_main_r,
                        },
                        StereoSlice {
                            left: &raw_key_l,
                            right: &raw_key_r,
                        },
                        StereoSliceMut {
                            left: &mut aligned_main_l,
                            right: &mut aligned_main_r,
                        },
                        StereoSliceMut {
                            left: &mut aligned_key_l,
                            right: &mut aligned_key_r,
                        },
                    )
                    .expect("align");
            });

            let base = b * block_size;
            main_stream[base..base + block_size].copy_from_slice(&aligned_main_l);
            key_stream[base..base + block_size].copy_from_slice(&aligned_key_l);
        }

        let main_trigger = find_peak_sample_index(&main_stream).expect("main trigger");
        let key_trigger = find_peak_sample_index(&key_stream).expect("key trigger");
        assert_eq!(main_trigger, 20 + main_latency);
        assert_eq!(key_trigger, 20 + main_latency);
        assert_eq!(main_trigger.abs_diff(key_trigger), 0);
    }

    #[test]
    fn delay_line_f64_preserves_full_64bit_precision_across_wraparound_and_zero_alloc() {
        let max_delay = 193;
        let block_size = 64;
        let delay = 137;
        let mut line = DelayLineF64::new(max_delay, block_size, delay).expect("delay line");

        let total_samples = 1_024;
        let input: Vec<f64> = (0..total_samples)
            .map(|i| 1.0 + (i as f64) * 1e-13 + ((i as f64) * 0.123_456_789_012_345).sin() * 1e-9)
            .collect();
        let mut output = vec![0.0_f64; total_samples];

        for chunk_idx in 0..(total_samples / block_size) {
            let start = chunk_idx * block_size;
            let end = start + block_size;
            assert_no_alloc(|| {
                line.process_block(&input[start..end], &mut output[start..end])
                    .expect("process delay");
            });
        }

        for (i, &val) in output.iter().enumerate() {
            let expected = if i < delay { 0.0 } else { input[i - delay] };
            assert_eq!(
                val.to_bits(),
                expected.to_bits(),
                "f64 bit mismatch at sample {i}: got {val}, expected {expected}"
            );
        }
    }

    #[test]
    fn cycle_detection_rejects_direct_and_sidechain_loops() {
        let spec = PdcGraphSpec {
            nodes: vec![
                PdcNodeSpec::new(PdcNodeId(1), PdcNodeKind::Track, 8),
                PdcNodeSpec::new(PdcNodeId(2), PdcNodeKind::GroupBus, 16),
                PdcNodeSpec::new(PdcNodeId(3), PdcNodeKind::SidechainProcessor, 32),
            ],
            edges: vec![
                PdcEdgeSpec {
                    id: PdcEdgeId(1),
                    from: PdcNodeId(1),
                    to: PdcNodeId(2),
                    kind: PdcEdgeKind::MainRoute,
                    gain_linear: 1.0,
                },
                PdcEdgeSpec {
                    id: PdcEdgeId(2),
                    from: PdcNodeId(2),
                    to: PdcNodeId(3),
                    kind: PdcEdgeKind::MainRoute,
                    gain_linear: 1.0,
                },
                PdcEdgeSpec {
                    id: PdcEdgeId(3),
                    from: PdcNodeId(3),
                    to: PdcNodeId(1),
                    kind: PdcEdgeKind::SidechainKey,
                    gain_linear: 1.0,
                },
            ],
            max_compensation_samples: DEFAULT_MAX_PDC_DELAY_SAMPLES,
        };

        let err = SolvedPdcPlan::solve(&spec).expect_err("must reject cycle");
        assert!(matches!(err, PdcGraphError::CycleDetected { .. }));
    }
}
