use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
#[cfg(test)]
mod tests;
const EPS: f64 = 1.0e-9;
const FLOOR: f64 = 1.0e-12;
const BANDS_HZ: [f64; 9] = [63.0, 125.0, 250.0, 500.0, 1e3, 2e3, 4e3, 8e3, 16e3];
#[derive(Debug, Clone, PartialEq)]
pub enum SofaHrtfError {
    InvalidInput(String),
    DuplicateAngularPoint(u32, u32, f64),
    RadiusOutOfShellTolerance(u32, f64, f64),
    BudgetExceededByPinnedEntries(usize, usize, usize),
}
impl SofaHrtfError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidInput(m) => m.clone(),
            Self::DuplicateAngularPoint(a, b, ang) => {
                format!("测量点 {a} 与 {b} 球面角距仅 {ang:.4}°，重合校验失败")
            }
            Self::RadiusOutOfShellTolerance(id, d, t) => {
                format!("测量点 {id} 径向偏差 {d:.4} m 超出容差 {t:.4} m")
            }
            Self::BudgetExceededByPinnedEntries(req, pin, max) => {
                format!("常驻锁定条目已占 {pin} 字节，无法容纳新增 {req} 字节（预算 {max} 字节）")
            }
        }
    }
}
impl fmt::Display for SofaHrtfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}
impl std::error::Error for SofaHrtfError {}
type Res<T> = Result<T, SofaHrtfError>;
fn err_msg(s: &str) -> SofaHrtfError {
    SofaHrtfError::InvalidInput(String::from(s))
}
fn z0(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}
fn supported_sr(sr: u32) -> bool {
    matches!(sr, 44100 | 48000 | 88200 | 96000 | 176400 | 192000)
}
fn det3(a: UnitVec3, b: UnitVec3, c: UnitVec3) -> f64 {
    a.dot(b.cross(c))
}
fn solid_angle(a: UnitVec3, b: UnitVec3, c: UnitVec3) -> f64 {
    let w = 2.0
        * det3(a, b, c)
            .abs()
            .atan2(1.0 + a.dot(b) + b.dot(c) + c.dot(a));
    if w < 0.0 { w + 2.0 * PI } else { w }
}
fn fnv_u64(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        *h = (*h ^ u64::from(b)).wrapping_mul(0x00000100000001b3);
    }
}
pub fn normalize_azimuth_deg(deg: f64) -> f64 {
    z0((deg + 180.0).rem_euclid(360.0) - 180.0)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SofaConvention {
    SimpleFreeFieldHrir,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SofaCoordinateSystem {
    SphericalDegMeter,
    CartesianMeter,
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub radius_m: f64,
}
impl SphericalCoord {
    pub fn new(az: f64, el: f64, r: f64) -> Res<Self> {
        let ok = az.is_finite()
            && el.is_finite()
            && r.is_finite()
            && r > 0.0
            && (-90.0..=90.0).contains(&el);
        if !ok {
            return Err(err_msg("球坐标参数非法或包含非有限值"));
        }
        Ok(Self {
            azimuth_deg: normalize_azimuth_deg(az),
            elevation_deg: z0(el),
            radius_m: r,
        })
    }
    pub fn to_unit_vec3(self) -> UnitVec3 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        UnitVec3::from_raw(el.cos() * az.cos(), el.cos() * az.sin(), el.sin())
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitVec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}
impl UnitVec3 {
    fn from_raw(x: f64, y: f64, z: f64) -> Self {
        let l = (x * x + y * y + z * z).sqrt();
        if l <= EPS || !l.is_finite() {
            return Self {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            };
        }
        Self {
            x: z0(x / l),
            y: z0(y / l),
            z: z0(z / l),
        }
    }
    fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn cross(self, o: Self) -> Self {
        let (x, y, z) = (
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        );
        Self { x, y, z }
    }
    fn sub(self, o: Self) -> Self {
        let (x, y, z) = (self.x - o.x, self.y - o.y, self.z - o.z);
        Self { x, y, z }
    }
    fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }
    fn ang_deg(self, o: Self) -> f64 {
        self.dot(o).clamp(-1.0, 1.0).acos().to_degrees()
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct SofaMeasurementPoint {
    pub measurement_id: u32,
    pub position: SphericalCoord,
    pub left_ir: Vec<f64>,
    pub right_ir: Vec<f64>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SofaGridPolicy {
    pub min_angular_separation_deg: f64,
    pub radius_tolerance_m: f64,
    pub min_ir_energy: f64,
}
impl Default for SofaGridPolicy {
    fn default() -> Self {
        Self {
            min_angular_separation_deg: 0.25,
            radius_tolerance_m: 0.05,
            min_ir_energy: 1.0e-10,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct SofaDatasetSpec {
    pub dataset_name: String,
    pub convention: SofaConvention,
    pub coordinate_system: SofaCoordinateSystem,
    pub sample_rate_hz: u32,
    pub ir_length: usize,
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub nominal_radius_m: f64,
    pub measurements: Vec<SofaMeasurementPoint>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SofaGridValidationReport {
    pub measurement_count: usize,
    pub sample_rate_hz: u32,
    pub min_nearest_neighbor_deg: f64,
    pub has_upper_pole_coverage: bool,
    pub has_lower_pole_coverage: bool,
    pub dataset_fingerprint: u64,
}
pub fn validate_sofa_grid(
    ds: &SofaDatasetSpec,
    p: SofaGridPolicy,
) -> Res<SofaGridValidationReport> {
    let pol = p;
    if !(supported_sr(ds.sample_rate_hz)
        && (32..=8192).contains(&ds.ir_length)
        && ds.ir_length.is_multiple_of(2)
        && (0.05..=0.15).contains(&ds.head_radius_m)
        && (300.0..=360.0).contains(&ds.speed_of_sound_mps)
        && ds.nominal_radius_m > ds.head_radius_m
        && pol.min_angular_separation_deg >= 0.0
        && pol.radius_tolerance_m >= 0.0
        && ds.measurements.len() >= 4)
    {
        return Err(err_msg("SOFA 数据集物理参数、采样率或测量点数非法"));
    }
    let mut ordered: Vec<&SofaMeasurementPoint> = ds.measurements.iter().collect();
    ordered.sort_by_key(|p| p.measurement_id);
    let (mut seen, mut uvs) = (BTreeSet::new(), Vec::with_capacity(ordered.len()));
    let (mut min_el, mut max_el, mut fp) =
        (f64::INFINITY, f64::NEG_INFINITY, 0xcbf29ce484222325_u64);
    fnv_u64(&mut fp, u64::from(ds.sample_rate_hz));
    fnv_u64(&mut fp, ds.ir_length as u64);
    fnv_u64(&mut fp, z0(ds.nominal_radius_m).to_bits());
    for p in &ordered {
        let (id, pos) = (p.measurement_id, p.position);
        if !seen.insert(id) {
            return Err(err_msg("存在重复的 SOFA 测量点编号"));
        }
        if !pos.azimuth_deg.is_finite()
            || !(-90.0..=90.0).contains(&pos.elevation_deg)
            || pos.radius_m <= ds.head_radius_m
            || p.left_ir.len() != ds.ir_length
            || p.right_ir.len() != ds.ir_length
        {
            return Err(err_msg("测量点球坐标或 HRIR 长度非法"));
        }
        let dr = (pos.radius_m - ds.nominal_radius_m).abs();
        if dr > pol.radius_tolerance_m {
            return Err(SofaHrtfError::RadiusOutOfShellTolerance(
                id,
                dr,
                pol.radius_tolerance_m,
            ));
        }
        fnv_u64(&mut fp, u64::from(id));
        fnv_u64(&mut fp, z0(pos.azimuth_deg).to_bits());
        fnv_u64(&mut fp, z0(pos.elevation_deg).to_bits());
        for ir in [&p.left_ir, &p.right_ir] {
            let e: f64 = ir.iter().map(|x| x * x).sum();
            if !ir.iter().all(|x| x.is_finite()) || e <= pol.min_ir_energy {
                return Err(err_msg("HRIR 采样包含非有限数值或能量低于阈值"));
            }
            fnv_u64(&mut fp, z0(e).to_bits());
        }
        (min_el, max_el) = (min_el.min(pos.elevation_deg), max_el.max(pos.elevation_deg));
        uvs.push((id, pos.to_unit_vec3()));
    }
    let mut min_nn = f64::INFINITY;
    for i in 0..uvs.len() {
        for j in (i + 1)..uvs.len() {
            let ang = uvs[i].1.ang_deg(uvs[j].1);
            if ang < pol.min_angular_separation_deg {
                return Err(SofaHrtfError::DuplicateAngularPoint(
                    uvs[i].0, uvs[j].0, ang,
                ));
            }
            min_nn = min_nn.min(ang);
        }
    }
    Ok(SofaGridValidationReport {
        measurement_count: ordered.len(),
        sample_rate_hz: ds.sample_rate_hz,
        min_nearest_neighbor_deg: min_nn,
        has_upper_pole_coverage: max_el >= 75.0,
        has_lower_pole_coverage: min_el <= -60.0,
        dataset_fingerprint: fp,
    })
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarycentricWeightMode {
    PlanarRayProjection,
    SphericalSolidAngle,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalTriangle {
    pub vertex_indices: [usize; 3],
    pub measurement_ids: [u32; 3],
}
#[derive(Debug, Clone, PartialEq)]
pub struct SphericalTriangulation {
    pub measurement_ids: Vec<u32>,
    pub vertices: Vec<UnitVec3>,
    pub triangles: Vec<SphericalTriangle>,
    pub euler_characteristic: i64,
    pub is_closed_sphere: bool,
    pub delaunay_empty_cap_verified: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarycentricMatchKind {
    ExactVertex,
    InteriorTriangle,
    NearestVertexFallback,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarycentricQueryResult {
    pub match_kind: BarycentricMatchKind,
    pub measurement_ids: [u32; 3],
    pub weights: [f64; 3],
}
fn outward_face(mut vs: [usize; 3], p: &[UnitVec3], c: UnitVec3) -> Option<([usize; 3], UnitVec3)> {
    let (a, b, d) = (p[vs[0]], p[vs[1]], p[vs[2]]);
    let mut n = b.sub(a).cross(d.sub(a));
    if n.dot(n).sqrt() <= EPS {
        return None;
    }
    if n.dot(c.sub(a)) > 0.0 {
        vs.swap(1, 2);
        n = p[vs[1]].sub(a).cross(p[vs[2]].sub(a));
    }
    Some((vs, UnitVec3::from_raw(n.x, n.y, n.z)))
}
pub fn build_spherical_delaunay(ds: &SofaDatasetSpec) -> Res<SphericalTriangulation> {
    if ds.measurements.len() < 4 {
        return Err(err_msg("SOFA 测量点不足，无法构造球面三角剖分"));
    }
    let mut ordered: Vec<&SofaMeasurementPoint> = ds.measurements.iter().collect();
    ordered.sort_by_key(|p| p.measurement_id);
    let ids: Vec<u32> = ordered.iter().map(|p| p.measurement_id).collect();
    let pts: Vec<UnitVec3> = ordered.iter().map(|p| p.position.to_unit_vec3()).collect();
    let argmax = |f: &dyn Fn(usize) -> f64| -> (usize, f64) {
        (1..pts.len()).fold((0, -1.0_f64), |a, i| {
            let s = f(i);
            if s > a.1 { (i, s) } else { a }
        })
    };
    let (i1, bd) = argmax(&|i| pts[i].sub(pts[0]).norm());
    let e01 = pts[i1].sub(pts[0]);
    let (i2, ba) = argmax(&|i| {
        if i == i1 {
            -1.0
        } else {
            e01.cross(pts[i].sub(pts[0])).norm()
        }
    });
    let bn = e01.cross(pts[i2].sub(pts[0]));
    let (i3, bv) = argmax(&|i| {
        if i == i1 || i == i2 {
            -1.0
        } else {
            bn.dot(pts[i].sub(pts[0])).abs()
        }
    });
    if bd <= 1.0e-5 || ba <= 1.0e-5 || bv <= 1.0e-5 {
        return Err(err_msg("球面 Delaunay 退化：测量点重合、共线或共面"));
    }
    let inner = UnitVec3 {
        x: 0.25 * (pts[0].x + pts[i1].x + pts[i2].x + pts[i3].x),
        y: 0.25 * (pts[0].y + pts[i1].y + pts[i2].y + pts[i3].y),
        z: 0.25 * (pts[0].z + pts[i1].z + pts[i2].z + pts[i3].z),
    };
    let mut faces = Vec::new();
    for t in [[0, i1, i2], [0, i1, i3], [0, i2, i3], [i1, i2, i3]] {
        faces.push(outward_face(t, &pts, inner).ok_or_else(|| err_msg("初始四面体退化"))?);
    }
    for v_idx in 0..pts.len() {
        if [0, i1, i2, i3].contains(&v_idx) {
            continue;
        }
        let (vis, mut kept): (Vec<_>, Vec<_>) = faces
            .into_iter()
            .partition(|&(vs, n)| n.dot(pts[v_idx].sub(pts[vs[0]])) > 1.0e-7);
        let mut ec: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for (vs, _) in vis {
            for e in [(vs[0], vs[1]), (vs[1], vs[2]), (vs[2], vs[0])] {
                *ec.entry(e).or_insert(0) += 1;
            }
        }
        for (&(u, v), &cnt) in &ec {
            if cnt == 1 && !ec.contains_key(&(v, u)) {
                if let Some(nf) = outward_face([u, v, v_idx], &pts, inner) {
                    kept.push(nf);
                }
            }
        }
        faces = kept;
    }
    let (mut triangles, mut edges, mut used, mut ok) =
        (Vec::new(), BTreeSet::new(), BTreeSet::new(), true);
    for (vs, n) in faces {
        let (a, b, c) = (pts[vs[0]], pts[vs[1]], pts[vs[2]]);
        if det3(a, b, c) <= EPS {
            continue;
        }
        let off = n.dot(a);
        if pts
            .iter()
            .enumerate()
            .any(|(idx, v)| !vs.contains(&idx) && n.dot(*v) > off + 1.0e-5)
        {
            ok = false;
        }
        for k in 0..3 {
            let (u, v) = (vs[k], vs[(k + 1) % 3]);
            used.insert(u);
            edges.insert(if u < v { (u, v) } else { (v, u) });
        }
        triangles.push(SphericalTriangle {
            vertex_indices: vs,
            measurement_ids: [ids[vs[0]], ids[vs[1]], ids[vs[2]]],
        });
    }
    if triangles.is_empty() {
        return Err(err_msg("未构造出有效球面三角形"));
    }
    let euler = (used.len() as i64) - (edges.len() as i64) + (triangles.len() as i64);
    Ok(SphericalTriangulation {
        measurement_ids: ids,
        is_closed_sphere: euler == 2 && used.len() == pts.len(),
        vertices: pts,
        triangles,
        euler_characteristic: euler,
        delaunay_empty_cap_verified: ok,
    })
}
pub fn query_barycentric_weights(
    mesh: &SphericalTriangulation,
    az: f64,
    el: f64,
    mode: BarycentricWeightMode,
    snap_deg: f64,
) -> Res<BarycentricQueryResult> {
    if mesh.triangles.is_empty()
        || mesh.vertices.is_empty()
        || !snap_deg.is_finite()
        || snap_deg < 0.0
    {
        return Err(err_msg("球面三角网格为空或吸附阈值非法"));
    }
    let (mv, mi) = (&mesh.vertices, &mesh.measurement_ids);
    let q = SphericalCoord::new(az, el, 1.0)?.to_unit_vec3();
    let (n_idx, n_ang) = mv
        .iter()
        .enumerate()
        .fold((0, f64::INFINITY), |a, (i, &v)| {
            let d = q.ang_deg(v);
            if d < a.1 { (i, d) } else { a }
        });
    let n_id = mi[n_idx];
    if n_ang <= snap_deg {
        return Ok(BarycentricQueryResult {
            match_kind: BarycentricMatchKind::ExactVertex,
            measurement_ids: [n_id; 3],
            weights: [1.0, 0.0, 0.0],
        });
    }
    for tri in &mesh.triangles {
        let [i0, i1, i2] = tri.vertex_indices;
        let (v0, v1, v2) = (mv[i0], mv[i1], mv[i2]);
        if det3(v0, v1, v2) <= EPS {
            continue;
        }
        let (d0, d1, d2) = (det3(q, v1, v2), det3(v0, q, v2), det3(v0, v1, q));
        if d0 >= -1.0e-7 && d1 >= -1.0e-7 && d2 >= -1.0e-7 {
            let raw = match mode {
                BarycentricWeightMode::PlanarRayProjection => {
                    [d0.max(0.0), d1.max(0.0), d2.max(0.0)]
                }
                BarycentricWeightMode::SphericalSolidAngle => [
                    solid_angle(q, v1, v2),
                    solid_angle(v0, q, v2),
                    solid_angle(v0, v1, q),
                ],
            };
            let s = raw[0] + raw[1] + raw[2];
            let weights = if s <= EPS {
                [1.0 / 3.0; 3]
            } else {
                [raw[0] / s, raw[1] / s, raw[2] / s]
            };
            return Ok(BarycentricQueryResult {
                match_kind: BarycentricMatchKind::InteriorTriangle,
                measurement_ids: tri.measurement_ids,
                weights,
            });
        }
    }
    Ok(BarycentricQueryResult {
        match_kind: BarycentricMatchKind::NearestVertexFallback,
        measurement_ids: [n_id; 3],
        weights: [1.0, 0.0, 0.0],
    })
}
pub fn fft_radix2(buf: &mut [(f64, f64)], inverse: bool) -> Res<()> {
    let n = buf.len();
    if n < 2 || !n.is_power_of_two() {
        return Err(err_msg("FFT 长度须为不小于 2 的 2 的整数次幂"));
    }
    let shift = usize::BITS - n.trailing_zeros();
    for i in 1..n {
        let j = i.reverse_bits() >> shift;
        if i < j {
            buf.swap(i, j);
        }
    }
    let (mut len, sign) = (2usize, if inverse { 1.0 } else { -1.0 });
    while len <= n {
        let (half, ang) = (len >> 1, sign * 2.0 * PI / (len as f64));
        let (ws_r, ws_i) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut wr, mut wi) = (1.0, 0.0);
            for off in 0..half {
                let ((ur, ui), (v0, v1)) = (buf[start + off], buf[start + off + half]);
                let (vr, vi) = (v0 * wr - v1 * wi, v0 * wi + v1 * wr);
                buf[start + off] = (ur + vr, ui + vi);
                buf[start + off + half] = (ur - vr, ui - vi);
                (wr, wi) = (wr * ws_r - wi * ws_i, wr * ws_i + wi * ws_r);
            }
        }
        len <<= 1;
    }
    if inverse {
        let s = 1.0 / (n as f64);
        buf.iter_mut().for_each(|c| *c = (c.0 * s, c.1 * s));
    }
    Ok(())
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ItdExtractionPolicy {
    LeadingEdgeThresholdDb { relative_db: f64 },
    CrossCorrelationPeak { max_lag_samples: usize },
    WoodworthSphericalModel,
}
#[derive(Debug, Clone, PartialEq)]
pub struct MinPhaseHrirDecomposition {
    pub measurement_id: u32,
    pub min_phase_left: Vec<f64>,
    pub min_phase_right: Vec<f64>,
    pub left_onset_samples: f64,
    pub right_onset_samples: f64,
    pub itd_samples: f64,
    pub left_energy_ratio: f64,
    pub right_energy_ratio: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LagrangeDelayTaps {
    pub integer_delay: usize,
    pub fractional_delay: f64,
    pub taps: [f64; 4],
}
#[derive(Debug, Clone, PartialEq)]
pub struct InterpolatedHrtfKernel {
    pub barycentric: BarycentricQueryResult,
    pub min_phase_left: Vec<f64>,
    pub min_phase_right: Vec<f64>,
    pub left_delay: LagrangeDelayTaps,
    pub right_delay: LagrangeDelayTaps,
    pub itd_samples: f64,
    pub itd_micros: f64,
}
pub fn extract_leading_edge_onset(ir: &[f64], rel_db: f64) -> Res<f64> {
    if !rel_db.is_finite() || rel_db >= 0.0 || rel_db < -60.0 || !ir.iter().all(|x| x.is_finite()) {
        return Err(err_msg("前沿阈值非法或 HRIR 包含非有限值"));
    }
    let pk = ir.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    if pk <= FLOOR {
        return Ok(0.0);
    }
    let th = pk * 10.0_f64.powf(rel_db / 20.0);
    for (idx, &v) in ir.iter().enumerate() {
        if v.abs() >= th {
            if idx == 0 {
                return Ok(0.0);
            }
            let prev = ir[idx - 1].abs();
            return Ok(
                (idx as f64) - 1.0 + ((th - prev) / (v.abs() - prev).max(EPS)).clamp(0.0, 1.0)
            );
        }
    }
    Ok(0.0)
}
pub fn estimate_cross_correlation_itd(l: &[f64], r: &[f64], max_lag: usize) -> Res<f64> {
    if l.len() != r.len() || l.is_empty() {
        return Err(err_msg("互相关要求左右耳冲激响应等长且非空"));
    }
    let ml = max_lag.min(l.len().saturating_sub(1)) as isize;
    let scores: Vec<f64> = (-ml..=ml)
        .map(|lag| {
            l.iter()
                .enumerate()
                .filter_map(|(i, &lv)| {
                    usize::try_from(i as isize + lag)
                        .ok()
                        .and_then(|j| r.get(j))
                        .map(|&rv| lv * rv)
                })
                .sum()
        })
        .collect();
    let bi = scores
        .iter()
        .enumerate()
        .fold(0, |b, (i, &v)| if v > scores[b] { i } else { b });
    let mut ref_lag = (bi as isize - ml) as f64;
    if bi > 0 && bi + 1 < scores.len() {
        let (yp, yc, yn) = (scores[bi - 1], scores[bi], scores[bi + 1]);
        let den = yp - 2.0 * yc + yn;
        if den.abs() > EPS {
            ref_lag += (0.5 * (yp - yn) / den).clamp(-0.5, 0.5);
        }
    }
    Ok(z0(ref_lag))
}
pub fn estimate_woodworth_itd_samples(az: f64, el: f64, hr: f64, c: f64, sr: u32) -> Res<f64> {
    let t = SphericalCoord::new(az, el, 1.0)?
        .to_unit_vec3()
        .y
        .clamp(-1.0, 1.0)
        .asin();
    Ok(z0((hr / c) * (t + t.sin()) * f64::from(sr)))
}
pub fn compute_lagrange4_taps(delay: f64) -> Res<LagrangeDelayTaps> {
    if !delay.is_finite() || delay < 0.0 {
        return Err(err_msg("分数延迟采样值须为非负有限数"));
    }
    let base = delay.floor();
    let (mut idel, mut x) = (base as usize, delay - base);
    if idel >= 1 {
        idel -= 1;
        x += 1.0;
    }
    Ok(LagrangeDelayTaps {
        integer_delay: idel,
        fractional_delay: z0(x),
        taps: [
            z0(-(x - 1.0) * (x - 2.0) * (x - 3.0) / 6.0),
            z0(x * (x - 2.0) * (x - 3.0) / 2.0),
            z0(-x * (x - 1.0) * (x - 3.0) / 2.0),
            z0(x * (x - 1.0) * (x - 2.0) / 6.0),
        ],
    })
}
fn min_phase_reconstruct(ir: &[f64]) -> Res<(Vec<f64>, f64)> {
    let (n, fft_len) = (ir.len(), (ir.len() * 2).next_power_of_two().max(64));
    let mut buf = vec![(0.0, 0.0); fft_len];
    let mut orig_e = 0.0;
    for (i, &v) in ir.iter().enumerate() {
        (buf[i].0, orig_e) = (v, orig_e + v * v);
    }
    fft_radix2(&mut buf, false)?;
    for b in &mut buf {
        *b = ((b.0 * b.0 + b.1 * b.1).sqrt().max(FLOOR).ln(), 0.0);
    }
    fft_radix2(&mut buf, true)?;
    let half = fft_len / 2;
    for (i, b) in buf.iter_mut().enumerate() {
        let w = if i == 0 || i == half {
            1.0
        } else if i < half {
            2.0
        } else {
            0.0
        };
        *b = (b.0 * w, 0.0);
    }
    fft_radix2(&mut buf, false)?;
    for b in &mut buf {
        let r = b.0.exp();
        *b = (r * b.1.cos(), r * b.1.sin());
    }
    fft_radix2(&mut buf, true)?;
    let out: Vec<f64> = buf.iter().take(n).map(|&(re, _)| z0(re)).collect();
    let out_e: f64 = out.iter().map(|v| v * v).sum();
    Ok((out, if orig_e > FLOOR { out_e / orig_e } else { 0.0 }))
}
pub fn decompose_min_phase_hrir(
    pt: &SofaMeasurementPoint,
    sr_hz: u32,
    head_r: f64,
    c_mps: f64,
    pol: ItdExtractionPolicy,
) -> Res<MinPhaseHrirDecomposition> {
    let (l, r) = (&pt.left_ir, &pt.right_ir);
    let ((min_phase_left, left_energy_ratio), (min_phase_right, right_energy_ratio)) =
        (min_phase_reconstruct(l)?, min_phase_reconstruct(r)?);
    let (lo, ro, itd) = match pol {
        ItdExtractionPolicy::LeadingEdgeThresholdDb { relative_db: db } => {
            let (ol, or) = (
                extract_leading_edge_onset(l, db)?,
                extract_leading_edge_onset(r, db)?,
            );
            (ol, or, z0(or - ol))
        }
        ItdExtractionPolicy::CrossCorrelationPeak {
            max_lag_samples: ml,
        } => {
            let itd = estimate_cross_correlation_itd(l, r, ml)?;
            let mid = 0.5
                * (extract_leading_edge_onset(l, -15.0)? + extract_leading_edge_onset(r, -15.0)?);
            ((mid - 0.5 * itd).max(0.0), (mid + 0.5 * itd).max(0.0), itd)
        }
        ItdExtractionPolicy::WoodworthSphericalModel => {
            let p = pt.position;
            let itd = estimate_woodworth_itd_samples(
                p.azimuth_deg,
                p.elevation_deg,
                head_r,
                c_mps,
                sr_hz,
            )?;
            if itd >= 0.0 {
                (0.0, itd, itd)
            } else {
                (-itd, 0.0, itd)
            }
        }
    };
    Ok(MinPhaseHrirDecomposition {
        measurement_id: pt.measurement_id,
        min_phase_left,
        min_phase_right,
        left_onset_samples: lo,
        right_onset_samples: ro,
        itd_samples: itd,
        left_energy_ratio,
        right_energy_ratio,
    })
}
pub fn interpolate_hrtf_kernel(
    decomps: &BTreeMap<u32, MinPhaseHrirDecomposition>,
    bary: BarycentricQueryResult,
    _az: f64,
    _el: f64,
    sr_hz: u32,
) -> Res<InterpolatedHrtfKernel> {
    if !supported_sr(sr_hz) {
        return Err(err_msg("不支持的采样率"));
    }
    let n = decomps
        .get(&bary.measurement_ids[0])
        .ok_or_else(|| err_msg("未找到对应 SOFA 测量点"))?
        .min_phase_left
        .len();
    let (mut ml, mut mr, mut lo, mut ro) = (vec![0.0; n], vec![0.0; n], 0.0, 0.0);
    for (slot, id) in bary.measurement_ids.into_iter().enumerate() {
        let d = decomps
            .get(&id)
            .ok_or_else(|| err_msg("未找到对应 SOFA 测量点"))?;
        let w = bary.weights[slot];
        if w > 0.0 {
            for i in 0..n {
                (ml[i], mr[i]) = (
                    ml[i] + w * d.min_phase_left[i],
                    mr[i] + w * d.min_phase_right[i],
                );
            }
            (lo, ro) = (
                lo + w * d.left_onset_samples,
                ro + w * d.right_onset_samples,
            );
        }
    }
    let (m, itd) = (lo.min(ro), z0(ro - lo));
    Ok(InterpolatedHrtfKernel {
        barycentric: bary,
        min_phase_left: ml,
        min_phase_right: mr,
        left_delay: compute_lagrange4_taps((lo - m).max(0.0))?,
        right_delay: compute_lagrange4_taps((ro - m).max(0.0))?,
        itd_samples: itd,
        itd_micros: z0(itd * 1_000_000.0 / f64::from(sr_hz)),
    })
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldCompensationConfig {
    pub reference_distance_m: f64,
    pub head_radius_m: f64,
    pub min_safe_distance_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub max_ear_gain_db: f64,
}
impl Default for NearFieldCompensationConfig {
    fn default() -> Self {
        Self {
            reference_distance_m: 1.0,
            head_radius_m: 0.0875,
            min_safe_distance_m: 0.12,
            speed_of_sound_mps: 343.0,
            sample_rate_hz: 48000,
            max_ear_gain_db: 18.0,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldBandPoint {
    pub frequency_hz: f64,
    pub ild_delta_db: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldBiquadSection {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldEarGain {
    pub low_freq_shelf_db: f64,
    pub biquad: NearFieldBiquadSection,
}
#[derive(Debug, Clone, PartialEq)]
pub struct NearFieldCompensationCurve {
    pub is_nearfield: bool,
    pub effective_distance_m: f64,
    pub distance_clamped: bool,
    pub left: NearFieldEarGain,
    pub right: NearFieldEarGain,
    pub low_freq_ild_boost_db: f64,
    pub band_points: Vec<NearFieldBandPoint>,
}
pub fn compute_nearfield_compensation(
    az: f64,
    el: f64,
    dist_m: f64,
    cfg: NearFieldCompensationConfig,
) -> Res<NearFieldCompensationCurve> {
    let (hr, rd, md, lim) = (
        cfg.head_radius_m,
        cfg.reference_distance_m,
        cfg.min_safe_distance_m,
        cfg.max_ear_gain_db,
    );
    if !(dist_m.is_finite()
        && dist_m > 0.0
        && supported_sr(cfg.sample_rate_hz)
        && (0.05..=0.15).contains(&hr)
        && rd > hr * 2.0
        && md > hr
        && md < rd
        && lim > 0.0)
    {
        return Err(err_msg("近场补偿参数超出物理有效范围"));
    }
    let fc = cfg.speed_of_sound_mps / (2.0 * PI * hr);
    let is_nf = dist_m < rd;
    let eff = if is_nf { dist_m.max(md) } else { dist_m };
    let (l_lf, r_lf) = if !is_nf {
        (0.0, 0.0)
    } else {
        let u = SphericalCoord::new(az, el, eff)?.to_unit_vec3();
        let (src, sref) = (
            [u.x * eff, u.y * eff, u.z * eff],
            [u.x * rd, u.y * rd, u.z * rd],
        );
        let ear = |y: f64| {
            let d = |a: [f64; 3]| {
                (a[0] * a[0] + (a[1] - y).powi(2) + a[2] * a[2])
                    .sqrt()
                    .max(0.01)
            };
            let g = (20.0 * ((d(sref) / d(src)) / (rd / eff)).log10()).clamp(-lim, lim);
            let bass = (20.0 * (1.0 + hr * 0.65 * (1.0 / eff - 1.0 / rd).max(0.0)).log10())
                .clamp(0.0, lim * 0.5);
            z0((g + bass).clamp(-lim, lim))
        };
        (ear(hr), ear(-hr))
    };
    let band_points = BANDS_HZ
        .iter()
        .map(|&frequency_hz| {
            let w = if is_nf {
                1.0 / (1.0 + (frequency_hz / fc).powi(2))
            } else {
                0.0
            };
            NearFieldBandPoint {
                frequency_hz,
                ild_delta_db: z0((l_lf - r_lf) * w),
            }
        })
        .collect();
    let sr = f64::from(cfg.sample_rate_hz);
    Ok(NearFieldCompensationCurve {
        is_nearfield: is_nf,
        effective_distance_m: eff,
        distance_clamped: is_nf && dist_m < md,
        left: NearFieldEarGain {
            low_freq_shelf_db: l_lf,
            biquad: low_shelf_biquad(fc, l_lf, sr),
        },
        right: NearFieldEarGain {
            low_freq_shelf_db: r_lf,
            biquad: low_shelf_biquad(fc, r_lf, sr),
        },
        low_freq_ild_boost_db: z0(l_lf - r_lf),
        band_points,
    })
}
fn low_shelf_biquad(fc: f64, db: f64, sr: f64) -> NearFieldBiquadSection {
    if db.abs() <= 1.0e-6 {
        return NearFieldBiquadSection {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        };
    }
    let (a, w0) = (
        10.0_f64.powf(db / 40.0),
        2.0 * PI * fc.clamp(20.0, sr * 0.45) / sr,
    );
    let (cw, k) = (w0.cos(), 2.0 * a.sqrt() * (w0.sin() / 2.0_f64.sqrt()));
    let (ap, am) = (a + 1.0, a - 1.0);
    let a0 = ap + am * cw + k;
    NearFieldBiquadSection {
        b0: z0(a * (ap - am * cw + k) / a0),
        b1: z0(2.0 * a * (am - ap * cw) / a0),
        b2: z0(a * (ap - am * cw - k) / a0),
        a1: z0(-2.0 * (am + ap * cw) / a0),
        a2: z0((ap + am * cw - k) / a0),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct HrtfCacheKey {
    pub azimuth_bin: i32,
    pub elevation_bin: i32,
    pub distance_bucket_cm: u16,
    pub sample_rate_hz: u32,
    pub partition_size: u16,
}
impl HrtfCacheKey {
    pub fn from_spatial(
        az: f64,
        el: f64,
        dist_m: f64,
        step: f64,
        sr: u32,
        part: usize,
        ref_m: f64,
    ) -> Res<Self> {
        if !(step.is_finite()
            && step > 0.0
            && (16..=4096).contains(&part)
            && part.is_power_of_two())
        {
            return Err(err_msg("缓存键量化步长或分区大小非法"));
        }
        let d = if dist_m >= ref_m { ref_m } else { dist_m };
        Ok(Self {
            azimuth_bin: (normalize_azimuth_deg(az) / step).round() as i32,
            elevation_bin: (el.clamp(-90.0, 90.0) / step).round() as i32,
            distance_bucket_cm: (d * 100.0).round().clamp(1.0, 65000.0) as u16,
            sample_rate_hz: sr,
            partition_size: part as u16,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfCacheBudget {
    pub max_entries: usize,
    pub max_memory_bytes: usize,
    pub partition_size: usize,
    pub angular_quantization_deg: f64,
    pub complex_scalar_bytes: usize,
}
impl Default for HrtfCacheBudget {
    fn default() -> Self {
        Self {
            max_entries: 64,
            max_memory_bytes: 2 * 1024 * 1024,
            partition_size: 128,
            angular_quantization_deg: 2.5,
            complex_scalar_bytes: 8,
        }
    }
}
impl HrtfCacheBudget {
    pub fn estimate_entry_bytes(&self, ir_len: usize) -> usize {
        2 * ir_len.div_ceil(self.partition_size).max(1)
            * (self.partition_size + 1)
            * self.complex_scalar_bytes
            + 128
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct HrtfPartitionEntry {
    pub memory_bytes: usize,
    pub pinned: bool,
    pub access_seq: u64,
    pub kernel: InterpolatedHrtfKernel,
    pub nearfield: NearFieldCompensationCurve,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CacheEvictionReason {
    MemoryBudgetExceeded,
    EntryCountExceeded,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheEvictionRecord {
    pub evicted_key: HrtfCacheKey,
    pub reason: CacheEvictionReason,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CacheTelemetry {
    pub entry_count: usize,
    pub hit_count: u64,
    pub miss_count: u64,
    pub eviction_count: u64,
}
#[derive(Debug, Clone, Default)]
pub struct HrtfPartitionCache {
    budget: HrtfCacheBudget,
    entries: BTreeMap<HrtfCacheKey, HrtfPartitionEntry>,
    next_seq: u64,
    used_bytes: usize,
    hit_count: u64,
    miss_count: u64,
    eviction_count: u64,
}
impl HrtfPartitionCache {
    pub fn new(budget: HrtfCacheBudget) -> Res<Self> {
        if !(budget.max_entries > 0
            && budget.max_memory_bytes >= 512
            && (16..=4096).contains(&budget.partition_size)
            && budget.partition_size.is_power_of_two()
            && budget.angular_quantization_deg > 0.0
            && matches!(budget.complex_scalar_bytes, 8 | 16))
        {
            return Err(err_msg("HRTF 分区缓存预算参数非法"));
        }
        Ok(Self {
            budget,
            next_seq: 1,
            ..Default::default()
        })
    }
    pub fn get(&mut self, key: HrtfCacheKey) -> Option<&HrtfPartitionEntry> {
        let Some(e) = self.entries.get_mut(&key) else {
            self.miss_count += 1;
            return None;
        };
        (e.access_seq, self.next_seq, self.hit_count) =
            (self.next_seq, self.next_seq + 1, self.hit_count + 1);
        self.entries.get(&key)
    }
    pub fn insert(
        &mut self,
        key: HrtfCacheKey,
        kernel: InterpolatedHrtfKernel,
        nearfield: NearFieldCompensationCurve,
        pinned: bool,
    ) -> Res<Vec<CacheEvictionRecord>> {
        let (max_b, max_n) = (self.budget.max_memory_bytes, self.budget.max_entries);
        let bytes = self
            .budget
            .estimate_entry_bytes(kernel.min_phase_left.len());
        if bytes > max_b {
            return Err(err_msg("单条缓存占用超出预算上限"));
        }
        if let Some(old) = self.entries.remove(&key) {
            self.used_bytes = self.used_bytes.saturating_sub(old.memory_bytes);
        }
        let mut evictions = Vec::new();
        while self.entries.len() >= max_n || self.used_bytes + bytes > max_b {
            let reason = if self.used_bytes + bytes > max_b {
                CacheEvictionReason::MemoryBudgetExceeded
            } else {
                CacheEvictionReason::EntryCountExceeded
            };
            let victim = self
                .entries
                .iter()
                .filter(|(_, e)| !e.pinned)
                .min_by_key(|(_, e)| e.access_seq)
                .map(|(&k, _)| k);
            let Some(vk) = victim else {
                let pb = self
                    .entries
                    .values()
                    .filter(|e| e.pinned)
                    .map(|e| e.memory_bytes)
                    .sum();
                return Err(SofaHrtfError::BudgetExceededByPinnedEntries(
                    bytes, pb, max_b,
                ));
            };
            if let Some(rem) = self.entries.remove(&vk) {
                self.used_bytes = self.used_bytes.saturating_sub(rem.memory_bytes);
                self.eviction_count += 1;
                evictions.push(CacheEvictionRecord {
                    evicted_key: vk,
                    reason,
                });
            }
        }
        let access_seq = self.next_seq;
        self.next_seq += 1;
        let e = HrtfPartitionEntry {
            memory_bytes: bytes,
            pinned,
            access_seq,
            kernel,
            nearfield,
        };
        self.entries.insert(key, e);
        self.used_bytes += bytes;
        Ok(evictions)
    }
    pub fn telemetry(&self) -> CacheTelemetry {
        CacheTelemetry {
            entry_count: self.entries.len(),
            hit_count: self.hit_count,
            miss_count: self.miss_count,
            eviction_count: self.eviction_count,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    RaisedCosineHann,
    EqualPowerSinCos,
    SmoothstepCubic,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadePolicy {
    pub curve: CrossfadeCurve,
    pub block_size: usize,
    pub min_crossfade_blocks: usize,
    pub max_crossfade_blocks: usize,
    pub angular_trigger_deg: f64,
    pub itd_trigger_samples: f64,
    pub distance_trigger_m: f64,
    pub rapid_motion_deg_per_block: f64,
    pub max_seamless_step_delta: f64,
}
impl Default for CrossfadePolicy {
    fn default() -> Self {
        Self {
            curve: CrossfadeCurve::EqualPowerSinCos,
            block_size: 128,
            min_crossfade_blocks: 1,
            max_crossfade_blocks: 4,
            angular_trigger_deg: 0.75,
            itd_trigger_samples: 0.25,
            distance_trigger_m: 0.05,
            rapid_motion_deg_per_block: 12.0,
            max_seamless_step_delta: 0.12,
        }
    }
}
fn check_xf(p: CrossfadePolicy) -> Res<()> {
    let ok = p.block_size >= 16
        && p.block_size.is_power_of_two()
        && p.min_crossfade_blocks > 0
        && p.min_crossfade_blocks <= p.max_crossfade_blocks
        && p.rapid_motion_deg_per_block > 0.0
        && p.max_seamless_step_delta > 0.0;
    if ok {
        Ok(())
    } else {
        Err(err_msg("跨块交叉淡化策略参数非法"))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CrossfadePhase {
    #[default]
    Steady,
    Crossfading,
    DeferredPending,
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CrossfadePlan {
    pub triggered: bool,
    pub span_blocks: usize,
    pub coalesced_pending_update: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CrossfadeState {
    pub phase: CrossfadePhase,
    pub active_key: HrtfCacheKey,
    pub target_key: Option<HrtfCacheKey>,
    pub pending_key: Option<HrtfCacheKey>,
    pub active_position: SphericalCoord,
    pub active_itd_samples: f64,
    pub blocks_elapsed: usize,
    pub total_span_blocks: usize,
}
#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeTransitionReport {
    pub out_left: Vec<f64>,
    pub out_right: Vec<f64>,
    pub is_seamless: bool,
    pub completed_after_block: bool,
}
pub fn evaluate_crossfade_weights(curve: CrossfadeCurve, progress: f64) -> (f64, f64) {
    let p = progress.clamp(0.0, 1.0);
    let wn = match curve {
        CrossfadeCurve::Linear => p,
        CrossfadeCurve::RaisedCosineHann => 0.5 - 0.5 * (PI * p).cos(),
        CrossfadeCurve::EqualPowerSinCos => {
            return (z0((0.5 * PI * p).cos()), z0((0.5 * PI * p).sin()));
        }
        CrossfadeCurve::SmoothstepCubic => p * p * (3.0 - 2.0 * p),
    };
    (z0(1.0 - wn), z0(wn))
}
pub fn plan_block_crossfade(
    st: &mut CrossfadeState,
    nk: HrtfCacheKey,
    np: SphericalCoord,
    nitd: f64,
    pol: CrossfadePolicy,
) -> Res<CrossfadePlan> {
    check_xf(pol)?;
    let ang = st.active_position.to_unit_vec3().ang_deg(np.to_unit_vec3());
    let trig = nk != st.active_key
        && (ang >= pol.angular_trigger_deg
            || (nitd - st.active_itd_samples).abs() >= pol.itd_trigger_samples
            || (np.radius_m - st.active_position.radius_m).abs() >= pol.distance_trigger_m);
    let mut coalesced = false;
    if trig {
        if st.phase != CrossfadePhase::Steady {
            (st.pending_key, st.phase, coalesced) =
                (Some(nk), CrossfadePhase::DeferredPending, true);
        } else {
            let (lo, hi) = (pol.min_crossfade_blocks, pol.max_crossfade_blocks);
            let extra = (((hi - lo) as f64)
                * (ang / pol.rapid_motion_deg_per_block).clamp(0.0, 1.0))
            .round() as usize;
            st.total_span_blocks = (lo + extra).clamp(lo, hi);
            (st.phase, st.target_key, st.pending_key, st.blocks_elapsed) =
                (CrossfadePhase::Crossfading, Some(nk), None, 0);
        }
    }
    Ok(CrossfadePlan {
        triggered: trig,
        span_blocks: st.total_span_blocks,
        coalesced_pending_update: coalesced,
    })
}
pub fn apply_stereo_crossfade(
    st: &mut CrossfadeState,
    old_l: &[f64],
    old_r: &[f64],
    new_l: &[f64],
    new_r: &[f64],
    pol: CrossfadePolicy,
    fin_pos: SphericalCoord,
    fin_itd: f64,
) -> Res<CrossfadeTransitionReport> {
    check_xf(pol)?;
    let n = pol.block_size;
    if [old_l, old_r, new_l, new_r].iter().any(|b| b.len() != n) {
        return Err(err_msg("交叉淡化块长不匹配"));
    }
    let (ts, base) = (
        (st.total_span_blocks.max(1) * n) as f64,
        (st.blocks_elapsed * n) as f64,
    );
    let (mut ol, mut or): (Vec<f64>, Vec<f64>) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let mut max_step = 0.0_f64;
    for i in 0..n {
        let p = ((base + (i as f64) + 1.0) / ts).clamp(0.0, 1.0);
        let (wo, wn) = if st.phase == CrossfadePhase::Steady {
            (0.0, 1.0)
        } else {
            evaluate_crossfade_weights(pol.curve, p)
        };
        let (l, r) = (
            z0(wo * old_l[i] + wn * new_l[i]),
            z0(wo * old_r[i] + wn * new_r[i]),
        );
        if i > 0 {
            max_step = max_step
                .max((l - ol[i - 1]).abs())
                .max((r - or[i - 1]).abs());
        }
        ol.push(l);
        or.push(r);
    }
    let mut completed = false;
    if st.phase != CrossfadePhase::Steady {
        st.blocks_elapsed += 1;
        if st.blocks_elapsed >= st.total_span_blocks.max(1) {
            if let Some(target) = st.target_key.take() {
                st.active_key = target;
            }
            (
                st.active_position,
                st.active_itd_samples,
                st.blocks_elapsed,
                completed,
            ) = (fin_pos, fin_itd, 0, true);
            (st.target_key, st.phase, st.total_span_blocks) = match st.pending_key.take() {
                Some(p) => (
                    Some(p),
                    CrossfadePhase::Crossfading,
                    pol.min_crossfade_blocks,
                ),
                None => (None, CrossfadePhase::Steady, 0),
            };
        }
    }
    Ok(CrossfadeTransitionReport {
        out_left: ol,
        out_right: or,
        is_seamless: max_step <= pol.max_seamless_step_delta,
        completed_after_block: completed,
    })
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialSourceQuery {
    pub source_id: u32,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
    pub pin_in_cache: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SpatialRenderStepReport {
    pub cache_hit: bool,
    pub barycentric: BarycentricQueryResult,
    pub itd_samples: f64,
    pub itd_micros: f64,
    pub is_nearfield: bool,
    pub low_freq_ild_boost_db: f64,
    pub crossfade_plan: CrossfadePlan,
    pub telemetry: CacheTelemetry,
}
#[derive(Debug, Clone)]
pub struct SofaHrtfBarycentricEngine {
    pub validation: SofaGridValidationReport,
    pub triangulation: SphericalTriangulation,
    pub decompositions: BTreeMap<u32, MinPhaseHrirDecomposition>,
    pub nearfield_config: NearFieldCompensationConfig,
    pub weight_mode: BarycentricWeightMode,
    pub crossfade_policy: CrossfadePolicy,
    pub cache: HrtfPartitionCache,
    pub source_states: BTreeMap<u32, CrossfadeState>,
}
impl SofaHrtfBarycentricEngine {
    pub fn build(
        ds: &SofaDatasetSpec,
        gpol: SofaGridPolicy,
        ipol: ItdExtractionPolicy,
        weight_mode: BarycentricWeightMode,
        nearfield_config: NearFieldCompensationConfig,
        budget: HrtfCacheBudget,
        crossfade_policy: CrossfadePolicy,
    ) -> Res<Self> {
        check_xf(crossfade_policy)?;
        let (validation, triangulation, cache) = (
            validate_sofa_grid(ds, gpol)?,
            build_spherical_delaunay(ds)?,
            HrtfPartitionCache::new(budget)?,
        );
        let decompositions = ds
            .measurements
            .iter()
            .map(|p| {
                Ok((
                    p.measurement_id,
                    decompose_min_phase_hrir(
                        p,
                        ds.sample_rate_hz,
                        ds.head_radius_m,
                        ds.speed_of_sound_mps,
                        ipol,
                    )?,
                ))
            })
            .collect::<Res<BTreeMap<_, _>>>()?;
        Ok(Self {
            validation,
            triangulation,
            decompositions,
            nearfield_config,
            weight_mode,
            crossfade_policy,
            cache,
            source_states: BTreeMap::new(),
        })
    }
    pub fn resolve_source_step(&mut self, q: SpatialSourceQuery) -> Res<SpatialRenderStepReport> {
        let pos = SphericalCoord::new(q.azimuth_deg, q.elevation_deg, q.distance_m)?;
        let (az, el, d) = (pos.azimuth_deg, pos.elevation_deg, pos.radius_m);
        let (b, sr) = (self.cache.budget, self.validation.sample_rate_hz);
        let key = HrtfCacheKey::from_spatial(
            az,
            el,
            d,
            b.angular_quantization_deg,
            sr,
            b.partition_size,
            self.nearfield_config.reference_distance_m,
        )?;
        let cache_hit = self.cache.get(key).is_some();
        if !cache_hit {
            let bary =
                query_barycentric_weights(&self.triangulation, az, el, self.weight_mode, 0.05)?;
            let k = interpolate_hrtf_kernel(&self.decompositions, bary, az, el, sr)?;
            let nf = compute_nearfield_compensation(az, el, d, self.nearfield_config)?;
            self.cache.insert(key, k, nf, q.pin_in_cache)?;
        }
        let e = self
            .cache
            .entries
            .get(&key)
            .ok_or_else(|| err_msg("缓存条目读取失败"))?;
        let (barycentric, itd_samples, itd_micros, is_nearfield, low_freq_ild_boost_db) = (
            e.kernel.barycentric,
            e.kernel.itd_samples,
            e.kernel.itd_micros,
            e.nearfield.is_nearfield,
            e.nearfield.low_freq_ild_boost_db,
        );
        let crossfade_plan = if let Some(st) = self.source_states.get_mut(&q.source_id) {
            plan_block_crossfade(st, key, pos, itd_samples, self.crossfade_policy)?
        } else {
            self.source_states.insert(
                q.source_id,
                CrossfadeState {
                    active_key: key,
                    active_position: pos,
                    active_itd_samples: itd_samples,
                    ..Default::default()
                },
            );
            CrossfadePlan::default()
        };
        Ok(SpatialRenderStepReport {
            cache_hit,
            barycentric,
            itd_samples,
            itd_micros,
            is_nearfield,
            low_freq_ild_boost_db,
            crossfade_plan,
            telemetry: self.cache.telemetry(),
        })
    }
    pub fn summary_digest(&self) -> u64 {
        let (t, mut h) = (self.cache.telemetry(), self.validation.dataset_fingerprint);
        for v in [
            self.triangulation.triangles.len() as u64,
            t.entry_count as u64,
            t.hit_count,
            t.miss_count,
            t.eviction_count,
        ] {
            fnv_u64(&mut h, v);
        }
        h
    }
}
