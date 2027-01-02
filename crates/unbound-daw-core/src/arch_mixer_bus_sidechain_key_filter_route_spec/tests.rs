use super::{
    AuditionOutputBus, AuditionPolicy, BusKind, ChannelSelection, FilterSlope, KeyAuditionMode,
    PolarityInvert, SidechainKeyFilter, SidechainNode, SidechainRouteError, SidechainRouteSpec,
    SidechainRoutingTable, TapPoint,
};
use std::collections::BTreeSet;

fn make_table(policy: AuditionPolicy) -> SidechainRoutingTable {
    let table_res = SidechainRoutingTable::new(
        48_000,
        2,
        policy,
        AuditionOutputBus::ControlRoomMonitor,
        -12.0,
    );
    assert!(table_res.is_ok());
    let mut table = match table_res {
        Ok(t) => t,
        Err(e) => return make_fallback_error(e),
    };
    assert!(
        table
            .register_node(SidechainNode {
                id: "kick".to_owned(),
                label: "底鼓".to_owned(),
                kind: BusKind::AudioTrack,
                channel_count: 2,
            })
            .is_ok()
    );
    assert!(
        table
            .register_node(SidechainNode {
                id: "bass".to_owned(),
                label: "贝斯".to_owned(),
                kind: BusKind::InstrumentTrack,
                channel_count: 2,
            })
            .is_ok()
    );
    assert!(
        table
            .register_node(SidechainNode {
                id: "vocal".to_owned(),
                label: "人声".to_owned(),
                kind: BusKind::AudioTrack,
                channel_count: 4,
            })
            .is_ok()
    );
    assert!(
        table
            .register_node(SidechainNode {
                id: "master".to_owned(),
                label: "主总线".to_owned(),
                kind: BusKind::MasterBus,
                channel_count: 2,
            })
            .is_ok()
    );
    table
}

fn make_fallback_error(_err: SidechainRouteError) -> SidechainRoutingTable {
    let res = SidechainRoutingTable::new(
        48_000,
        1,
        AuditionPolicy::ExclusiveSingle,
        AuditionOutputBus::ControlRoomMonitor,
        0.0,
    );
    match res {
        Ok(t) => t,
        Err(_) => loop {},
    }
}

fn make_route(
    route_id: &str,
    source_id: &str,
    target_id: &str,
    tap_point: TapPoint,
    selection: ChannelSelection,
) -> SidechainRouteSpec {
    SidechainRouteSpec {
        route_id: route_id.to_owned(),
        source_id: source_id.to_owned(),
        target_id: target_id.to_owned(),
        tap_point,
        selection,
        trim_db: 0.0,
        polarity: PolarityInvert::Normal,
        filter: SidechainKeyFilter::default(),
        enabled: true,
        delay_compensation_samples: 0,
        revision: 0,
    }
}

#[test]
fn add_route_and_build_execution_plan() {
    let mut table = make_table(AuditionPolicy::ExclusiveSingle);
    let mut route = make_route(
        "r1",
        "kick",
        "bass",
        TapPoint::PreFader,
        ChannelSelection::StereoPair { left: 0, right: 1 },
    );
    route.trim_db = -6.0;
    route.polarity = PolarityInvert::Inverted;
    route.filter.hpf_enabled = true;
    route.filter.hpf_freq_hz = 120.0;
    route.filter.hpf_slope = FilterSlope::Slope24Db;
    route.delay_compensation_samples = 64;

    assert!(table.add_route(route).is_ok());
    assert!(
        table
            .set_audition("r1", KeyAuditionMode::PostFilterKey)
            .is_ok()
    );

    let plan = match table.build_execution_plan() {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "执行计划构建失败: {e}");
            return;
        }
    };
    assert_eq!(plan.len(), 1);
    let item = &plan[0];
    assert_eq!(item.resolved_channels, vec![0, 1]);
    assert_eq!(item.tap_point, TapPoint::PreFader);
    assert!(item.filter_active);
    assert!(item.is_audition_monitored);
    assert_eq!(item.audition_mode, KeyAuditionMode::PostFilterKey);
    assert!(item.linear_gain < -0.49 && item.linear_gain > -0.52);
    assert_eq!(item.delay_compensation_samples, 64);

    let summary = table.summary();
    assert_eq!(summary.total_nodes, 4);
    assert_eq!(summary.total_routes, 1);
    assert_eq!(summary.enabled_routes, 1);
    assert_eq!(summary.filtered_routes, 1);
    assert_eq!(summary.auditioned_routes, 1);
}

#[test]
fn reject_invalid_channel_selection_and_master_source() {
    let mut table = make_table(AuditionPolicy::ExclusiveSingle);

    let bad_mono = make_route(
        "r_bad_mono",
        "kick",
        "bass",
        TapPoint::PostFader,
        ChannelSelection::MonoChannel(2),
    );
    assert!(matches!(
        table.add_route(bad_mono),
        Err(SidechainRouteError::ChannelIndexOutOfRange {
            channel: 2,
            available: 2
        })
    ));

    let bad_pair = make_route(
        "r_bad_pair",
        "kick",
        "bass",
        TapPoint::PostFader,
        ChannelSelection::StereoPair { left: 1, right: 1 },
    );
    assert!(matches!(
        table.add_route(bad_pair),
        Err(SidechainRouteError::InvalidChannelPair { .. })
    ));

    let empty_subset = make_route(
        "r_empty",
        "vocal",
        "bass",
        TapPoint::PostPan,
        ChannelSelection::CustomSubset(BTreeSet::new()),
    );
    assert!(matches!(
        table.add_route(empty_subset),
        Err(SidechainRouteError::EmptyChannelSelection)
    ));

    let from_master = make_route(
        "r_master",
        "master",
        "bass",
        TapPoint::PostFader,
        ChannelSelection::SumAll,
    );
    assert!(matches!(
        table.add_route(from_master),
        Err(SidechainRouteError::MasterCannotBeSidechainSource { .. })
    ));
}

#[test]
fn reject_self_loop_and_multi_hop_cycle() {
    let mut table = make_table(AuditionPolicy::AllowMultiMix);

    let self_loop = make_route(
        "r_self",
        "kick",
        "kick",
        TapPoint::PreFader,
        ChannelSelection::SumAll,
    );
    assert!(matches!(
        table.add_route(self_loop),
        Err(SidechainRouteError::SelfFeedbackLoop { .. })
    ));

    assert!(
        table
            .add_route(make_route(
                "r1",
                "kick",
                "bass",
                TapPoint::PreFader,
                ChannelSelection::SumAll,
            ))
            .is_ok()
    );
    assert!(
        table
            .add_route(make_route(
                "r2",
                "bass",
                "vocal",
                TapPoint::PostFader,
                ChannelSelection::SumAll,
            ))
            .is_ok()
    );
    let cycle = make_route(
        "r3",
        "vocal",
        "kick",
        TapPoint::PostFader,
        ChannelSelection::SumAll,
    );
    assert!(matches!(
        table.add_route(cycle),
        Err(SidechainRouteError::CycleDetected { .. })
    ));
}

#[test]
fn validate_key_filter_and_nyquist_clamping() {
    let mut filter = SidechainKeyFilter::default();
    filter.hpf_enabled = true;
    filter.lpf_enabled = true;
    filter.hpf_freq_hz = 2_000.0;
    filter.lpf_freq_hz = 1_000.0;
    assert!(matches!(
        filter.validate(),
        Err(SidechainRouteError::InvalidFilterOrder { .. })
    ));

    filter.lpf_freq_hz = 18_000.0;
    filter.bell_enabled = true;
    filter.bell_gain_db = 3.0;
    filter.bell_q = 2.0;
    assert!(filter.validate().is_ok());
    let (safe_hpf, safe_lpf) = filter.clamp_to_nyquist(22_050);
    assert!((safe_hpf - 2_000.0).abs() < 0.01);
    assert!(safe_lpf <= 22_050.0 * 0.49 + 0.01);
}

#[test]
fn exclusive_vs_multi_audition_and_cleanup() {
    let mut excl = make_table(AuditionPolicy::ExclusiveSingle);
    assert!(
        excl.add_route(make_route(
            "r1",
            "kick",
            "bass",
            TapPoint::PreFader,
            ChannelSelection::SumAll,
        ))
        .is_ok()
    );
    assert!(
        excl.add_route(make_route(
            "r2",
            "vocal",
            "bass",
            TapPoint::PostFader,
            ChannelSelection::LeftRightMid,
        ))
        .is_ok()
    );

    assert!(
        excl.set_audition("r1", KeyAuditionMode::PreFilterKey)
            .is_ok()
    );
    assert!(matches!(
        excl.set_audition("r2", KeyAuditionMode::PostFilterKey),
        Err(SidechainRouteError::AuditionConflict { .. })
    ));
    assert!(excl.set_audition("r1", KeyAuditionMode::Off).is_ok());
    assert!(
        excl.set_audition("r2", KeyAuditionMode::PostFilterKey)
            .is_ok()
    );
    assert!(excl.remove_route("r2").is_ok());
    assert!(!excl.audition_state().is_active());

    let mut multi = make_table(AuditionPolicy::AllowMultiMix);
    assert!(
        multi
            .add_route(make_route(
                "r1",
                "kick",
                "bass",
                TapPoint::PreFader,
                ChannelSelection::SumAll,
            ))
            .is_ok()
    );
    assert!(
        multi
            .add_route(make_route(
                "r2",
                "vocal",
                "bass",
                TapPoint::PostFader,
                ChannelSelection::LeftRightSide,
            ))
            .is_ok()
    );
    assert!(
        multi
            .set_audition("r1", KeyAuditionMode::PreFilterKey)
            .is_ok()
    );
    assert!(
        multi
            .set_audition("r2", KeyAuditionMode::PostFilterKey)
            .is_ok()
    );
    assert_eq!(multi.audition_state().active_routes.len(), 2);
    assert_eq!(multi.clear_audition(), 2);
}

#[test]
fn revision_conflict_and_capacity_limit() {
    let mut table = make_table(AuditionPolicy::ExclusiveSingle);
    assert!(
        table
            .add_route(make_route(
                "r1",
                "kick",
                "bass",
                TapPoint::PreInsert,
                ChannelSelection::MonoChannel(0),
            ))
            .is_ok()
    );
    assert!(
        table
            .add_route(make_route(
                "r2",
                "vocal",
                "bass",
                TapPoint::PreFader,
                ChannelSelection::MonoChannel(1),
            ))
            .is_ok()
    );
    assert!(
        table
            .register_node(SidechainNode {
                id: "snare".to_owned(),
                label: "军鼓".to_owned(),
                kind: BusKind::AudioTrack,
                channel_count: 2,
            })
            .is_ok()
    );
    assert!(matches!(
        table.add_route(make_route(
            "r3",
            "snare",
            "bass",
            TapPoint::PostFader,
            ChannelSelection::SumAll,
        )),
        Err(SidechainRouteError::ChannelCapacityExceeded { max_inputs: 2, .. })
    ));

    assert!(table.set_tap_point("r1", 1, TapPoint::PostPan).is_ok());
    assert!(matches!(
        table.set_tap_point("r1", 1, TapPoint::PreFader),
        Err(SidechainRouteError::InvalidRevision {
            expected: 1,
            actual: 2
        })
    ));
    assert!(
        table
            .set_channel_selection("r1", 2, ChannelSelection::StereoPair { left: 0, right: 1 })
            .is_ok()
    );
    let mut flt = SidechainKeyFilter::default();
    flt.lpf_enabled = true;
    flt.lpf_freq_hz = 6_000.0;
    assert!(table.set_filter("r1", 3, flt).is_ok());

    let updated = match table.get_route("r1") {
        Some(r) => r,
        None => {
            assert!(false, "应当找到路由 r1");
            return;
        }
    };
    assert_eq!(updated.revision, 4);
    assert_eq!(updated.tap_point, TapPoint::PostPan);
    assert!(updated.filter.is_active());
    assert!(!table.audit_log().is_empty());
}

#[test]
fn error_messages_are_chinese() {
    let err = SidechainRouteError::SelfFeedbackLoop {
        node_id: "kick".to_owned(),
    };
    let text = err.to_string();
    assert!(text.contains("禁止自环"));
    assert!(text.contains("kick"));
}
