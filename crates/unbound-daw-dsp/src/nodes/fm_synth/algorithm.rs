use serde::{Deserialize, Serialize};

pub const FM_ALGORITHM_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FmModEdge {
    pub source_op: u8,
    pub target_op: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum FmAlgorithm {
    SerialChain = 0,
    DualModToStack = 1,
    BranchMerge = 2,
    SingleSourceSplit = 3,
    DualPairs = 4,
    OneToThree = 5,
    PairPlusTwoCarriers = 6,
    AllParallel = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmAlgorithmTopology {
    pub algorithm: FmAlgorithm,
    pub id: &'static str,
    pub display_name: &'static str,
    pub edges: &'static [FmModEdge],
    pub carrier_mask: u8,
    pub feedback_op: u8,
}

const EDGES_SERIAL_CHAIN: [FmModEdge; 3] = [
    FmModEdge {
        source_op: 4,
        target_op: 3,
    },
    FmModEdge {
        source_op: 3,
        target_op: 2,
    },
    FmModEdge {
        source_op: 2,
        target_op: 1,
    },
];

const EDGES_DUAL_MOD_TO_STACK: [FmModEdge; 3] = [
    FmModEdge {
        source_op: 4,
        target_op: 2,
    },
    FmModEdge {
        source_op: 3,
        target_op: 2,
    },
    FmModEdge {
        source_op: 2,
        target_op: 1,
    },
];

const EDGES_BRANCH_MERGE: [FmModEdge; 3] = [
    FmModEdge {
        source_op: 3,
        target_op: 2,
    },
    FmModEdge {
        source_op: 2,
        target_op: 1,
    },
    FmModEdge {
        source_op: 4,
        target_op: 1,
    },
];

const EDGES_SINGLE_SOURCE_SPLIT: [FmModEdge; 4] = [
    FmModEdge {
        source_op: 4,
        target_op: 3,
    },
    FmModEdge {
        source_op: 4,
        target_op: 2,
    },
    FmModEdge {
        source_op: 3,
        target_op: 1,
    },
    FmModEdge {
        source_op: 2,
        target_op: 1,
    },
];

const EDGES_DUAL_PAIRS: [FmModEdge; 2] = [
    FmModEdge {
        source_op: 4,
        target_op: 3,
    },
    FmModEdge {
        source_op: 2,
        target_op: 1,
    },
];

const EDGES_ONE_TO_THREE: [FmModEdge; 3] = [
    FmModEdge {
        source_op: 4,
        target_op: 3,
    },
    FmModEdge {
        source_op: 4,
        target_op: 2,
    },
    FmModEdge {
        source_op: 4,
        target_op: 1,
    },
];

const EDGES_PAIR_PLUS_TWO_CARRIERS: [FmModEdge; 1] = [FmModEdge {
    source_op: 4,
    target_op: 3,
}];

const EDGES_ALL_PARALLEL: [FmModEdge; 0] = [];

const ALL_ALGORITHMS: [FmAlgorithm; FM_ALGORITHM_COUNT] = [
    FmAlgorithm::SerialChain,
    FmAlgorithm::DualModToStack,
    FmAlgorithm::BranchMerge,
    FmAlgorithm::SingleSourceSplit,
    FmAlgorithm::DualPairs,
    FmAlgorithm::OneToThree,
    FmAlgorithm::PairPlusTwoCarriers,
    FmAlgorithm::AllParallel,
];

const ALL_TOPOLOGIES: [FmAlgorithmTopology; FM_ALGORITHM_COUNT] = [
    FmAlgorithmTopology {
        algorithm: FmAlgorithm::SerialChain,
        id: "alg1_serial",
        display_name: "算法 1：全串联 4→3→2→1",
        edges: &EDGES_SERIAL_CHAIN,
        carrier_mask: 0b0001,
        feedback_op: 4,
    },
    FmAlgorithmTopology {
        algorithm: FmAlgorithm::DualModToStack,
        id: "alg2_dual_mod",
        display_name: "算法 2：双调制汇合 (4+3)→2→1",
        edges: &EDGES_DUAL_MOD_TO_STACK,
        carrier_mask: 0b0001,
        feedback_op: 4,
    },
    FmAlgorithmTopology {
        algorithm: FmAlgorithm::BranchMerge,
        id: "alg3_branch_merge",
        display_name: "算法 3：分支汇合 (3→2+4)→1",
        edges: &EDGES_BRANCH_MERGE,
        carrier_mask: 0b0001,
        feedback_op: 4,
    },
    FmAlgorithmTopology {
        algorithm: FmAlgorithm::SingleSourceSplit,
        id: "alg4_split_merge",
        display_name: "算法 4：单源分支 4→(3+2)→1",
        edges: &EDGES_SINGLE_SOURCE_SPLIT,
        carrier_mask: 0b0001,
        feedback_op: 4,
    },
    FmAlgorithmTopology {
        algorithm: FmAlgorithm::DualPairs,
        id: "alg5_dual_pairs",
        display_name: "算法 5：双对独立 (4→3)+(2→1)",
        edges: &EDGES_DUAL_PAIRS,
        carrier_mask: 0b0101,
        feedback_op: 4,
    },
    FmAlgorithmTopology {
        algorithm: FmAlgorithm::OneToThree,
        id: "alg6_one_to_three",
        display_name: "算法 6：一驱三 4→(3+2+1)",
        edges: &EDGES_ONE_TO_THREE,
        carrier_mask: 0b0111,
        feedback_op: 4,
    },
    FmAlgorithmTopology {
        algorithm: FmAlgorithm::PairPlusTwoCarriers,
        id: "alg7_pair_plus_two",
        display_name: "算法 7：单对加双载波 (4→3)+2+1",
        edges: &EDGES_PAIR_PLUS_TWO_CARRIERS,
        carrier_mask: 0b0111,
        feedback_op: 4,
    },
    FmAlgorithmTopology {
        algorithm: FmAlgorithm::AllParallel,
        id: "alg8_all_parallel",
        display_name: "算法 8：四载波全并联 4+3+2+1",
        edges: &EDGES_ALL_PARALLEL,
        carrier_mask: 0b1111,
        feedback_op: 4,
    },
];

impl FmAlgorithm {
    pub const fn as_index(self) -> usize {
        self as usize
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::SerialChain),
            1 => Some(Self::DualModToStack),
            2 => Some(Self::BranchMerge),
            3 => Some(Self::SingleSourceSplit),
            4 => Some(Self::DualPairs),
            5 => Some(Self::OneToThree),
            6 => Some(Self::PairPlusTwoCarriers),
            7 => Some(Self::AllParallel),
            _ => None,
        }
    }

    pub fn from_float(value: f64) -> Self {
        let clamped = value.round().clamp(0.0, (FM_ALGORITHM_COUNT - 1) as f64) as usize;
        Self::from_index(clamped).unwrap_or(Self::DualPairs)
    }

    pub fn from_id(id: &str) -> Option<Self> {
        ALL_TOPOLOGIES
            .iter()
            .find(|topo| topo.id == id)
            .map(|topo| topo.algorithm)
    }

    pub const fn topology(self) -> &'static FmAlgorithmTopology {
        &ALL_TOPOLOGIES[self.as_index()]
    }

    pub const fn carrier_mask(self) -> u8 {
        self.topology().carrier_mask
    }

    pub const fn is_carrier(self, op_index: usize) -> bool {
        if op_index >= 4 {
            return false;
        }
        (self.carrier_mask() & (1_u8 << op_index)) != 0
    }

    pub const fn carrier_count(self) -> usize {
        self.carrier_mask().count_ones() as usize
    }
}

pub const fn all_fm_algorithms() -> &'static [FmAlgorithm; FM_ALGORITHM_COUNT] {
    &ALL_ALGORITHMS
}

pub const fn fm_algorithm_topology(algorithm: FmAlgorithm) -> &'static FmAlgorithmTopology {
    algorithm.topology()
}
