use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const EPSILON_NORM: f64 = 1.0e-12;
const EPSILON_DET: f64 = 1.0e-9;
const EPSILON_HALFSPACE: f64 = 1.0e-6;
const EPSILON_GAIN: f64 = 1.0e-7;
const EPSILON_SPREAD: f64 = 1.0e-9;
const DEFAULT_MIN_ANGULAR_SEP_DEG: f64 = 1.0;
const VIRTUAL_ID_BASE: u16 = 60000;
const MAX_SPEAKERS_LIMIT: usize = 64;
const MAX_SPREAD_RING_SAMPLES: usize = 64;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

fn clean_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn require_finite(value: f64, field: &'static str) -> Result<f64, VbapError> {
    if value.is_finite() {
        Ok(clean_f64(value))
    } else {
        Err(VbapError::NonFiniteValue { field })
    }
}

fn fnv1a_feed_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerKind {
    Physical,
    Virtual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayoutPreset {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DomeClosurePolicy {
    None,
    BottomNadir,
    TopZenith,
    FullClosure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VirtualHandling {
    Discard,
    RenormalizePhysical,
    FoldToNearestPhysical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, VbapError> {
        Ok(Self {
            x: require_finite(x, "x")?,
            y: require_finite(y, "y")?,
            z: require_finite(z, "z")?,
        })
    }

    pub fn dot(self, other: Self) -> f64 {
        clean_f64(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    pub fn cross(self, other: Self) -> Self {
        Self {
            x: clean_f64(self.y * other.z - self.z * other.y),
            y: clean_f64(self.z * other.x - self.x * other.z),
            z: clean_f64(self.x * other.y - self.y * other.x),
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: clean_f64(self.x - other.x),
            y: clean_f64(self.y - other.y),
            z: clean_f64(self.z - other.z),
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: clean_f64(self.x + other.x),
            y: clean_f64(self.y + other.y),
            z: clean_f64(self.z + other.z),
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: clean_f64(self.x * factor),
            y: clean_f64(self.y * factor),
            z: clean_f64(self.z * factor),
        }
    }

    pub fn norm_squared(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_squared().sqrt()
    }

    pub fn normalized(self) -> Result<Self, VbapError> {
        let len = self.norm();
        if !len.is_finite() || len <= EPSILON_NORM {
            return Err(VbapError::ZeroLengthVector);
        }
        Self::new(self.x / len, self.y / len, self.z / len)
    }

    pub fn angular_separation_rad(self, other: Self) -> Result<f64, VbapError> {
        let a = self.normalized()?;
        let b = other.normalized()?;
        let cosine = a.dot(b).clamp(-1.0, 1.0);
        Ok(cosine.acos())
    }

    pub fn tangent_frame(self) -> Result<(Self, Self), VbapError> {
        let axis = self.normalized()?;
        let helper = if axis.z.abs() < 0.9 {
            Self {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            }
        } else {
            Self {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            }
        };
        let u = axis.cross(helper).normalized()?;
        let v = axis.cross(u).normalized()?;
        Ok((u, v))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalCoord {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, VbapError> {
        let az = require_finite(azimuth_deg, "azimuth_deg")?;
        let el = require_finite(elevation_deg, "elevation_deg")?;
        if !(-90.0..=90.0).contains(&el) {
            return Err(VbapError::InvalidElevation { elevation_deg: el });
        }
        Ok(Self {
            azimuth_deg: az,
            elevation_deg: el,
        })
    }

    pub fn to_unit_vec3(self) -> Result<Vec3, VbapError> {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        let x = az.sin() * cos_el;
        let y = az.cos() * cos_el;
        let z = el.sin();
        Vec3::new(x, y, z)?.normalized()
    }

    pub fn from_unit_vec3(vec: Vec3) -> Result<Self, VbapError> {
        let n = vec.normalized()?;
        let el = n.z.clamp(-1.0, 1.0).asin().to_degrees();
        let az = if n.x.abs() <= EPSILON_NORM && n.y.abs() <= EPSILON_NORM {
            0.0
        } else {
            n.x.atan2(n.y).to_degrees()
        };
        Self::new(az, el)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerNode {
    pub id: u16,
    pub label: String,
    pub position: Vec3,
    pub kind: SpeakerKind,
    pub is_lfe: bool,
}

impl SpeakerNode {
    pub fn physical(
        id: u16,
        label: impl Into<String>,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, VbapError> {
        let pos = SphericalCoord::new(azimuth_deg, elevation_deg)?.to_unit_vec3()?;
        Ok(Self {
            id,
            label: label.into(),
            position: pos,
            kind: SpeakerKind::Physical,
            is_lfe: false,
        })
    }

    pub fn lfe(id: u16, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            position: Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            kind: SpeakerKind::Physical,
            is_lfe: true,
        }
    }

    pub fn virtual_node(
        id: u16,
        label: impl Into<String>,
        position: Vec3,
    ) -> Result<Self, VbapError> {
        Ok(Self {
            id,
            label: label.into(),
            position: position.normalized()?,
            kind: SpeakerKind::Virtual,
            is_lfe: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat3 {
    pub columns: [Vec3; 3],
}

impl Mat3 {
    pub fn from_columns(c0: Vec3, c1: Vec3, c2: Vec3) -> Self {
        Self {
            columns: [c0, c1, c2],
        }
    }

    pub fn determinant(self) -> f64 {
        let c0 = self.columns[0];
        let c1 = self.columns[1];
        let c2 = self.columns[2];
        clean_f64(c0.dot(c1.cross(c2)))
    }

    pub fn inverse(self, min_abs_det: f64) -> Result<Self, VbapError> {
        let det = self.determinant();
        if !det.is_finite() || det.abs() <= min_abs_det {
            return Err(VbapError::SingularTriplet { det });
        }
        let c0 = self.columns[0];
        let c1 = self.columns[1];
        let c2 = self.columns[2];
        let inv_det = 1.0 / det;
        let r0 = c1.cross(c2).scale(inv_det);
        let r1 = c2.cross(c0).scale(inv_det);
        let r2 = c0.cross(c1).scale(inv_det);
        Ok(Self {
            columns: [
                Vec3::new(r0.x, r1.x, r2.x)?,
                Vec3::new(r0.y, r1.y, r2.y)?,
                Vec3::new(r0.z, r1.z, r2.z)?,
            ],
        })
    }

    pub fn mul_vec3(self, v: Vec3) -> Vec3 {
        let x = self.columns[0].x * v.x + self.columns[1].x * v.y + self.columns[2].x * v.z;
        let y = self.columns[0].y * v.x + self.columns[1].y * v.y + self.columns[2].y * v.z;
        let z = self.columns[0].z * v.x + self.columns[1].z * v.y + self.columns[2].z * v.z;
        Vec3 {
            x: clean_f64(x),
            y: clean_f64(y),
            z: clean_f64(z),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerTriplet {
    pub ids: [u16; 3],
    pub inv_basis: Mat3,
    pub normal: Vec3,
    pub determinant: f64,
    pub contains_virtual: bool,
}

impl SpeakerTriplet {
    pub fn canonical_key(self) -> [u16; 3] {
        let mut sorted = self.ids;
        sorted.sort();
        sorted
    }

    pub fn solve_gains(self, direction: Vec3, neg_tolerance: f64) -> Option<[f64; 3]> {
        let raw = self.inv_basis.mul_vec3(direction);
        let values = [raw.x, raw.y, raw.z];
        let mut out = [0.0; 3];
        for i in 0..3 {
            let v = values[i];
            if !v.is_finite() || v < -neg_tolerance {
                return None;
            }
            out[i] = if v < 0.0 { 0.0 } else { clean_f64(v) };
        }
        if out[0] + out[1] + out[2] <= EPSILON_NORM {
            return None;
        }
        Some(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpreadConfig {
    pub spread: f64,
    pub ring_samples: usize,
    pub max_half_angle_deg: f64,
    pub center_weight: f64,
}

impl Default for SpreadConfig {
    fn default() -> Self {
        Self {
            spread: 0.0,
            ring_samples: 8,
            max_half_angle_deg: 60.0,
            center_weight: 1.0,
        }
    }
}

impl SpreadConfig {
    pub fn validate(self) -> Result<Self, VbapError> {
        let spread = require_finite(self.spread, "spread")?;
        if !(0.0..=1.0).contains(&spread) {
            return Err(VbapError::InvalidSpread { spread });
        }
        let max_half_angle_deg = require_finite(self.max_half_angle_deg, "max_half_angle_deg")?;
        if !(0.0..=180.0).contains(&max_half_angle_deg) {
            return Err(VbapError::InvalidSpreadAngle {
                angle_deg: max_half_angle_deg,
            });
        }
        let center_weight = require_finite(self.center_weight, "center_weight")?;
        if center_weight < 0.0 {
            return Err(VbapError::InvalidCenterWeight {
                weight: center_weight,
            });
        }
        if self.ring_samples == 0 || self.ring_samples > MAX_SPREAD_RING_SAMPLES {
            return Err(VbapError::InvalidRingSamples {
                count: self.ring_samples,
                max_allowed: MAX_SPREAD_RING_SAMPLES,
            });
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapGainSolution {
    pub gains: BTreeMap<u16, f64>,
    pub active_triplet: Option<[u16; 3]>,
    pub total_energy: f64,
    pub virtual_energy_discarded: f64,
    pub centroid: Vec3,
    pub spread_samples_used: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerTopology {
    speakers: BTreeMap<u16, SpeakerNode>,
    virtual_ids: BTreeSet<u16>,
    closure_policy: DomeClosurePolicy,
    min_angular_sep_deg: f64,
}

impl SpeakerTopology {
    pub fn new(
        nodes: Vec<SpeakerNode>,
        closure_policy: DomeClosurePolicy,
    ) -> Result<Self, VbapError> {
        Self::with_min_angular_sep(nodes, closure_policy, DEFAULT_MIN_ANGULAR_SEP_DEG)
    }

    pub fn with_min_angular_sep(
        nodes: Vec<SpeakerNode>,
        closure_policy: DomeClosurePolicy,
        min_angular_sep_deg: f64,
    ) -> Result<Self, VbapError> {
        let min_sep = require_finite(min_angular_sep_deg, "min_angular_sep_deg")?;
        if !(0.0..=90.0).contains(&min_sep) {
            return Err(VbapError::InvalidMinSeparation { angle_deg: min_sep });
        }
        if nodes.len() > MAX_SPEAKERS_LIMIT {
            return Err(VbapError::TooManySpeakers {
                count: nodes.len(),
                max_allowed: MAX_SPEAKERS_LIMIT,
            });
        }
        let mut speakers = BTreeMap::new();
        let mut virtual_ids = BTreeSet::new();
        for mut node in nodes {
            if speakers.contains_key(&node.id) {
                return Err(VbapError::DuplicateSpeakerId { id: node.id });
            }
            if !node.is_lfe {
                node.position = node.position.normalized()?;
            } else {
                node.position = Vec3::new(node.position.x, node.position.y, node.position.z)?;
            }
            if node.kind == SpeakerKind::Virtual {
                virtual_ids.insert(node.id);
            }
            speakers.insert(node.id, node);
        }

        let mut topo = Self {
            speakers,
            virtual_ids,
            closure_policy,
            min_angular_sep_deg: min_sep,
        };
        topo.apply_dome_closure()?;
        topo.validate_angular_separation()?;
        if topo.speakers.len() > MAX_SPEAKERS_LIMIT {
            return Err(VbapError::TooManySpeakers {
                count: topo.speakers.len(),
                max_allowed: MAX_SPEAKERS_LIMIT,
            });
        }
        Ok(topo)
    }

    pub fn from_preset(
        preset: SpeakerLayoutPreset,
        closure_policy: DomeClosurePolicy,
    ) -> Result<Self, VbapError> {
        let nodes = preset_speaker_nodes(preset)?;
        Self::new(nodes, closure_policy)
    }

    pub fn speakers(&self) -> &BTreeMap<u16, SpeakerNode> {
        &self.speakers
    }

    pub fn virtual_ids(&self) -> &BTreeSet<u16> {
        &self.virtual_ids
    }

    pub fn closure_policy(&self) -> DomeClosurePolicy {
        self.closure_policy
    }

    pub fn physical_active_count(&self) -> usize {
        self.speakers
            .values()
            .filter(|n| !n.is_lfe && n.kind == SpeakerKind::Physical)
            .count()
    }

    pub fn active_speaker_nodes(&self) -> Vec<&SpeakerNode> {
        self.speakers.values().filter(|n| !n.is_lfe).collect()
    }

    pub fn physical_active_ids(&self) -> BTreeSet<u16> {
        self.speakers
            .values()
            .filter(|n| !n.is_lfe && n.kind == SpeakerKind::Physical)
            .map(|n| n.id)
            .collect()
    }

    fn next_virtual_id(&self) -> Result<u16, VbapError> {
        let mut candidate = VIRTUAL_ID_BASE;
        while self.speakers.contains_key(&candidate) {
            candidate = candidate
                .checked_add(1)
                .ok_or(VbapError::VirtualIdExhausted)?;
        }
        Ok(candidate)
    }

    fn apply_dome_closure(&mut self) -> Result<(), VbapError> {
        let min_pole_z = 0.25;
        let has_bottom = self
            .speakers
            .values()
            .any(|n| !n.is_lfe && n.position.z < -min_pole_z);
        let has_top = self
            .speakers
            .values()
            .any(|n| !n.is_lfe && n.position.z > min_pole_z);

        let need_bottom = matches!(
            self.closure_policy,
            DomeClosurePolicy::BottomNadir | DomeClosurePolicy::FullClosure
        ) && !has_bottom;
        let need_top = matches!(
            self.closure_policy,
            DomeClosurePolicy::TopZenith | DomeClosurePolicy::FullClosure
        ) && !has_top;

        if need_bottom {
            let vid = self.next_virtual_id()?;
            let node = SpeakerNode::virtual_node(
                vid,
                "虚底极",
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: -1.0,
                },
            )?;
            self.virtual_ids.insert(vid);
            self.speakers.insert(vid, node);
        }
        if need_top {
            let vid = self.next_virtual_id()?;
            let node = SpeakerNode::virtual_node(
                vid,
                "虚顶极",
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                },
            )?;
            self.virtual_ids.insert(vid);
            self.speakers.insert(vid, node);
        }
        Ok(())
    }

    fn validate_angular_separation(&self) -> Result<(), VbapError> {
        let active = self.active_speaker_nodes();
        let min_rad = self.min_angular_sep_deg.to_radians();
        for i in 0..active.len() {
            for j in (i + 1)..active.len() {
                let sep = active[i]
                    .position
                    .angular_separation_rad(active[j].position)?;
                if sep < min_rad {
                    return Err(VbapError::SpeakersTooClose {
                        first_id: active[i].id,
                        second_id: active[j].id,
                        angle_deg: sep.to_degrees(),
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapConvexHull {
    topology: SpeakerTopology,
    triplets: BTreeMap<[u16; 3], SpeakerTriplet>,
}

impl VbapConvexHull {
    pub fn build(topology: SpeakerTopology) -> Result<Self, VbapError> {
        let active = topology.active_speaker_nodes();
        if active.len() < 4 {
            return Err(VbapError::InsufficientSpeakers {
                found: active.len(),
                required: 4,
            });
        }
        let triplets = build_convex_hull_triplets(&active)?;
        if triplets.is_empty() {
            return Err(VbapError::FlatSpeakerArray);
        }
        Ok(Self { topology, triplets })
    }

    pub fn topology(&self) -> &SpeakerTopology {
        &self.topology
    }

    pub fn triplets(&self) -> &BTreeMap<[u16; 3], SpeakerTriplet> {
        &self.triplets
    }

    pub fn triplet_count(&self) -> usize {
        self.triplets.len()
    }

    pub fn is_closed_hull(&self) -> bool {
        let mut edge_counts: BTreeMap<(u16, u16), usize> = BTreeMap::new();
        for t in self.triplets.values() {
            let edges = [
                ordered_pair(t.ids[0], t.ids[1]),
                ordered_pair(t.ids[1], t.ids[2]),
                ordered_pair(t.ids[2], t.ids[0]),
            ];
            for e in edges {
                *edge_counts.entry(e).or_insert(0) += 1;
            }
        }
        !edge_counts.is_empty() && edge_counts.values().all(|&c| c == 2)
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for node in self.topology.speakers().values() {
            fnv1a_feed_bytes(&mut hash, &node.id.to_le_bytes());
            fnv1a_feed_bytes(&mut hash, &[u8::from(node.kind == SpeakerKind::Virtual)]);
            fnv1a_feed_bytes(&mut hash, &[u8::from(node.is_lfe)]);
            fnv1a_feed_bytes(&mut hash, &node.position.x.to_le_bytes());
            fnv1a_feed_bytes(&mut hash, &node.position.y.to_le_bytes());
            fnv1a_feed_bytes(&mut hash, &node.position.z.to_le_bytes());
        }
        for key in self.triplets.keys() {
            for id in key {
                fnv1a_feed_bytes(&mut hash, &id.to_le_bytes());
            }
        }
        hash
    }

    pub fn solve_direction(
        &self,
        direction: Vec3,
        virtual_handling: VirtualHandling,
        target_power: f64,
    ) -> Result<VbapGainSolution, VbapError> {
        let power = validate_target_power(target_power)?;
        let dir = direction.normalized()?;
        let (raw_gains, active_triplet) = self.solve_raw_direction(dir)?;
        let (mut gains, discarded) =
            apply_virtual_handling(&self.topology, raw_gains, virtual_handling)?;
        let total_energy = normalize_constant_power(&mut gains, power);
        let centroid = compute_gain_centroid(&self.topology, &gains);
        Ok(VbapGainSolution {
            gains,
            active_triplet: Some(active_triplet),
            total_energy,
            virtual_energy_discarded: discarded,
            centroid,
            spread_samples_used: 1,
        })
    }

    pub fn solve_with_spread(
        &self,
        direction: Vec3,
        spread_config: SpreadConfig,
        virtual_handling: VirtualHandling,
        target_power: f64,
    ) -> Result<VbapGainSolution, VbapError> {
        let cfg = spread_config.validate()?;
        let power = validate_target_power(target_power)?;
        let dir = direction.normalized()?;

        if cfg.spread <= EPSILON_SPREAD || cfg.max_half_angle_deg <= EPSILON_SPREAD {
            return self.solve_direction(dir, virtual_handling, power);
        }

        let half_angle = (cfg.spread * cfg.max_half_angle_deg).to_radians();
        let (u, v) = dir.tangent_frame()?;
        let mut samples: Vec<(Vec3, f64)> = Vec::with_capacity(cfg.ring_samples + 1);
        if cfg.center_weight > 0.0 {
            samples.push((dir, cfg.center_weight));
        }
        let cos_h = half_angle.cos();
        let sin_h = half_angle.sin();
        let ring_weight = 1.0 / (cfg.ring_samples as f64);
        for k in 0..cfg.ring_samples {
            let phi = (2.0 * core::f64::consts::PI * (k as f64)) / (cfg.ring_samples as f64);
            let radial = u.scale(phi.cos()).add(v.scale(phi.sin()));
            let sample_dir = dir.scale(cos_h).add(radial.scale(sin_h)).normalized()?;
            samples.push((sample_dir, ring_weight));
        }

        let mut power_acc: BTreeMap<u16, f64> = BTreeMap::new();
        let mut first_triplet: Option<[u16; 3]> = None;
        let mut discarded_total = 0.0;
        let weight_sum: f64 = samples.iter().map(|&(_, w)| w).sum();

        for (sample_dir, raw_w) in &samples {
            let norm_w = raw_w / weight_sum;
            let (raw_gains, triplet_ids) = self.solve_raw_direction(*sample_dir)?;
            if first_triplet.is_none() {
                first_triplet = Some(triplet_ids);
            }
            let (mut processed, discarded) =
                apply_virtual_handling(&self.topology, raw_gains, virtual_handling)?;
            normalize_constant_power(&mut processed, 1.0);
            discarded_total += discarded * norm_w;
            for (id, g) in processed {
                *power_acc.entry(id).or_insert(0.0) += norm_w * g * g;
            }
        }

        let mut gains: BTreeMap<u16, f64> = power_acc
            .into_iter()
            .filter_map(|(id, e)| {
                if e > EPSILON_NORM {
                    Some((id, clean_f64(e.sqrt())))
                } else {
                    None
                }
            })
            .collect();
        let total_energy = normalize_constant_power(&mut gains, power);
        let centroid = compute_gain_centroid(&self.topology, &gains);

        Ok(VbapGainSolution {
            gains,
            active_triplet: first_triplet,
            total_energy,
            virtual_energy_discarded: clean_f64(discarded_total),
            centroid,
            spread_samples_used: samples.len(),
        })
    }

    fn solve_raw_direction(
        &self,
        direction: Vec3,
    ) -> Result<(BTreeMap<u16, f64>, [u16; 3]), VbapError> {
        let mut best: Option<(f64, [u16; 3], [f64; 3])> = None;
        for triplet in self.triplets.values() {
            if let Some(gains) = triplet.solve_gains(direction, EPSILON_GAIN) {
                let min_g = gains[0].min(gains[1]).min(gains[2]);
                let replace = match best {
                    None => true,
                    Some((best_min, best_ids, _)) => {
                        min_g > best_min + EPSILON_NORM
                            || ((min_g - best_min).abs() <= EPSILON_NORM && triplet.ids < best_ids)
                    }
                };
                if replace {
                    best = Some((min_g, triplet.ids, gains));
                }
            }
        }
        let (_, ids, values) = best.ok_or(VbapError::DirectionOutsideHull)?;
        let mut map = BTreeMap::new();
        for i in 0..3 {
            if values[i] > 0.0 {
                *map.entry(ids[i]).or_insert(0.0) += values[i];
            }
        }
        Ok((map, ids))
    }
}

pub fn compute_energy(gains: &BTreeMap<u16, f64>) -> f64 {
    clean_f64(gains.values().map(|g| g * g).sum())
}

pub fn normalize_constant_power(gains: &mut BTreeMap<u16, f64>, target_power: f64) -> f64 {
    let energy = compute_energy(gains);
    if energy <= EPSILON_NORM || target_power <= 0.0 {
        gains.clear();
        return 0.0;
    }
    let scale = (target_power / energy).sqrt();
    for g in gains.values_mut() {
        *g = clean_f64(*g * scale);
    }
    compute_energy(gains)
}

fn validate_target_power(target_power: f64) -> Result<f64, VbapError> {
    let p = require_finite(target_power, "target_power")?;
    if p < 0.0 {
        return Err(VbapError::InvalidTargetPower { power: p });
    }
    Ok(p)
}

fn ordered_pair(a: u16, b: u16) -> (u16, u16) {
    if a <= b { (a, b) } else { (b, a) }
}

fn apply_virtual_handling(
    topology: &SpeakerTopology,
    raw_gains: BTreeMap<u16, f64>,
    handling: VirtualHandling,
) -> Result<(BTreeMap<u16, f64>, f64), VbapError> {
    let mut physical_power: BTreeMap<u16, f64> = BTreeMap::new();
    let mut discarded_energy = 0.0;

    for (id, g) in raw_gains {
        if g <= 0.0 {
            continue;
        }
        let e = g * g;
        if topology.virtual_ids().contains(&id) {
            match handling {
                VirtualHandling::Discard | VirtualHandling::RenormalizePhysical => {
                    discarded_energy += e;
                }
                VirtualHandling::FoldToNearestPhysical => {
                    let vnode = topology
                        .speakers()
                        .get(&id)
                        .ok_or(VbapError::DirectionOutsideHull)?;
                    let nearest = find_nearest_physical(topology, vnode.position)?;
                    *physical_power.entry(nearest).or_insert(0.0) += e;
                }
            }
        } else {
            *physical_power.entry(id).or_insert(0.0) += e;
        }
    }

    let out: BTreeMap<u16, f64> = physical_power
        .into_iter()
        .filter_map(|(id, e)| {
            if e > EPSILON_NORM {
                Some((id, clean_f64(e.sqrt())))
            } else {
                None
            }
        })
        .collect();
    Ok((out, clean_f64(discarded_energy)))
}

fn find_nearest_physical(topology: &SpeakerTopology, pos: Vec3) -> Result<u16, VbapError> {
    let mut best: Option<(f64, u16)> = None;
    for node in topology.speakers().values() {
        if node.is_lfe || node.kind != SpeakerKind::Physical {
            continue;
        }
        let dot = node.position.dot(pos);
        let replace = match best {
            None => true,
            Some((best_dot, best_id)) => {
                dot > best_dot + EPSILON_NORM
                    || ((dot - best_dot).abs() <= EPSILON_NORM && node.id < best_id)
            }
        };
        if replace {
            best = Some((dot, node.id));
        }
    }
    best.map(|(_, id)| id)
        .ok_or(VbapError::InsufficientSpeakers {
            found: 0,
            required: 1,
        })
}

fn compute_gain_centroid(topology: &SpeakerTopology, gains: &BTreeMap<u16, f64>) -> Vec3 {
    let mut sum = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let mut weight = 0.0;
    for (id, g) in gains {
        if let Some(node) = topology.speakers().get(id) {
            let e = g * g;
            sum = sum.add(node.position.scale(e));
            weight += e;
        }
    }
    if weight <= EPSILON_NORM {
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    } else {
        sum.scale(1.0 / weight)
    }
}

fn build_convex_hull_triplets(
    active: &[&SpeakerNode],
) -> Result<BTreeMap<[u16; 3], SpeakerTriplet>, VbapError> {
    let n = active.len();
    let mut face_groups: BTreeMap<(i64, i64, i64), (Vec3, BTreeSet<usize>)> = BTreeMap::new();

    for i in 0..n {
        let p0 = active[i].position;
        for j in (i + 1)..n {
            let p1 = active[j].position;
            let e1 = p1.sub(p0);
            for k in (j + 1)..n {
                let p2 = active[k].position;
                let e2 = p2.sub(p0);
                let raw_n = e1.cross(e2);
                let len = raw_n.norm();
                if len <= EPSILON_DET {
                    continue;
                }
                let mut normal = raw_n.scale(1.0 / len);
                let mut d = normal.dot(p0);
                if d < 0.0 {
                    normal = normal.scale(-1.0);
                    d = -d;
                }
                if d <= EPSILON_HALFSPACE {
                    continue;
                }
                let mut is_hull_face = true;
                let mut coplanar = BTreeSet::new();
                coplanar.insert(i);
                coplanar.insert(j);
                coplanar.insert(k);
                for (m, node) in active.iter().enumerate() {
                    let signed = normal.dot(node.position) - d;
                    if signed > EPSILON_HALFSPACE {
                        is_hull_face = false;
                        break;
                    }
                    if signed.abs() <= EPSILON_HALFSPACE {
                        coplanar.insert(m);
                    }
                }
                if is_hull_face {
                    let key = (
                        (normal.x * 1.0e5).round() as i64,
                        (normal.y * 1.0e5).round() as i64,
                        (normal.z * 1.0e5).round() as i64,
                    );
                    let entry = face_groups
                        .entry(key)
                        .or_insert_with(|| (normal, BTreeSet::new()));
                    for idx in coplanar {
                        entry.1.insert(idx);
                    }
                }
            }
        }
    }

    let mut triplets: BTreeMap<[u16; 3], SpeakerTriplet> = BTreeMap::new();
    for (normal, indices_set) in face_groups.into_values() {
        let indices: Vec<usize> = indices_set.into_iter().collect();
        if indices.len() < 3 {
            continue;
        }
        let ordered = order_coplanar_ccw(active, &indices, normal)?;
        let anchor = ordered[0];
        for t in 1..(ordered.len() - 1) {
            let i0 = anchor;
            let i1 = ordered[t];
            let i2 = ordered[t + 1];
            let n0 = active[i0];
            let n1 = active[i1];
            let n2 = active[i2];
            let basis = Mat3::from_columns(n0.position, n1.position, n2.position);
            let det = basis.determinant();
            if det.abs() <= EPSILON_DET {
                continue;
            }
            let (ids, oriented_basis) = if det > 0.0 {
                ([n0.id, n1.id, n2.id], basis)
            } else {
                (
                    [n0.id, n2.id, n1.id],
                    Mat3::from_columns(n0.position, n2.position, n1.position),
                )
            };
            let inv_basis = oriented_basis.inverse(EPSILON_DET)?;
            let contains_virtual = n0.kind == SpeakerKind::Virtual
                || n1.kind == SpeakerKind::Virtual
                || n2.kind == SpeakerKind::Virtual;
            let triplet = SpeakerTriplet {
                ids,
                inv_basis,
                normal,
                determinant: oriented_basis.determinant(),
                contains_virtual,
            };
            let key = triplet.canonical_key();
            triplets.insert(key, triplet);
        }
    }
    Ok(triplets)
}

fn order_coplanar_ccw(
    active: &[&SpeakerNode],
    indices: &[usize],
    normal: Vec3,
) -> Result<Vec<usize>, VbapError> {
    if indices.len() <= 3 {
        return Ok(indices.to_vec());
    }
    let mut centroid = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    for &idx in indices {
        centroid = centroid.add(active[idx].position);
    }
    centroid = centroid.scale(1.0 / (indices.len() as f64));
    let (u, v) = normal.tangent_frame()?;
    let mut keyed: Vec<(f64, u16, usize)> = indices
        .iter()
        .map(|&idx| {
            let rel = active[idx].position.sub(centroid);
            let angle = rel.dot(v).atan2(rel.dot(u));
            (angle, active[idx].id, idx)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    Ok(keyed.into_iter().map(|(_, _, idx)| idx).collect())
}

fn preset_speaker_nodes(preset: SpeakerLayoutPreset) -> Result<Vec<SpeakerNode>, VbapError> {
    match preset {
        SpeakerLayoutPreset::Stereo20 => Ok(vec![
            SpeakerNode::physical(0, "L", -30.0, 0.0)?,
            SpeakerNode::physical(1, "R", 30.0, 0.0)?,
        ]),
        SpeakerLayoutPreset::Surround51 => Ok(vec![
            SpeakerNode::physical(0, "L", -30.0, 0.0)?,
            SpeakerNode::physical(1, "R", 30.0, 0.0)?,
            SpeakerNode::physical(2, "C", 0.0, 0.0)?,
            SpeakerNode::lfe(3, "LFE"),
            SpeakerNode::physical(4, "Ls", -110.0, 0.0)?,
            SpeakerNode::physical(5, "Rs", 110.0, 0.0)?,
        ]),
        SpeakerLayoutPreset::Atmos712 => Ok(vec![
            SpeakerNode::physical(0, "L", -30.0, 0.0)?,
            SpeakerNode::physical(1, "R", 30.0, 0.0)?,
            SpeakerNode::physical(2, "C", 0.0, 0.0)?,
            SpeakerNode::lfe(3, "LFE"),
            SpeakerNode::physical(4, "Ls", -90.0, 0.0)?,
            SpeakerNode::physical(5, "Rs", 90.0, 0.0)?,
            SpeakerNode::physical(6, "Lrs", -140.0, 0.0)?,
            SpeakerNode::physical(7, "Rrs", 140.0, 0.0)?,
            SpeakerNode::physical(8, "Ltm", -90.0, 45.0)?,
            SpeakerNode::physical(9, "Rtm", 90.0, 45.0)?,
        ]),
        SpeakerLayoutPreset::Atmos714 => Ok(vec![
            SpeakerNode::physical(0, "L", -30.0, 0.0)?,
            SpeakerNode::physical(1, "R", 30.0, 0.0)?,
            SpeakerNode::physical(2, "C", 0.0, 0.0)?,
            SpeakerNode::lfe(3, "LFE"),
            SpeakerNode::physical(4, "Ls", -90.0, 0.0)?,
            SpeakerNode::physical(5, "Rs", 90.0, 0.0)?,
            SpeakerNode::physical(6, "Lrs", -140.0, 0.0)?,
            SpeakerNode::physical(7, "Rrs", 140.0, 0.0)?,
            SpeakerNode::physical(8, "Ltf", -45.0, 45.0)?,
            SpeakerNode::physical(9, "Rtf", 45.0, 45.0)?,
            SpeakerNode::physical(10, "Ltr", -135.0, 45.0)?,
            SpeakerNode::physical(11, "Rtr", 135.0, 45.0)?,
        ]),
        SpeakerLayoutPreset::Atmos914 => Ok(vec![
            SpeakerNode::physical(0, "L", -30.0, 0.0)?,
            SpeakerNode::physical(1, "R", 30.0, 0.0)?,
            SpeakerNode::physical(2, "C", 0.0, 0.0)?,
            SpeakerNode::lfe(3, "LFE"),
            SpeakerNode::physical(4, "Lw", -60.0, 0.0)?,
            SpeakerNode::physical(5, "Rw", 60.0, 0.0)?,
            SpeakerNode::physical(6, "Ls", -90.0, 0.0)?,
            SpeakerNode::physical(7, "Rs", 90.0, 0.0)?,
            SpeakerNode::physical(8, "Lrs", -140.0, 0.0)?,
            SpeakerNode::physical(9, "Rrs", 140.0, 0.0)?,
            SpeakerNode::physical(10, "Ltf", -45.0, 45.0)?,
            SpeakerNode::physical(11, "Rtf", 45.0, 45.0)?,
            SpeakerNode::physical(12, "Ltr", -135.0, 45.0)?,
            SpeakerNode::physical(13, "Rtr", 135.0, 45.0)?,
        ]),
        SpeakerLayoutPreset::Atmos916 => Ok(vec![
            SpeakerNode::physical(0, "L", -30.0, 0.0)?,
            SpeakerNode::physical(1, "R", 30.0, 0.0)?,
            SpeakerNode::physical(2, "C", 0.0, 0.0)?,
            SpeakerNode::lfe(3, "LFE"),
            SpeakerNode::physical(4, "Lw", -60.0, 0.0)?,
            SpeakerNode::physical(5, "Rw", 60.0, 0.0)?,
            SpeakerNode::physical(6, "Ls", -90.0, 0.0)?,
            SpeakerNode::physical(7, "Rs", 90.0, 0.0)?,
            SpeakerNode::physical(8, "Lrs", -140.0, 0.0)?,
            SpeakerNode::physical(9, "Rrs", 140.0, 0.0)?,
            SpeakerNode::physical(10, "Ltf", -45.0, 45.0)?,
            SpeakerNode::physical(11, "Rtf", 45.0, 45.0)?,
            SpeakerNode::physical(12, "Ltm", -90.0, 45.0)?,
            SpeakerNode::physical(13, "Rtm", 90.0, 45.0)?,
            SpeakerNode::physical(14, "Ltr", -135.0, 45.0)?,
            SpeakerNode::physical(15, "Rtr", 135.0, 45.0)?,
        ]),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VbapError {
    NonFiniteValue {
        field: &'static str,
    },
    ZeroLengthVector,
    InvalidElevation {
        elevation_deg: f64,
    },
    InvalidSpread {
        spread: f64,
    },
    InvalidSpreadAngle {
        angle_deg: f64,
    },
    InvalidCenterWeight {
        weight: f64,
    },
    InvalidRingSamples {
        count: usize,
        max_allowed: usize,
    },
    InvalidMinSeparation {
        angle_deg: f64,
    },
    InvalidTargetPower {
        power: f64,
    },
    TooManySpeakers {
        count: usize,
        max_allowed: usize,
    },
    DuplicateSpeakerId {
        id: u16,
    },
    VirtualIdExhausted,
    SpeakersTooClose {
        first_id: u16,
        second_id: u16,
        angle_deg: f64,
    },
    InsufficientSpeakers {
        found: usize,
        required: usize,
    },
    FlatSpeakerArray,
    SingularTriplet {
        det: f64,
    },
    DirectionOutsideHull,
}

impl VbapError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::ZeroLengthVector => "方向向量长度为零，无法归一化到单位球面",
            Self::InvalidElevation { .. } => "仰角超出合法范围（-90° 至 90°）",
            Self::InvalidSpread { .. } => "扩散系数超出合法范围（0.0 至 1.0）",
            Self::InvalidSpreadAngle { .. } => "扩散半角超出合法范围（0° 至 180°）",
            Self::InvalidCenterWeight { .. } => "扩散中心权重不能为负数",
            Self::InvalidRingSamples { .. } => "扩散采样环点数超出允许范围",
            Self::InvalidMinSeparation { .. } => "最小扬声器夹角阈值超出合法范围（0° 至 90°）",
            Self::InvalidTargetPower { .. } => "目标能量值不能为负数",
            Self::TooManySpeakers { .. } => "扬声器节点数量超出 64 通道上限",
            Self::DuplicateSpeakerId { .. } => "扬声器通道编号存在重复",
            Self::VirtualIdExhausted => "虚扬声器保留编号空间已耗尽",
            Self::SpeakersTooClose { .. } => "两个扬声器方位夹角过小，无法形成稳健三角剖分",
            Self::InsufficientSpeakers { .. } => "有效全频扬声器数量不足，无法构建三维凸包",
            Self::FlatSpeakerArray => "扬声器阵列共面，缺少垂直高度或虚扬声器闭合",
            Self::SingularTriplet { .. } => "扬声器三元组矩阵奇异，无法求解逆矩阵",
            Self::DirectionOutsideHull => "目标声源方向位于当前扬声器凸包之外",
        }
    }
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for VbapError {}

#[cfg(test)]
mod tests;
