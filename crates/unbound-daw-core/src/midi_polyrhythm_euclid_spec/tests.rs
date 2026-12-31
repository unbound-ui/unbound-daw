use super::{
    AccentMode, EuclidParams, EuclidPattern, EuclidSpecError, EuclidVoiceSpec, bjorklund_steps,
    compute_master_cycle_ticks, default_ppq, gcd_u64, lcm_u64, preset_bossa_nova, preset_cinquillo,
    preset_samba, preset_tresillo, preset_west_african_bell, render_polyrhythm_cycle,
    render_polyrhythm_window, rotate_slots,
};

#[test]
fn canonical_euclidean_presets_match_expected_bitstrings() -> Result<(), EuclidSpecError> {
    assert_eq!(default_ppq(), 960);
    assert_eq!(
        EuclidPattern::from_params(preset_tresillo())?.to_bit_string(),
        "x..x..x."
    );
    assert_eq!(
        EuclidPattern::from_params(preset_cinquillo())?.to_bit_string(),
        "x.xx.xx."
    );
    assert_eq!(
        EuclidPattern::from_params(preset_west_african_bell())?.to_bit_string(),
        "x.xx.x.xx.x."
    );
    assert_eq!(
        EuclidPattern::from_params(preset_bossa_nova())?.to_bit_string(),
        "x..x..x..x..x..."
    );
    assert_eq!(
        EuclidPattern::from_params(preset_samba())?.to_bit_string(),
        "x..x.x.x..x.x.x."
    );
    Ok(())
}

#[test]
fn bjorklund_edge_cases_and_validation() -> Result<(), EuclidSpecError> {
    assert_eq!(bjorklund_steps(8, 0)?, vec![false; 8]);
    assert_eq!(bjorklund_steps(8, 8)?, vec![true; 8]);
    assert_eq!(bjorklund_steps(1, 0)?, vec![false]);
    assert_eq!(bjorklund_steps(1, 1)?, vec![true]);

    let zero_err = bjorklund_steps(0, 0);
    assert_eq!(
        zero_err,
        Err(EuclidSpecError::InvalidSteps {
            steps: 0,
            min: 1,
            max: 256,
        })
    );
    let over_err = bjorklund_steps(257, 1);
    assert_eq!(
        over_err,
        Err(EuclidSpecError::InvalidSteps {
            steps: 257,
            min: 1,
            max: 256,
        })
    );
    let pulse_err = bjorklund_steps(8, 9);
    assert_eq!(
        pulse_err,
        Err(EuclidSpecError::PulsesExceedSteps {
            pulses: 9,
            steps: 8
        })
    );
    Ok(())
}

#[test]
fn rotation_positive_negative_and_necklace_equivalence() -> Result<(), EuclidSpecError> {
    let base = EuclidPattern::from_params(EuclidParams::new(8, 3, 0)?)?;
    assert_eq!(base.to_bit_string(), "x..x..x.");

    let shifted_pos = base.rotated(1)?;
    assert_eq!(shifted_pos.to_bit_string(), ".x..x..x");
    assert_eq!(shifted_pos.params.rotation, 1);

    let shifted_neg = base.rotated(-1)?;
    assert_eq!(shifted_neg.to_bit_string(), "..x..x.x");
    assert_eq!(shifted_neg.params.rotation, 7);

    let full_wrap = base.rotated(16)?;
    assert_eq!(full_wrap.to_bit_string(), base.to_bit_string());

    assert_eq!(base.necklace_canonical(), shifted_pos.necklace_canonical());
    assert_eq!(base.necklace_canonical(), shifted_neg.necklace_canonical());

    let shifted_slots = rotate_slots(&base.slots, 2);
    assert_eq!(shifted_slots, base.rotated(2)?.slots);
    assert_eq!(shifted_pos.phase_shift_to_downbeat(), 7);
    assert_eq!(base.phase_shift_to_downbeat(), 0);
    Ok(())
}

#[test]
fn ioi_inversion_and_density_properties() -> Result<(), EuclidSpecError> {
    let pattern = EuclidPattern::from_params(EuclidParams::new(8, 3, 0)?)?;
    let ioi = pattern.inter_onset_intervals();
    assert_eq!(ioi, vec![3, 3, 2]);
    let sum: u16 = ioi.iter().sum();
    assert_eq!(sum, 8);
    assert_eq!(pattern.density_basis_points(), 3750);
    assert!(pattern.is_hit(0));
    assert!(pattern.is_hit(8));
    assert!(!pattern.is_hit(1));

    let inv = pattern.inverted()?;
    assert_eq!(inv.pulse_count(), 5);
    assert_eq!(inv.to_bit_string(), ".xx.xx.x");
    let double_inv = inv.inverted()?;
    assert_eq!(double_inv.slots, pattern.slots);
    Ok(())
}

#[test]
fn polyrhythm_schedule_lcm_coincidence_and_window() -> Result<(), EuclidSpecError> {
    assert_eq!(gcd_u64(12, 8), 4);
    assert_eq!(lcm_u64(720, 960)?, 2880);
    assert_eq!(
        lcm_u64(u64::MAX, 2),
        Err(EuclidSpecError::CycleLengthOverflow { a: u64::MAX, b: 2 })
    );

    let v1 = EuclidVoiceSpec::with_defaults(1, 9, 36, EuclidParams::new(3, 2, 0)?, 240)?;
    let v2 = EuclidVoiceSpec {
        voice_id: 2,
        channel: 9,
        midi_note: 38,
        params: EuclidParams::new(4, 3, 0)?,
        step_ticks: 240,
        gate_ticks: 120,
        normal_velocity: 70,
        accent_velocity: 118,
        accent_mode: AccentMode::LongestGapAccent,
    };

    let master = compute_master_cycle_ticks(&[v1, v2])?;
    assert_eq!(master, 2880);

    let schedule = render_polyrhythm_cycle(&[v1, v2], 1)?;
    assert_eq!(schedule.master_cycle_ticks, 2880);
    assert_eq!(schedule.summary.voice_count, 2);
    assert_eq!(schedule.summary.per_voice_counts.get(&1), Some(&8));
    assert_eq!(schedule.summary.per_voice_counts.get(&2), Some(&9));
    assert_eq!(schedule.summary.total_events, 17);
    assert!(schedule.summary.coincident_ticks.contains(&0));
    assert!(schedule.summary.coincident_ticks.contains(&1440));

    let first_v1 = schedule
        .events
        .iter()
        .find(|e| e.voice_id == 1 && e.onset_tick == 0);
    assert_eq!(first_v1.map(|e| e.accented), Some(true));
    assert_eq!(first_v1.map(|e| e.velocity), Some(112));

    let window = render_polyrhythm_window(&[v1, v2], 480, 1440)?;
    assert!(
        window
            .iter()
            .all(|e| e.onset_tick >= 480 && e.onset_tick < 1440)
    );
    assert_eq!(window.len(), 5);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_validation_rejects_bad_inputs() {
    let err_steps = EuclidSpecError::InvalidSteps {
        steps: 0,
        min: 1,
        max: 256,
    };
    assert!(err_steps.to_string().contains("欧几里得步数无效"));

    let err_dup = EuclidSpecError::DuplicateVoiceId { voice_id: 3 };
    assert!(err_dup.to_string().contains("声部编号重复"));

    let bad_channel = EuclidVoiceSpec::with_defaults(1, 16, 36, preset_tresillo(), 240);
    assert_eq!(
        bad_channel,
        Err(EuclidSpecError::InvalidChannel { channel: 16 })
    );

    let bad_window = render_polyrhythm_window(&[], 100, 100);
    assert_eq!(bad_window, Err(EuclidSpecError::EmptyVoiceSet));

    let valid_voice = EuclidVoiceSpec::with_defaults(1, 0, 60, preset_tresillo(), 240);
    if let Ok(voice) = valid_voice {
        assert_eq!(
            render_polyrhythm_window(&[voice], 500, 100),
            Err(EuclidSpecError::InvalidTickWindow {
                start_tick: 500,
                end_tick: 100,
            })
        );
        assert_eq!(
            render_polyrhythm_cycle(&[voice, voice], 1),
            Err(EuclidSpecError::DuplicateVoiceId { voice_id: 1 })
        );
        assert_eq!(
            render_polyrhythm_cycle(&[voice], 0),
            Err(EuclidSpecError::InvalidCycleCount { cycles: 0, max: 64 })
        );
    }
}
