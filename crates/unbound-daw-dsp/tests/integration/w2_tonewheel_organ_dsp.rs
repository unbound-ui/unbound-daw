use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_core::tonewheel_organ_model::{RotarySpeedMode, ScannerVibratoMode};
use unbound_daw_core::tonewheel_organ_studio_bridge::showcase_organ_studio_state;
use unbound_daw_dsp::nodes::tonewheel_organ_studio::{
    OrganMidiEvent, TonewheelOrganStudioProcessor, core_studio_to_dsp_params,
};
use unbound_daw_dsp::registry::{
    DspNodeRegistry, NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO, NodeCategory,
};
use unbound_daw_dsp::tonewheel_rotary_dsp::DspRotarySpeed;
use unbound_daw_dsp::{BLOCK_FRAMES, node_kind_cpu_weight};

#[test]
fn registry_contains_synth_tonewheel_organ_studio_instrument() {
    let reg = DspNodeRegistry::default_registry();
    let kind = NodeKindId::new(NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO).expect("valid kind id");
    let desc = reg
        .descriptor(&kind)
        .expect("synth.tonewheel_organ_studio must be registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO);
    assert_eq!(desc.category, NodeCategory::Instrument);
    assert!(desc.params.len() >= 18);
    assert!(node_kind_cpu_weight(NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO) > 0.5);
}

#[test]
fn rt_processing_is_zero_heap_alloc_and_denormal_safe() {
    let state = showcase_organ_studio_state();
    let mut proc = TonewheelOrganStudioProcessor::from_core_state(48_000.0, &state);
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    proc.note_on(60, 0.9);
    proc.note_on(64, 0.85);
    proc.note_on(67, 0.85);

    assert_no_alloc(|| {
        for block in 0..32 {
            if block == 10 {
                proc.control_change(11, 108);
            }
            if block == 16 {
                proc.control_change(1, 118);
            }
            if block == 24 {
                proc.note_off(67);
            }
            let _ = proc.process_block_stereo(&mut out_l, &mut out_r);
        }
    });

    let mut max_abs = 0.0_f32;
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
        assert!(out_l[i] == 0.0 || out_l[i].abs() >= 1.0e-30);
        assert!(out_r[i] == 0.0 || out_r[i].abs() >= 1.0e-30);
        max_abs = max_abs.max(out_l[i].abs()).max(out_r[i].abs());
    }
    assert!(max_abs > 0.01, "expected audible organ output: {max_abs}");
}

#[test]
fn rt_128_frame_chunked_matches_offline_render_within_1e6_at_44k1_and_48k() {
    for sample_rate_hz in [44_100.0_f64, 48_000.0_f64] {
        let mut state = showcase_organ_studio_state();
        state.active_engine_mut().scanner_mode = ScannerVibratoMode::Chorus3;
        state.active_engine_mut().scanner_upper_enabled = true;
        state.active_engine_mut().percussion.enabled = true;
        state.active_engine_mut().tube_drive_db = 14.0;
        state.active_engine_mut().rotary.speed_mode = RotarySpeedMode::ChoraleSlow;

        let total_frames = BLOCK_FRAMES * 24;
        let events = [
            OrganMidiEvent::NoteOn {
                frame_offset: 0,
                midi_note: 60,
                velocity: 0.9,
            },
            OrganMidiEvent::NoteOn {
                frame_offset: 0,
                midi_note: 64,
                velocity: 0.85,
            },
            OrganMidiEvent::NoteOn {
                frame_offset: 0,
                midi_note: 67,
                velocity: 0.85,
            },
            OrganMidiEvent::ControlChange {
                frame_offset: BLOCK_FRAMES * 6,
                controller: 1,
                value_u7: 120,
            },
            OrganMidiEvent::ControlChange {
                frame_offset: BLOCK_FRAMES * 12,
                controller: 11,
                value_u7: 96,
            },
            OrganMidiEvent::NoteOff {
                frame_offset: BLOCK_FRAMES * 18,
                midi_note: 64,
            },
        ];

        let mut rt_proc = TonewheelOrganStudioProcessor::from_core_state(sample_rate_hz, &state);
        let mut off_proc = TonewheelOrganStudioProcessor::from_core_state(sample_rate_hz, &state);

        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];

        for chunk in 0..(total_frames / BLOCK_FRAMES) {
            let start = chunk * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            for ev in &events {
                match *ev {
                    OrganMidiEvent::NoteOn {
                        frame_offset,
                        midi_note,
                        velocity,
                    } if frame_offset == start => {
                        rt_proc.note_on(midi_note, f64::from(velocity));
                    }
                    OrganMidiEvent::NoteOff {
                        frame_offset,
                        midi_note,
                    } if frame_offset == start => {
                        rt_proc.note_off(midi_note);
                    }
                    OrganMidiEvent::ControlChange {
                        frame_offset,
                        controller,
                        value_u7,
                    } if frame_offset == start => {
                        rt_proc.control_change(controller, value_u7);
                    }
                    _ => {}
                }
            }
            let _ = rt_proc.process_block_stereo(&mut rt_l[start..end], &mut rt_r[start..end]);
        }

        let offline = off_proc.render_offline_stereo(&events, total_frames);
        let mut max_abs_diff = 0.0_f32;
        let mut energy = 0.0_f64;
        for i in 0..total_frames {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            assert!(offline.left[i].is_finite() && offline.right[i].is_finite());
            max_abs_diff = max_abs_diff
                .max((rt_l[i] - offline.left[i]).abs())
                .max((rt_r[i] - offline.right[i]).abs());
            energy +=
                f64::from(rt_l[i]) * f64::from(rt_l[i]) + f64::from(rt_r[i]) * f64::from(rt_r[i]);
        }
        assert!(
            max_abs_diff <= 1.0e-6,
            "sr={sample_rate_hz} RT vs offline diff exceeded 1e-6: {max_abs_diff}"
        );
        assert!(
            energy > 1.0,
            "sr={sample_rate_hz} expected audible chord energy"
        );
        assert!(
            offline.final_telemetry.horn_rpm > 48.0,
            "sr={sample_rate_hz} expected rotary horn acceleration after CC1 fast switch"
        );
    }
}

#[test]
fn nan_inf_param_immunity_and_cc11_cc1_mapping() {
    let state = showcase_organ_studio_state();
    let mut bad_params = core_studio_to_dsp_params(&state);
    bad_params.tube_drive_db = f32::NAN;
    bad_params.swell_pedal = f32::INFINITY;
    bad_params.crossover_hz = f32::NEG_INFINITY;
    bad_params.mic_angle_deg = f32::NAN;
    bad_params.wet_mix = f32::INFINITY;
    bad_params.output_trim_db = f32::NAN;

    let mut proc = TonewheelOrganStudioProcessor::new(48_000.0);
    proc.update_dsp_params(&bad_params);
    proc.note_on(60, f64::NAN);
    proc.note_on(60, 0.8);
    proc.control_change(11, 100);
    proc.control_change(1, 10);
    assert_eq!(proc.params().rotary_speed, DspRotarySpeed::BrakeStop);
    proc.control_change(1, 64);
    assert_eq!(proc.params().rotary_speed, DspRotarySpeed::ChoraleSlow);
    proc.control_change(1, 120);
    assert_eq!(proc.params().rotary_speed, DspRotarySpeed::TremoloFast);

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..8 {
        let snap = proc.process_block_stereo(&mut out_l, &mut out_r);
        assert!(snap.horn_rpm.is_finite() && snap.drum_rpm.is_finite());
        assert!(snap.output_peak_l.is_finite() && snap.output_peak_r.is_finite());
        for i in 0..BLOCK_FRAMES {
            assert!(out_l[i].is_finite() && out_r[i].is_finite());
        }
    }
}
