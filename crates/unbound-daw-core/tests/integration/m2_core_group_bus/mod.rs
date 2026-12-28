mod transactions_and_persistence;

use std::collections::BTreeMap;

use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::group_bus::{GroupBusMember, GroupBusTopology, GroupBusTopologyError};
use unbound_daw_core::id::{BusId, PatchNodeId, ProjectRevision, TrackId, TransactionId};
use unbound_daw_core::model::{BusTarget, GainDb, ModelError, Pan, Project};
use unbound_daw_core::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection, PortKind, PortName,
    PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

pub(super) fn registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    reg.register(NodeSpec {
        kind: NodeKindId::new("bus.pass").unwrap(),
        ports: vec![PortSpec {
            name: PortName::new("out").unwrap(),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    reg
}

pub(super) fn default_timebase() -> Timebase {
    Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    )
}

pub(super) fn empty_patch(node_id: u64) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new("bus.pass").unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

pub(super) fn non_empty(text: &str) -> NonEmptyString {
    NonEmptyString::new(text.to_string()).unwrap()
}

pub(super) fn build_project_with_tracks(count: u64) -> (TransactionBus, Vec<TrackId>) {
    let reg = registry();
    let project = Project::new(non_empty("GroupBusDemo"), default_timebase());
    let mut bus = TransactionBus::new(project, HistoryConfig::new(64).unwrap(), &reg).unwrap();
    let mut track_ids = Vec::new();
    let mut commands = Vec::new();
    for idx in 1..=count {
        let track_id = TrackId::new(idx);
        track_ids.push(track_id);
        commands.push(Command::AddTrack {
            track_id,
            name: non_empty(&format!("Track {idx}")),
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            patch: empty_patch(1000 + idx),
        });
    }
    let tx = Transaction {
        id: TransactionId::new(100),
        actor: Actor::Human,
        label: non_empty("add tracks"),
        commands,
    };
    bus.dispatch(tx, &reg).unwrap();
    (bus, track_ids)
}

pub(super) fn dispatch_one(
    bus: &mut TransactionBus,
    tx_id: u64,
    label: &str,
    command: Command,
) -> Result<(), BusError> {
    let reg = registry();
    let tx = Transaction {
        id: TransactionId::new(tx_id),
        actor: Actor::Human,
        label: non_empty(label),
        commands: vec![command],
    };
    bus.dispatch(tx, &reg).map(|_| ())
}

pub(super) fn create_group_cmd(
    bus_id: BusId,
    name: &str,
    target: BusTarget,
    collapsed: bool,
    color_index: u8,
    members: Vec<GroupBusMember>,
) -> Command {
    Command::CreateGroupBus {
        bus_id,
        name: non_empty(name),
        gain_db: GainDb::new(-1.5).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        output_target: target,
        collapsed,
        color_index,
        members,
        fx_chain: empty_patch(2000 + bus_id.get()),
    }
}

pub(super) fn strip_revision(project: &Project) -> Project {
    let mut cloned = project.clone();
    cloned.revision = ProjectRevision::INITIAL;
    cloned
}

#[test]
fn nested_group_bus_topology_topo_order_and_cycle_rejection() {
    let (mut bus, tracks) = build_project_with_tracks(3);
    let root_bus = BusId::new(200);
    let child_bus = BusId::new(201);
    let leaf_bus = BusId::new(202);

    dispatch_one(
        &mut bus,
        101,
        "create root",
        create_group_cmd(
            root_bus,
            "Mix Bus",
            BusTarget::Master,
            false,
            2,
            vec![GroupBusMember::Track(tracks[2])],
        ),
    )
    .unwrap();
    dispatch_one(
        &mut bus,
        102,
        "create child",
        create_group_cmd(
            child_bus,
            "Drums",
            BusTarget::Bus(root_bus),
            true,
            5,
            vec![GroupBusMember::Track(tracks[0])],
        ),
    )
    .unwrap();
    dispatch_one(
        &mut bus,
        103,
        "create leaf",
        create_group_cmd(
            leaf_bus,
            "Percussion",
            BusTarget::Bus(child_bus),
            false,
            7,
            vec![GroupBusMember::Track(tracks[1])],
        ),
    )
    .unwrap();

    let snap = bus.snapshot();
    let topo = GroupBusTopology::from_project(&snap).unwrap();
    assert_eq!(topo.group_topo_order(), vec![leaf_bus, child_bus, root_bus]);
    assert_eq!(topo.nesting_depth(root_bus), Some(0));
    assert_eq!(topo.nesting_depth(child_bus), Some(1));
    assert_eq!(topo.nesting_depth(leaf_bus), Some(2));
    assert_eq!(
        topo.ancestors_of_track(tracks[1]),
        vec![leaf_bus, child_bus, root_bus]
    );
    assert_eq!(topo.descendant_groups(root_bus), vec![child_bus, leaf_bus]);
    assert_eq!(
        topo.descendant_tracks(root_bus),
        vec![tracks[0], tracks[1], tracks[2]]
    );
    assert!(topo.would_create_cycle(root_bus, BusTarget::Bus(leaf_bus)));
    assert!(topo.would_create_cycle(child_bus, BusTarget::Bus(child_bus)));
    assert!(!topo.would_create_cycle(leaf_bus, BusTarget::Master));

    let rev_before = bus.revision();
    let snap_before = bus.snapshot();

    let self_loop = dispatch_one(
        &mut bus,
        104,
        "self loop",
        Command::SetGroupBusMix {
            bus_id: child_bus,
            name: None,
            gain_db: None,
            pan: None,
            collapsed: None,
            color_index: None,
            output_target: Some(BusTarget::Bus(child_bus)),
        },
    )
    .unwrap_err();
    assert_eq!(self_loop, BusError::Model(ModelError::BusRoutingCycle));
    assert_eq!(bus.revision(), rev_before);
    assert_eq!(bus.snapshot().as_ref(), snap_before.as_ref());

    let cycle_err = dispatch_one(
        &mut bus,
        105,
        "three node cycle",
        Command::AssignGroupBusMembers {
            target_bus_id: leaf_bus,
            members: vec![GroupBusMember::GroupBus(root_bus)],
        },
    )
    .unwrap_err();
    assert_eq!(cycle_err, BusError::Model(ModelError::BusRoutingCycle));
    assert_eq!(bus.revision(), rev_before);
    assert_eq!(bus.snapshot().as_ref(), snap_before.as_ref());

    let mut cyclic = (*snap_before).clone();
    cyclic.buses.get_mut(&root_bus).unwrap().output_target = BusTarget::Bus(leaf_bus);
    assert_eq!(
        GroupBusTopology::from_project(&cyclic).unwrap_err(),
        GroupBusTopologyError::CycleDetected {
            cycle_path: vec![root_bus, leaf_bus, child_bus, root_bus],
        }
    );
}
