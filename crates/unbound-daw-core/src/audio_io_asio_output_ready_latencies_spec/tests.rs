use super::*;

fn sample_capabilities(support: AsioOutputReadySupport) -> AsioDriverCapabilities {
    AsioDriverCapabilities {
        driver_name: "Steinberg Reference ASIO".to_string(),
        sample_rate_hz: 48_000,
        min_buffer_size_frames: 64,
        max_buffer_size_frames: 2_048,
        preferred_buffer_size_frames: 128,
        buffer_granularity: -1,
        input_channels: 8,
        output_channels: 8,
        output_ready_support: support,
        supports_time_info: true,
        supports_sample_rate_change: true,
    }
}

fn channel_set(ids: &[u16]) -> BTreeSet<u16> {
    ids.iter().copied().collect()
}

fn make_running_engine(support: AsioOutputReadySupport) -> AsioOutputReadySpecEngine {
    let maybe_engine = AsioOutputReadySpecEngine::new(
        sample_capabilities(support),
        AsioOptimizationPolicy::default(),
    )
    .ok();
    assert!(maybe_engine.is_some());
    let mut engine = match maybe_engine {
        Some(value) => value,
        None => loop {},
    };
    assert_eq!(engine.initialize(), Ok(()));
    assert_eq!(
        engine.prepare_buffers(128, channel_set(&[0, 1]), channel_set(&[0, 1])),
        Ok(())
    );
    assert!(engine.update_latencies(144, 272, 16, 16).is_ok());
    assert_eq!(engine.start(), Ok(()));
    engine
}

#[test]
fn lifecycle_and_latency_reduction_with_output_ready() {
    let engine = make_running_engine(AsioOutputReadySupport::Supported);
    assert_eq!(engine.state(), AsioEngineState::Running);
    assert!(engine.should_issue_output_ready());

    let query = match engine.latency_query() {
        Some(value) => value,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(query.saved_samples_by_output_ready(), 128);
    assert_eq!(query.total_input_latency_samples(), 160);
    assert_eq!(query.raw_output_latency_samples(), 288);
    assert_eq!(query.effective_output_latency_samples(), 160);
    assert_eq!(query.round_trip_samples(), 448);
    assert_eq!(query.effective_round_trip_samples(), 320);

    let raw_ms = query.round_trip_ms();
    let eff_ms = query.effective_round_trip_ms();
    assert!(raw_ms.is_ok());
    assert!(eff_ms.is_ok());
    if let (Ok(raw), Ok(eff)) = (raw_ms, eff_ms) {
        assert!(eff < raw);
    }
}

#[test]
fn buffer_switch_alternation_and_output_ready_commit_succeeds() {
    let mut engine = make_running_engine(AsioOutputReadySupport::Supported);

    let first = engine.verify_and_commit_buffer_switch(AsioBufferSwitchCheckInput {
        cycle_sequence: 1,
        double_buffer_index: 0,
        direct_process: true,
        sample_position: 0,
        switch_entry_ns: 1_000_000,
        render_complete_ns: 1_450_000,
        output_ready_call_ns: Some(1_500_000),
        output_ready_result: Some(AsioOutputReadyResult::Ok),
        switch_exit_ns: 1_600_000,
        committed_output_channels: channel_set(&[0, 1]),
        committed_frames: 128,
    });
    assert!(first.is_ok());
    if let Ok(verdict) = first {
        assert!(verdict.output_ready_effective);
        assert_eq!(verdict.output_ready_lead_ns, Some(100_000));
        assert_eq!(verdict.latency_saved_samples, 128);
        assert!(verdict.warnings.is_empty());
    }

    let second = engine.verify_and_commit_buffer_switch(AsioBufferSwitchCheckInput {
        cycle_sequence: 2,
        double_buffer_index: 1,
        direct_process: true,
        sample_position: 128,
        switch_entry_ns: 3_666_666,
        render_complete_ns: 4_100_000,
        output_ready_call_ns: Some(4_150_000),
        output_ready_result: Some(AsioOutputReadyResult::Ok),
        switch_exit_ns: 4_250_000,
        committed_output_channels: channel_set(&[0, 1]),
        committed_frames: 128,
    });
    assert!(second.is_ok());
    assert_eq!(engine.metrics().total_cycles, 2);
    assert_eq!(engine.metrics().output_ready_ok_cycles, 2);
    assert_eq!(engine.metrics().total_saved_samples_estimate, 256);

    let report = engine.build_audit_report();
    assert!(report.is_ok());
    if let Ok(audit) = report {
        assert!(audit.healthy);
        assert_eq!(audit.total_cycles, 2);
        assert_eq!(audit.saved_samples_by_output_ready, 128);
    }
}

#[test]
fn rejects_non_alternated_double_buffer_index() {
    let mut engine = make_running_engine(AsioOutputReadySupport::Supported);
    let ok = engine.verify_and_commit_buffer_switch(AsioBufferSwitchCheckInput {
        cycle_sequence: 1,
        double_buffer_index: 0,
        direct_process: true,
        sample_position: 0,
        switch_entry_ns: 0,
        render_complete_ns: 200_000,
        output_ready_call_ns: Some(220_000),
        output_ready_result: Some(AsioOutputReadyResult::Ok),
        switch_exit_ns: 300_000,
        committed_output_channels: channel_set(&[0, 1]),
        committed_frames: 128,
    });
    assert!(ok.is_ok());

    let err = engine.verify_and_commit_buffer_switch(AsioBufferSwitchCheckInput {
        cycle_sequence: 2,
        double_buffer_index: 0,
        direct_process: true,
        sample_position: 128,
        switch_entry_ns: 2_700_000,
        render_complete_ns: 2_900_000,
        output_ready_call_ns: None,
        output_ready_result: None,
        switch_exit_ns: 3_000_000,
        committed_output_channels: channel_set(&[0, 1]),
        committed_frames: 128,
    });
    assert_eq!(
        err,
        Err(AsioOutputReadyError::BufferIndexNotAlternated {
            previous_index: 0,
            current_index: 0,
        })
    );
    assert_eq!(engine.metrics().buffer_switch_violations, 1);
}

#[test]
fn rejects_callback_deadline_overrun_and_missing_channel() {
    let mut engine = make_running_engine(AsioOutputReadySupport::Supported);

    let missing_ch = engine.verify_and_commit_buffer_switch(AsioBufferSwitchCheckInput {
        cycle_sequence: 1,
        double_buffer_index: 0,
        direct_process: true,
        sample_position: 0,
        switch_entry_ns: 0,
        render_complete_ns: 100_000,
        output_ready_call_ns: None,
        output_ready_result: None,
        switch_exit_ns: 200_000,
        committed_output_channels: channel_set(&[0]),
        committed_frames: 128,
    });
    assert_eq!(
        missing_ch,
        Err(AsioOutputReadyError::MissingOutputChannelCommit { channel_id: 1 })
    );

    let overrun = engine.verify_and_commit_buffer_switch(AsioBufferSwitchCheckInput {
        cycle_sequence: 1,
        double_buffer_index: 0,
        direct_process: true,
        sample_position: 0,
        switch_entry_ns: 0,
        render_complete_ns: 2_500_000,
        output_ready_call_ns: None,
        output_ready_result: None,
        switch_exit_ns: 3_000_000,
        committed_output_channels: channel_set(&[0, 1]),
        committed_frames: 128,
    });
    assert!(matches!(
        overrun,
        Err(AsioOutputReadyError::CallbackDeadlineExceeded { .. })
    ));
    assert_eq!(engine.metrics().deadline_overruns, 1);
}

#[test]
fn auto_disables_output_ready_after_consecutive_fallbacks() {
    let mut engine = make_running_engine(AsioOutputReadySupport::Supported);
    for step in 0..4u64 {
        let base = step * 3_000_000;
        let res = engine.verify_and_commit_buffer_switch(AsioBufferSwitchCheckInput {
            cycle_sequence: step + 1,
            double_buffer_index: (step % 2) as u8,
            direct_process: true,
            sample_position: step * 128,
            switch_entry_ns: base,
            render_complete_ns: base + 200_000,
            output_ready_call_ns: Some(base + 220_000),
            output_ready_result: Some(AsioOutputReadyResult::NotPresent),
            switch_exit_ns: base + 300_000,
            committed_output_channels: channel_set(&[0, 1]),
            committed_frames: 128,
        });
        assert!(res.is_ok());
    }
    assert_eq!(
        engine.capabilities().output_ready_support,
        AsioOutputReadySupport::DisabledByPolicy
    );
    assert!(!engine.should_issue_output_ready());
    assert_eq!(engine.metrics().output_ready_fallback_cycles, 4);
    assert_eq!(engine.stop(), Ok(()));
}

#[test]
fn rejects_output_ready_when_driver_unsupported() {
    let mut engine = make_running_engine(AsioOutputReadySupport::Unsupported);
    assert!(!engine.should_issue_output_ready());
    let err = engine.verify_and_commit_buffer_switch(AsioBufferSwitchCheckInput {
        cycle_sequence: 1,
        double_buffer_index: 0,
        direct_process: true,
        sample_position: 0,
        switch_entry_ns: 0,
        render_complete_ns: 200_000,
        output_ready_call_ns: Some(210_000),
        output_ready_result: Some(AsioOutputReadyResult::Ok),
        switch_exit_ns: 300_000,
        committed_output_channels: channel_set(&[0, 1]),
        committed_frames: 128,
    });
    assert_eq!(err, Err(AsioOutputReadyError::OutputReadyNotSupported));
}
