use super::{
    ClientLatencySpec, LatencyCallbackMode, LatencyError, LatencyGraph, PortDirection,
    PortLatencyRange, PortNodeSpec, format_range_zh,
};

fn make_port(
    port_id: u32,
    client_id: u32,
    direction: PortDirection,
    physical: bool,
    terminal: bool,
    own_capture_range: Option<PortLatencyRange>,
    own_playback_range: Option<PortLatencyRange>,
) -> PortNodeSpec {
    PortNodeSpec {
        port_id,
        client_id,
        direction,
        physical,
        terminal,
        own_capture_range,
        own_playback_range,
        cached_capture: PortLatencyRange::zero(),
        cached_playback: PortLatencyRange::zero(),
    }
}

fn build_linear_chain() -> Result<LatencyGraph, LatencyError> {
    let mut graph = LatencyGraph::new();
    graph.add_client(ClientLatencySpec {
        client_id: 1,
        self_min_frames: 0,
        self_max_frames: 0,
        bypass_passthrough: false,
    })?;
    graph.add_client(ClientLatencySpec {
        client_id: 2,
        self_min_frames: 64,
        self_max_frames: 128,
        bypass_passthrough: false,
    })?;
    graph.add_client(ClientLatencySpec {
        client_id: 3,
        self_min_frames: 0,
        self_max_frames: 0,
        bypass_passthrough: false,
    })?;

    graph.add_port(make_port(
        10,
        1,
        PortDirection::Output,
        true,
        true,
        Some(PortLatencyRange::new(16, 32)?),
        None,
    ))?;
    graph.add_port(make_port(
        20,
        2,
        PortDirection::Input,
        false,
        false,
        None,
        None,
    ))?;
    graph.add_port(make_port(
        21,
        2,
        PortDirection::Output,
        false,
        false,
        None,
        None,
    ))?;
    graph.add_port(make_port(
        30,
        3,
        PortDirection::Input,
        true,
        true,
        None,
        Some(PortLatencyRange::new(48, 96)?),
    ))?;

    graph.connect_ports(10, 20)?;
    graph.add_internal_link(20, 21)?;
    graph.connect_ports(21, 30)?;
    Ok(graph)
}

#[test]
fn linear_chain_forward_and_backward_recompute() -> Result<(), LatencyError> {
    let mut graph = build_linear_chain()?;
    let full = graph.run_full_recompute_cycle()?;

    assert_eq!(full.capture.mode, LatencyCallbackMode::Capture);
    assert_eq!(full.playback.mode, LatencyCallbackMode::Playback);
    assert_eq!(full.capture.visited_order, vec![10, 20, 21, 30]);
    assert_eq!(full.playback.visited_order, vec![30, 21, 20, 10]);

    assert_eq!(
        full.capture.ranges.get(&10),
        Some(&PortLatencyRange::new(16, 32)?)
    );
    assert_eq!(
        full.capture.ranges.get(&20),
        Some(&PortLatencyRange::new(16, 32)?)
    );
    assert_eq!(
        full.capture.ranges.get(&21),
        Some(&PortLatencyRange::new(80, 160)?)
    );
    assert_eq!(
        full.capture.ranges.get(&30),
        Some(&PortLatencyRange::new(80, 160)?)
    );

    assert_eq!(
        full.playback.ranges.get(&30),
        Some(&PortLatencyRange::new(48, 96)?)
    );
    assert_eq!(
        full.playback.ranges.get(&21),
        Some(&PortLatencyRange::new(48, 96)?)
    );
    assert_eq!(
        full.playback.ranges.get(&20),
        Some(&PortLatencyRange::new(112, 224)?)
    );
    assert_eq!(
        full.playback.ranges.get(&10),
        Some(&PortLatencyRange::new(112, 224)?)
    );

    for port_id in [10, 20, 21, 30] {
        assert_eq!(
            full.roundtrip_by_port.get(&port_id),
            Some(&PortLatencyRange::new(128, 256)?)
        );
    }
    graph.verify_monotonic_invariants()?;
    assert!(full.capture.changed);
    assert!(full.playback.changed);

    let second = graph.recompute_latency_ranges(LatencyCallbackMode::Capture)?;
    assert!(!second.changed);
    assert!(second.updated_ports.is_empty());
    Ok(())
}

#[test]
fn diamond_merge_takes_min_of_mins_and_max_of_maxes() -> Result<(), LatencyError> {
    let mut graph = LatencyGraph::new();
    for id in [1, 2, 3, 4] {
        let (min_f, max_f) = match id {
            2 => (10, 20),
            3 => (100, 250),
            _ => (0, 0),
        };
        graph.add_client(ClientLatencySpec {
            client_id: id,
            self_min_frames: min_f,
            self_max_frames: max_f,
            bypass_passthrough: false,
        })?;
    }
    graph.add_port(make_port(
        1,
        1,
        PortDirection::Output,
        true,
        true,
        Some(PortLatencyRange::new(5, 10)?),
        None,
    ))?;
    graph.add_port(make_port(
        2,
        2,
        PortDirection::Input,
        false,
        false,
        None,
        None,
    ))?;
    graph.add_port(make_port(
        3,
        2,
        PortDirection::Output,
        false,
        false,
        None,
        None,
    ))?;
    graph.add_port(make_port(
        4,
        3,
        PortDirection::Input,
        false,
        false,
        None,
        None,
    ))?;
    graph.add_port(make_port(
        5,
        3,
        PortDirection::Output,
        false,
        false,
        None,
        None,
    ))?;
    graph.add_port(make_port(
        6,
        4,
        PortDirection::Input,
        true,
        true,
        None,
        Some(PortLatencyRange::new(20, 40)?),
    ))?;

    graph.connect_ports(1, 2)?;
    graph.add_internal_link(2, 3)?;
    graph.connect_ports(3, 6)?;
    graph.connect_ports(1, 4)?;
    graph.add_internal_link(4, 5)?;
    graph.connect_ports(5, 6)?;

    let report = graph.run_full_recompute_cycle()?;
    assert_eq!(
        report.capture.ranges.get(&6),
        Some(&PortLatencyRange::new(15, 260)?)
    );
    assert_eq!(
        report.playback.ranges.get(&1),
        Some(&PortLatencyRange::new(30, 290)?)
    );
    Ok(())
}

#[test]
fn bypass_passthrough_zeroes_internal_delay() -> Result<(), LatencyError> {
    let mut graph = build_linear_chain()?;
    if let Some(client) = graph.clients.get_mut(&2) {
        client.bypass_passthrough = true;
    }
    let full = graph.run_full_recompute_cycle()?;
    assert_eq!(
        full.capture.ranges.get(&21),
        Some(&PortLatencyRange::new(16, 32)?)
    );
    assert_eq!(
        full.playback.ranges.get(&20),
        Some(&PortLatencyRange::new(48, 96)?)
    );
    assert_eq!(
        full.roundtrip_by_port.get(&20),
        Some(&PortLatencyRange::new(64, 128)?)
    );
    Ok(())
}

#[test]
fn cycle_and_direction_errors_are_simplified_chinese() -> Result<(), LatencyError> {
    let mut graph = LatencyGraph::new();
    graph.add_client(ClientLatencySpec {
        client_id: 1,
        self_min_frames: 0,
        self_max_frames: 0,
        bypass_passthrough: false,
    })?;
    graph.add_port(make_port(
        1,
        1,
        PortDirection::Input,
        false,
        false,
        None,
        None,
    ))?;
    graph.add_port(make_port(
        2,
        1,
        PortDirection::Output,
        false,
        false,
        None,
        None,
    ))?;
    graph.add_internal_link(1, 2)?;
    graph.connect_ports(2, 1)?;

    let err = graph.recompute_latency_ranges(LatencyCallbackMode::Capture);
    assert_eq!(err, Err(LatencyError::CycleDetected { remaining_ports: 2 }));
    if let Err(e) = err {
        assert!(e.message_zh().contains("环路"));
    }

    let bad_range = PortLatencyRange::new(64, 32);
    assert_eq!(
        bad_range,
        Err(LatencyError::InvalidRange {
            min_frames: 64,
            max_frames: 32
        })
    );
    if let Err(e) = bad_range {
        assert!(e.message_zh().contains("最小帧数"));
    }

    assert_eq!(
        format_range_zh(PortLatencyRange::new(8, 24)?),
        "最小 8 帧，最大 24 帧"
    );
    Ok(())
}

#[test]
fn overflow_protection_reports_chinese_error() -> Result<(), LatencyError> {
    let mut graph = LatencyGraph::new();
    graph.add_client(ClientLatencySpec {
        client_id: 1,
        self_min_frames: 0,
        self_max_frames: 0,
        bypass_passthrough: false,
    })?;
    graph.add_client(ClientLatencySpec {
        client_id: 2,
        self_min_frames: 100,
        self_max_frames: 200,
        bypass_passthrough: false,
    })?;
    graph.add_port(make_port(
        1,
        1,
        PortDirection::Output,
        true,
        true,
        Some(PortLatencyRange::new(u32::MAX - 10, u32::MAX)?),
        None,
    ))?;
    graph.add_port(make_port(
        2,
        2,
        PortDirection::Input,
        false,
        false,
        None,
        None,
    ))?;
    graph.add_port(make_port(
        3,
        2,
        PortDirection::Output,
        false,
        false,
        None,
        None,
    ))?;
    graph.connect_ports(1, 2)?;
    graph.add_internal_link(2, 3)?;

    let err = graph.recompute_latency_ranges(LatencyCallbackMode::Capture);
    assert!(matches!(err, Err(LatencyError::FrameOverflow { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("溢出"));
    }
    Ok(())
}
