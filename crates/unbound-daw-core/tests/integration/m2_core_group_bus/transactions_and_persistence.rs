use std::collections::BTreeMap;

use unbound_daw_core::bus::{BusError, Command};
use unbound_daw_core::group_bus::{
    GroupBusDissolvePolicy, GroupBusMember, GroupBusMetadata, GroupBusTopology,
    GroupBusTopologyError, group_bus_metadata_or_default, validate_group_bus_routing,
};
use unbound_daw_core::id::{BusId, SendId};
use unbound_daw_core::model::{
    BusKind, BusSend, BusTarget, GainDb, MixerBus, ModelError, Pan, Project, SendTap,
};
use unbound_daw_core::persistence::{decode_json, encode_json};

use super::{
    build_project_with_tracks, create_group_cmd, default_timebase, dispatch_one, empty_patch,
    non_empty, registry, strip_revision,
};

#[test]
fn group_bus_transactions_mute_solo_dissolve_and_symmetric_undo_redo() {
    let (mut bus, tracks) = build_project_with_tracks(3);
    let parent_bus = BusId::new(300);
    let sub_bus = BusId::new(301);
    let return_bus = BusId::new(302);

    dispatch_one(
        &mut bus,
        110,
        "add return",
        Command::AddBus {
            bus_id: return_bus,
            name: non_empty("Reverb"),
            kind: BusKind::Return,
            gain_db: GainDb::new(-6.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            output_target: BusTarget::Master,
            fx_chain: empty_patch(2302),
        },
    )
    .unwrap();

    let mut checkpoints = vec![strip_revision(&bus.snapshot())];

    dispatch_one(
        &mut bus,
        111,
        "create parent",
        create_group_cmd(
            parent_bus,
            "Instruments",
            BusTarget::Master,
            false,
            3,
            vec![GroupBusMember::Track(tracks[0])],
        ),
    )
    .unwrap();
    checkpoints.push(strip_revision(&bus.snapshot()));

    dispatch_one(
        &mut bus,
        112,
        "create sub",
        create_group_cmd(
            sub_bus,
            "Keys",
            BusTarget::Bus(parent_bus),
            true,
            4,
            vec![GroupBusMember::Track(tracks[1])],
        ),
    )
    .unwrap();
    checkpoints.push(strip_revision(&bus.snapshot()));

    dispatch_one(
        &mut bus,
        113,
        "assign track 3",
        Command::AssignGroupBusMembers {
            target_bus_id: sub_bus,
            members: vec![GroupBusMember::Track(tracks[2])],
        },
    )
    .unwrap();
    checkpoints.push(strip_revision(&bus.snapshot()));

    dispatch_one(
        &mut bus,
        114,
        "set mix",
        Command::SetGroupBusMix {
            bus_id: sub_bus,
            name: Some(non_empty("Synth Keys")),
            gain_db: Some(GainDb::new(-3.0).unwrap()),
            pan: Some(Pan::new(0.25).unwrap()),
            collapsed: Some(false),
            color_index: Some(9),
            output_target: None,
        },
    )
    .unwrap();
    checkpoints.push(strip_revision(&bus.snapshot()));

    dispatch_one(
        &mut bus,
        115,
        "solo sub without propagation",
        Command::SetGroupBusMuteSolo {
            bus_id: sub_bus,
            mute: None,
            solo: Some(true),
            propagate_to_members: false,
        },
    )
    .unwrap();
    let snap = bus.snapshot();
    let topo = GroupBusTopology::from_project(&snap).unwrap();
    assert!(
        !topo
            .effective_track_audibility(&snap, tracks[0])
            .unwrap()
            .audible
    );
    let t1 = topo.effective_track_audibility(&snap, tracks[1]).unwrap();
    assert!(t1.audible && t1.soloed_by_ancestor);
    let p_aud = topo.effective_bus_audibility(&snap, parent_bus).unwrap();
    assert!(p_aud.audible && p_aud.soloed_by_descendant);
    checkpoints.push(strip_revision(&snap));

    dispatch_one(
        &mut bus,
        116,
        "mute parent with propagation",
        Command::SetGroupBusMuteSolo {
            bus_id: parent_bus,
            mute: Some(true),
            solo: Some(false),
            propagate_to_members: true,
        },
    )
    .unwrap();
    let snap = bus.snapshot();
    assert!(
        snap.buses[&parent_bus].mute && snap.buses[&sub_bus].mute && !snap.buses[&sub_bus].solo
    );
    assert!(tracks.iter().all(|id| snap.tracks[id].mute));
    checkpoints.push(strip_revision(&snap));

    dispatch_one(
        &mut bus,
        117,
        "detach track 3",
        Command::DetachGroupBusMembers {
            members: vec![GroupBusMember::Track(tracks[2])],
            fallback_target: BusTarget::Master,
        },
    )
    .unwrap();
    assert_eq!(
        bus.snapshot().tracks[&tracks[2]].output_target,
        BusTarget::Master
    );
    checkpoints.push(strip_revision(&bus.snapshot()));

    dispatch_one(
        &mut bus,
        118,
        "add send to sub",
        Command::UpsertTrackSend {
            track_id: tracks[2],
            send: BusSend {
                id: SendId::new(400),
                target_bus: sub_bus,
                gain_db: GainDb::new(-12.0).unwrap(),
                tap: SendTap::PostFader,
                enabled: true,
                extra_fields: BTreeMap::new(),
            },
        },
    )
    .unwrap();
    checkpoints.push(strip_revision(&bus.snapshot()));

    dispatch_one(
        &mut bus,
        119,
        "dissolve sub to parent",
        Command::DissolveGroupBus {
            bus_id: sub_bus,
            policy: GroupBusDissolvePolicy::RerouteMembersToParent,
        },
    )
    .unwrap();
    let snap = bus.snapshot();
    assert!(!snap.buses.contains_key(&sub_bus) && !snap.group_bus_meta.contains_key(&sub_bus));
    assert_eq!(
        snap.tracks[&tracks[1]].output_target,
        BusTarget::Bus(parent_bus)
    );
    assert!(snap.tracks[&tracks[2]].sends.is_empty());
    checkpoints.push(strip_revision(&snap));

    let non_group_err = dispatch_one(
        &mut bus,
        120,
        "reject return dissolve",
        Command::DissolveGroupBus {
            bus_id: return_bus,
            policy: GroupBusDissolvePolicy::RerouteMembersToMaster,
        },
    )
    .unwrap_err();
    assert_eq!(
        non_group_err,
        BusError::Model(ModelError::GroupBus(GroupBusTopologyError::NotAGroupBus(
            return_bus
        )))
    );

    for expected in checkpoints.iter().rev().skip(1) {
        bus.undo().unwrap();
        assert_eq!(&strip_revision(&bus.snapshot()), expected);
    }
    for expected in checkpoints.iter().skip(1) {
        bus.redo().unwrap();
        assert_eq!(&strip_revision(&bus.snapshot()), expected);
    }
}

#[test]
fn persistence_roundtrip_nested_group_bus_and_legacy_schema_v1_compat() {
    let reg = registry();
    let (mut bus, tracks) = build_project_with_tracks(2);
    let bus_a = BusId::new(500);
    let bus_b = BusId::new(501);

    dispatch_one(
        &mut bus,
        130,
        "create a",
        create_group_cmd(
            bus_a,
            "Stem A",
            BusTarget::Master,
            true,
            6,
            vec![GroupBusMember::Track(tracks[0])],
        ),
    )
    .unwrap();
    dispatch_one(
        &mut bus,
        131,
        "create b",
        create_group_cmd(
            bus_b,
            "Stem B",
            BusTarget::Bus(bus_a),
            false,
            11,
            vec![GroupBusMember::Track(tracks[1])],
        ),
    )
    .unwrap();

    let original = bus.snapshot();
    let encoded = encode_json(&original).unwrap();
    let loaded = decode_json(&encoded, &reg).unwrap();
    assert!(loaded.warnings.is_empty());
    assert_eq!(loaded.project, *original);
    validate_group_bus_routing(&loaded.project).unwrap();

    let mut legacy_val: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    let project_obj = legacy_val
        .get_mut("project")
        .unwrap()
        .as_object_mut()
        .unwrap();
    project_obj.remove("group_bus_meta");
    let legacy_loaded = decode_json(&serde_json::to_string(&legacy_val).unwrap(), &reg).unwrap();
    assert!(legacy_loaded.warnings.is_empty());
    assert!(legacy_loaded.project.group_bus_meta.is_empty());
    assert_eq!(
        group_bus_metadata_or_default(&legacy_loaded.project, bus_a),
        GroupBusMetadata::default()
    );
    assert_eq!(
        GroupBusTopology::from_project(&legacy_loaded.project)
            .unwrap()
            .group_topo_order(),
        vec![bus_b, bus_a]
    );

    let project_obj = legacy_val
        .get_mut("project")
        .unwrap()
        .as_object_mut()
        .unwrap();
    project_obj.remove("buses");
    if let Some(tracks_obj) = project_obj
        .get_mut("tracks")
        .and_then(|v| v.as_object_mut())
    {
        for track_val in tracks_obj.values_mut() {
            track_val.as_object_mut().unwrap().remove("output_target");
        }
    }
    let no_bus_loaded = decode_json(&serde_json::to_string(&legacy_val).unwrap(), &reg).unwrap();
    assert!(no_bus_loaded.warnings.is_empty());
    assert!(no_bus_loaded.project.buses.is_empty());

    let mut standalone = Project::new(non_empty("DirectLegacyBus"), default_timebase());
    standalone.id_allocator.ensure_above(3000).unwrap();
    standalone.buses.insert(
        BusId::new(600),
        MixerBus {
            id: BusId::new(600),
            name: non_empty("LegacyGroup"),
            kind: BusKind::Group,
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            output_target: BusTarget::Master,
            fx_chain: empty_patch(2600),
            extra_fields: BTreeMap::new(),
        },
    );
    let group_entity = GroupBusTopology::from_project(&standalone)
        .unwrap()
        .group(BusId::new(600))
        .unwrap()
        .clone();
    assert!(!group_entity.collapsed && group_entity.color_index == 0);
}
