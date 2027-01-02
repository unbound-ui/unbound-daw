use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlurTieKind {
    Tie,
    Slur,
    PhraseSlur,
    EditorialTie,
}

impl SlurTieKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Tie => "延音线",
            Self::Slur => "圆滑线",
            Self::PhraseSlur => "乐句连音线",
            Self::EditorialTie => "校订延音线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArcDirection {
    Up,
    Down,
}

impl ArcDirection {
    pub fn sign(self) -> f64 {
        match self {
            Self::Up => 1.0,
            Self::Down => -1.0,
        }
    }

    pub fn flip(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "向上拱起",
            Self::Down => "向下弯曲",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    StaffLine,
    Stem,
    Notehead,
    Accidental,
    Dot,
    LedgerLine,
    Barline,
    Clef,
    Lyric,
    ChordSymbol,
}

impl ObstacleKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::StaffLine => "staff_line",
            Self::Stem => "stem",
            Self::Notehead => "notehead",
            Self::Accidental => "accidental",
            Self::Dot => "dot",
            Self::LedgerLine => "ledger_line",
            Self::Barline => "barline",
            Self::Clef => "clef",
            Self::Lyric => "lyric",
            Self::ChordSymbol => "chord_symbol",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StaffLine => "五线谱线",
            Self::Stem => "符杆",
            Self::Notehead => "符头",
            Self::Accidental => "临时升降号",
            Self::Dot => "附点",
            Self::LedgerLine => "加线",
            Self::Barline => "小节线",
            Self::Clef => "谱号",
            Self::Lyric => "歌词",
            Self::ChordSymbol => "和弦标记",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    pub x_sp: f64,
    pub y_sp: f64,
}

impl Point2D {
    pub fn new(x_sp: f64, y_sp: f64) -> Self {
        Self { x_sp, y_sp }
    }

    pub fn is_finite(self) -> bool {
        self.x_sp.is_finite() && self.y_sp.is_finite()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x_sp - other.x_sp;
        let dy = self.y_sp - other.y_sp;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBoxSp {
    pub min_x_sp: f64,
    pub min_y_sp: f64,
    pub max_x_sp: f64,
    pub max_y_sp: f64,
}

impl BoundingBoxSp {
    pub fn is_valid(self) -> bool {
        self.min_x_sp.is_finite()
            && self.min_y_sp.is_finite()
            && self.max_x_sp.is_finite()
            && self.max_y_sp.is_finite()
            && self.min_x_sp <= self.max_x_sp
            && self.min_y_sp <= self.max_y_sp
    }

    pub fn expanded(self, margin_sp: f64) -> Self {
        Self {
            min_x_sp: self.min_x_sp - margin_sp,
            min_y_sp: self.min_y_sp - margin_sp,
            max_x_sp: self.max_x_sp + margin_sp,
            max_y_sp: self.max_y_sp + margin_sp,
        }
    }

    pub fn contains_point(self, point: Point2D) -> bool {
        point.x_sp >= self.min_x_sp
            && point.x_sp <= self.max_x_sp
            && point.y_sp >= self.min_y_sp
            && point.y_sp <= self.max_y_sp
    }

    pub fn intersects(self, other: Self) -> bool {
        self.min_x_sp <= other.max_x_sp
            && self.max_x_sp >= other.min_x_sp
            && self.min_y_sp <= other.max_y_sp
            && self.max_y_sp >= other.min_y_sp
    }

    pub fn width(self) -> f64 {
        (self.max_x_sp - self.min_x_sp).max(0.0)
    }

    pub fn height(self) -> f64 {
        (self.max_y_sp - self.min_y_sp).max(0.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreObstacle {
    pub id: String,
    pub kind: ObstacleKind,
    pub bounds: BoundingBoxSp,
    pub staff_index: u8,
    pub system_index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteAnchor {
    pub note_id: u64,
    pub x_sp: f64,
    pub y_sp: f64,
    pub stem_up: bool,
    pub has_dot: bool,
    pub system_index: u32,
    pub measure_index: u32,
    pub staff_index: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurTieSpecInput {
    pub id: String,
    pub kind: SlurTieKind,
    pub start: NoteAnchor,
    pub end: NoteAnchor,
    pub preferred_direction: Option<ArcDirection>,
    pub allow_direction_flip: bool,
    pub system_right_barline_x_sp: Option<f64>,
    pub next_system_clef_right_x_sp: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierSp {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
}

impl CubicBezierSp {
    pub fn eval(self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let uu = u * u;
        let uuu = uu * u;
        let tt = t * t;
        let ttt = tt * t;
        let x_sp = uuu * self.p0.x_sp
            + 3.0 * uu * t * self.p1.x_sp
            + 3.0 * u * tt * self.p2.x_sp
            + ttt * self.p3.x_sp;
        let y_sp = uuu * self.p0.y_sp
            + 3.0 * uu * t * self.p1.y_sp
            + 3.0 * u * tt * self.p2.y_sp
            + ttt * self.p3.y_sp;
        Point2D::new(x_sp, y_sp)
    }

    pub fn is_finite(self) -> bool {
        self.p0.is_finite() && self.p1.is_finite() && self.p2.is_finite() && self.p3.is_finite()
    }

    pub fn approx_bounds(self, samples: usize) -> BoundingBoxSp {
        let steps = samples.max(4);
        let mut min_x_sp = self.p0.x_sp;
        let mut max_x_sp = self.p0.x_sp;
        let mut min_y_sp = self.p0.y_sp;
        let mut max_y_sp = self.p0.y_sp;
        let mut idx = 1usize;
        while idx <= steps {
            let t = (idx as f64) / (steps as f64);
            let p = self.eval(t);
            min_x_sp = min_x_sp.min(p.x_sp);
            max_x_sp = max_x_sp.max(p.x_sp);
            min_y_sp = min_y_sp.min(p.y_sp);
            max_y_sp = max_y_sp.max(p.y_sp);
            idx += 1;
        }
        BoundingBoxSp {
            min_x_sp,
            min_y_sp,
            max_x_sp,
            max_y_sp,
        }
    }

    pub fn approx_arc_length_sp(self, samples: usize) -> f64 {
        let steps = samples.max(4);
        let mut total = 0.0;
        let mut prev = self.p0;
        let mut idx = 1usize;
        while idx <= steps {
            let t = (idx as f64) / (steps as f64);
            let cur = self.eval(t);
            total += prev.distance_to(cur);
            prev = cur;
            idx += 1;
        }
        total
    }

    pub fn hits_box(self, bounds: BoundingBoxSp, margin_sp: f64, samples: usize) -> bool {
        let expanded = bounds.expanded(margin_sp);
        let steps = samples.max(4);
        let mut idx = 1usize;
        while idx < steps {
            let t = (idx as f64) / (steps as f64);
            let p = self.eval(t);
            if expanded.contains_point(p) {
                return true;
            }
            idx += 1;
        }
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlurTieSegmentRole {
    Complete,
    SystemBreakStart,
    SystemBreakEnd,
}

impl SlurTieSegmentRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Complete => "完整弧线",
            Self::SystemBreakStart => "跨行前段",
            Self::SystemBreakEnd => "跨行后段",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurTieSegment {
    pub parent_id: String,
    pub kind: SlurTieKind,
    pub role: SlurTieSegmentRole,
    pub system_index: u32,
    pub staff_index: u8,
    pub direction: ArcDirection,
    pub curve: CubicBezierSp,
    pub thickness_mid_sp: f64,
    pub thickness_end_sp: f64,
    pub height_sp: f64,
    pub iterations_used: u8,
    pub flipped_direction: bool,
    pub remaining_collisions: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionAvoidParams {
    pub tie_endpoint_notehead_clearance_sp: f64,
    pub tie_dot_clearance_sp: f64,
    pub base_height_sp: f64,
    pub height_span_factor: f64,
    pub min_height_sp: f64,
    pub max_height_sp: f64,
    pub lift_step_sp: f64,
    pub max_lift_iterations: u8,
    pub system_break_lead_out_sp: f64,
    pub system_break_lead_in_sp: f64,
    pub obstacle_margin_sp: f64,
    pub bezier_samples: usize,
    pub control_handle_ratio: f64,
    pub thickness_mid_sp: f64,
    pub thickness_end_sp: f64,
    pub mm_per_staff_space: f64,
}

impl Default for CollisionAvoidParams {
    fn default() -> Self {
        Self {
            tie_endpoint_notehead_clearance_sp: 0.35,
            tie_dot_clearance_sp: 0.25,
            base_height_sp: 0.45,
            height_span_factor: 0.08,
            min_height_sp: 0.55,
            max_height_sp: 1.80,
            lift_step_sp: 0.35,
            max_lift_iterations: 3,
            system_break_lead_out_sp: 0.60,
            system_break_lead_in_sp: 0.50,
            obstacle_margin_sp: 0.15,
            bezier_samples: 16,
            control_handle_ratio: 0.25,
            thickness_mid_sp: 0.18,
            thickness_end_sp: 0.06,
            mm_per_staff_space: 1.75,
        }
    }
}

impl CollisionAvoidParams {
    pub fn validate(&self) -> Result<(), SlurTieLayoutError> {
        let non_neg_fields = [
            self.tie_endpoint_notehead_clearance_sp,
            self.tie_dot_clearance_sp,
            self.base_height_sp,
            self.height_span_factor,
            self.min_height_sp,
            self.max_height_sp,
            self.lift_step_sp,
            self.system_break_lead_out_sp,
            self.system_break_lead_in_sp,
            self.obstacle_margin_sp,
            self.control_handle_ratio,
            self.thickness_mid_sp,
            self.thickness_end_sp,
            self.mm_per_staff_space,
        ];
        if non_neg_fields.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(SlurTieLayoutError::InvalidParams(
                "排版避碰参数存在非有限值或负数".to_string(),
            ));
        }
        if self.min_height_sp > self.max_height_sp {
            return Err(SlurTieLayoutError::InvalidParams(
                "最小弧高不得大于最大弧高".to_string(),
            ));
        }
        if self.bezier_samples < 4 {
            return Err(SlurTieLayoutError::InvalidParams(
                "贝塞尔采样点数不得小于 4".to_string(),
            ));
        }
        if self.control_handle_ratio <= 0.0 || self.control_handle_ratio >= 0.5 {
            return Err(SlurTieLayoutError::InvalidParams(
                "控制柄比例必须位于 (0.0, 0.5) 开区间内".to_string(),
            ));
        }
        if self.thickness_end_sp > self.thickness_mid_sp {
            return Err(SlurTieLayoutError::InvalidParams(
                "端点线宽不得大于中段线宽".to_string(),
            ));
        }
        if self.mm_per_staff_space <= 0.0 {
            return Err(SlurTieLayoutError::InvalidParams(
                "五线谱线距毫米换算系数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlurTieLayoutError {
    InvalidParams(String),
    EmptyIdentifier(String),
    DuplicateIdentifier(String),
    NonFiniteCoordinate(String),
    InvalidSpan(String),
    CrossStaffMismatch(String),
    MissingSystemBreakBoundary(String),
    InvalidObstacleBounds(String),
}

impl fmt::Display for SlurTieLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParams(msg) => write!(f, "避碰参数无效：{msg}"),
            Self::EmptyIdentifier(msg) => write!(f, "连线或障碍物标识为空：{msg}"),
            Self::DuplicateIdentifier(msg) => write!(f, "连线标识重复：{msg}"),
            Self::NonFiniteCoordinate(msg) => write!(f, "坐标存在非有限数值：{msg}"),
            Self::InvalidSpan(msg) => write!(f, "连线水平跨度非法：{msg}"),
            Self::CrossStaffMismatch(msg) => write!(f, "跨谱表端点暂不支持单线排版：{msg}"),
            Self::MissingSystemBreakBoundary(msg) => write!(f, "跨行拆分缺少边界坐标：{msg}"),
            Self::InvalidObstacleBounds(msg) => write!(f, "障碍物包围盒非法：{msg}"),
        }
    }
}

impl std::error::Error for SlurTieLayoutError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurTieLayoutReport {
    pub segments_by_id: BTreeMap<String, Vec<SlurTieSegment>>,
    pub total_segments: usize,
    pub total_system_breaks: usize,
    pub total_flipped: usize,
    pub unresolved_collision_count: usize,
    pub collision_counts_by_kind: BTreeMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct SlurTieLayoutEngine {
    params: CollisionAvoidParams,
}

impl SlurTieLayoutEngine {
    pub fn new(params: CollisionAvoidParams) -> Result<Self, SlurTieLayoutError> {
        params.validate()?;
        Ok(Self { params })
    }

    pub fn params(&self) -> CollisionAvoidParams {
        self.params
    }

    pub fn sp_to_mm(&self, value_sp: f64) -> f64 {
        value_sp * self.params.mm_per_staff_space
    }

    pub fn compute_dynamic_height_sp(&self, span_x_sp: f64) -> f64 {
        let clamped_span = if span_x_sp.is_finite() {
            span_x_sp.abs()
        } else {
            0.0
        };
        let raw = self.params.base_height_sp + self.params.height_span_factor * clamped_span;
        raw.clamp(self.params.min_height_sp, self.params.max_height_sp)
    }

    pub fn default_direction(
        kind: SlurTieKind,
        start: &NoteAnchor,
        end: &NoteAnchor,
    ) -> ArcDirection {
        match kind {
            SlurTieKind::Tie | SlurTieKind::EditorialTie => {
                if start.stem_up {
                    ArcDirection::Down
                } else {
                    ArcDirection::Up
                }
            }
            SlurTieKind::Slur | SlurTieKind::PhraseSlur => {
                if start.stem_up && end.stem_up {
                    ArcDirection::Down
                } else if !start.stem_up && !end.stem_up {
                    ArcDirection::Up
                } else {
                    ArcDirection::Up
                }
            }
        }
    }

    pub fn solve_single(
        &self,
        spec: &SlurTieSpecInput,
        obstacles: &[ScoreObstacle],
    ) -> Result<Vec<SlurTieSegment>, SlurTieLayoutError> {
        self.validate_spec(spec)?;
        self.validate_obstacles(obstacles)?;

        let base_dir = spec
            .preferred_direction
            .unwrap_or_else(|| Self::default_direction(spec.kind, &spec.start, &spec.end));

        if spec.start.system_index == spec.end.system_index {
            if spec.end.x_sp <= spec.start.x_sp {
                return Err(SlurTieLayoutError::InvalidSpan(format!(
                    "同谱行连线 {} 终点横坐标必须大于起点",
                    spec.id
                )));
            }
            let (p0, p3) = self.compute_complete_endpoints(spec, base_dir);
            let segment = self.resolve_segment(
                &spec.id,
                spec.kind,
                SlurTieSegmentRole::Complete,
                spec.start.system_index,
                spec.start.staff_index,
                base_dir,
                p0,
                p3,
                spec.allow_direction_flip,
                obstacles,
            );
            return Ok(vec![segment]);
        }

        let barline_x = spec.system_right_barline_x_sp.ok_or_else(|| {
            SlurTieLayoutError::MissingSystemBreakBoundary(format!(
                "连线 {} 跨行但未提供前一行右侧小节线坐标",
                spec.id
            ))
        })?;
        let clef_right_x = spec.next_system_clef_right_x_sp.ok_or_else(|| {
            SlurTieLayoutError::MissingSystemBreakBoundary(format!(
                "连线 {} 跨行但未提供后一行谱号右侧坐标",
                spec.id
            ))
        })?;
        if !barline_x.is_finite() || !clef_right_x.is_finite() {
            return Err(SlurTieLayoutError::NonFiniteCoordinate(format!(
                "连线 {} 的跨行边界坐标非有限",
                spec.id
            )));
        }

        let start_p0 = self.offset_start_endpoint(spec.start, base_dir);
        let start_p3 = Point2D::new(
            barline_x + self.params.system_break_lead_out_sp,
            start_p0.y_sp,
        );
        if start_p3.x_sp <= start_p0.x_sp {
            return Err(SlurTieLayoutError::InvalidSpan(format!(
                "跨行连线 {} 前段延伸终点未超过起点",
                spec.id
            )));
        }

        let end_p3 = self.offset_end_endpoint(spec.end, base_dir);
        let end_p0 = Point2D::new(
            clef_right_x - self.params.system_break_lead_in_sp,
            end_p3.y_sp,
        );
        if end_p3.x_sp <= end_p0.x_sp {
            return Err(SlurTieLayoutError::InvalidSpan(format!(
                "跨行连线 {} 后段终点未超过谱号后入点",
                spec.id
            )));
        }

        let first = self.resolve_segment(
            &spec.id,
            spec.kind,
            SlurTieSegmentRole::SystemBreakStart,
            spec.start.system_index,
            spec.start.staff_index,
            base_dir,
            start_p0,
            start_p3,
            spec.allow_direction_flip,
            obstacles,
        );
        let second = self.resolve_segment(
            &spec.id,
            spec.kind,
            SlurTieSegmentRole::SystemBreakEnd,
            spec.end.system_index,
            spec.end.staff_index,
            base_dir,
            end_p0,
            end_p3,
            spec.allow_direction_flip,
            obstacles,
        );
        Ok(vec![first, second])
    }

    pub fn solve_batch(
        &self,
        specs: &[SlurTieSpecInput],
        obstacles: &[ScoreObstacle],
    ) -> Result<SlurTieLayoutReport, SlurTieLayoutError> {
        self.validate_obstacles(obstacles)?;
        let mut seen_ids = BTreeSet::new();
        let mut segments_by_id = BTreeMap::new();
        let mut total_segments = 0usize;
        let mut total_system_breaks = 0usize;
        let mut total_flipped = 0usize;
        let mut unresolved_collision_count = 0usize;
        let mut obstacle_kind_map = BTreeMap::new();
        for obs in obstacles {
            obstacle_kind_map.insert(obs.id.as_str(), obs.kind);
        }
        let mut collision_counts_by_kind = BTreeMap::new();

        for spec in specs {
            if spec.id.trim().is_empty() {
                return Err(SlurTieLayoutError::EmptyIdentifier(
                    "批量输入中包含空白连线标识".to_string(),
                ));
            }
            if !seen_ids.insert(spec.id.clone()) {
                return Err(SlurTieLayoutError::DuplicateIdentifier(format!(
                    "检测到重复连线标识 {}",
                    spec.id
                )));
            }
            let segs = self.solve_single(spec, obstacles)?;
            if segs.len() > 1 {
                total_system_breaks += 1;
            }
            for seg in &segs {
                total_segments += 1;
                if seg.flipped_direction {
                    total_flipped += 1;
                }
                unresolved_collision_count += seg.remaining_collisions.len();
                for obs_id in &seg.remaining_collisions {
                    if let Some(kind) = obstacle_kind_map.get(obs_id.as_str()) {
                        let key = kind.key().to_string();
                        let counter = collision_counts_by_kind.entry(key).or_insert(0usize);
                        *counter += 1;
                    }
                }
            }
            segments_by_id.insert(spec.id.clone(), segs);
        }

        Ok(SlurTieLayoutReport {
            segments_by_id,
            total_segments,
            total_system_breaks,
            total_flipped,
            unresolved_collision_count,
            collision_counts_by_kind,
        })
    }

    pub fn audit_collisions(
        &self,
        segments: &[SlurTieSegment],
        obstacles: &[ScoreObstacle],
    ) -> BTreeMap<String, Vec<String>> {
        let mut result = BTreeMap::new();
        for seg in segments {
            let hits = self.detect_hits(seg.system_index, seg.staff_index, seg.curve, obstacles);
            if !hits.is_empty() {
                let key = format!("{}:{:?}", seg.parent_id, seg.role);
                result.insert(key, hits);
            }
        }
        result
    }

    fn validate_spec(&self, spec: &SlurTieSpecInput) -> Result<(), SlurTieLayoutError> {
        if spec.id.trim().is_empty() {
            return Err(SlurTieLayoutError::EmptyIdentifier(
                "连线标识不能为空".to_string(),
            ));
        }
        if !spec.start.x_sp.is_finite()
            || !spec.start.y_sp.is_finite()
            || !spec.end.x_sp.is_finite()
            || !spec.end.y_sp.is_finite()
        {
            return Err(SlurTieLayoutError::NonFiniteCoordinate(format!(
                "连线 {} 的起止音符坐标非有限",
                spec.id
            )));
        }
        if spec.start.staff_index != spec.end.staff_index {
            return Err(SlurTieLayoutError::CrossStaffMismatch(format!(
                "连线 {} 起点谱表 {} 与终点谱表 {} 不一致",
                spec.id, spec.start.staff_index, spec.end.staff_index
            )));
        }
        if spec.end.system_index < spec.start.system_index {
            return Err(SlurTieLayoutError::InvalidSpan(format!(
                "连线 {} 终点谱行索引小于起点谱行索引",
                spec.id
            )));
        }
        Ok(())
    }

    fn validate_obstacles(&self, obstacles: &[ScoreObstacle]) -> Result<(), SlurTieLayoutError> {
        for obs in obstacles {
            if obs.id.trim().is_empty() {
                return Err(SlurTieLayoutError::EmptyIdentifier(
                    "障碍物标识不能为空".to_string(),
                ));
            }
            if !obs.bounds.is_valid() {
                return Err(SlurTieLayoutError::InvalidObstacleBounds(format!(
                    "障碍物 {} 包围盒无效",
                    obs.id
                )));
            }
        }
        Ok(())
    }

    fn offset_start_endpoint(&self, anchor: NoteAnchor, dir: ArcDirection) -> Point2D {
        let dot_extra = if anchor.has_dot {
            self.params.tie_dot_clearance_sp
        } else {
            0.0
        };
        let x_sp = anchor.x_sp + self.params.tie_endpoint_notehead_clearance_sp + dot_extra;
        let y_sp = anchor.y_sp + dir.sign() * self.params.tie_endpoint_notehead_clearance_sp;
        Point2D::new(x_sp, y_sp)
    }

    fn offset_end_endpoint(&self, anchor: NoteAnchor, dir: ArcDirection) -> Point2D {
        let x_sp = anchor.x_sp - self.params.tie_endpoint_notehead_clearance_sp;
        let y_sp = anchor.y_sp + dir.sign() * self.params.tie_endpoint_notehead_clearance_sp;
        Point2D::new(x_sp, y_sp)
    }

    fn compute_complete_endpoints(
        &self,
        spec: &SlurTieSpecInput,
        dir: ArcDirection,
    ) -> (Point2D, Point2D) {
        let p0 = self.offset_start_endpoint(spec.start, dir);
        let p3 = self.offset_end_endpoint(spec.end, dir);
        if p3.x_sp > p0.x_sp {
            (p0, p3)
        } else {
            let y0 = spec.start.y_sp + dir.sign() * self.params.tie_endpoint_notehead_clearance_sp;
            let y3 = spec.end.y_sp + dir.sign() * self.params.tie_endpoint_notehead_clearance_sp;
            (
                Point2D::new(spec.start.x_sp, y0),
                Point2D::new(spec.end.x_sp, y3),
            )
        }
    }

    fn build_curve(
        &self,
        p0: Point2D,
        p3: Point2D,
        dir: ArcDirection,
        height_sp: f64,
    ) -> CubicBezierSp {
        let span_x = p3.x_sp - p0.x_sp;
        let handle_x = span_x * self.params.control_handle_ratio;
        let dy = dir.sign() * height_sp;
        let p1 = Point2D::new(p0.x_sp + handle_x, p0.y_sp + dy);
        let p2 = Point2D::new(p3.x_sp - handle_x, p3.y_sp + dy);
        CubicBezierSp { p0, p1, p2, p3 }
    }

    fn detect_hits(
        &self,
        system_index: u32,
        staff_index: u8,
        curve: CubicBezierSp,
        obstacles: &[ScoreObstacle],
    ) -> Vec<String> {
        let curve_bounds = curve.approx_bounds(self.params.bezier_samples);
        let mut hits = Vec::new();
        for obs in obstacles {
            if obs.system_index != system_index || obs.staff_index != staff_index {
                continue;
            }
            if !curve_bounds.intersects(obs.bounds.expanded(self.params.obstacle_margin_sp)) {
                continue;
            }
            if curve.hits_box(
                obs.bounds,
                self.params.obstacle_margin_sp,
                self.params.bezier_samples,
            ) {
                hits.push(obs.id.clone());
            }
        }
        hits.sort();
        hits
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_segment(
        &self,
        parent_id: &str,
        kind: SlurTieKind,
        role: SlurTieSegmentRole,
        system_index: u32,
        staff_index: u8,
        initial_dir: ArcDirection,
        p0: Point2D,
        p3: Point2D,
        allow_direction_flip: bool,
        obstacles: &[ScoreObstacle],
    ) -> SlurTieSegment {
        let base_height = self.compute_dynamic_height_sp(p3.x_sp - p0.x_sp);
        let primary = self.try_lift_direction(
            system_index,
            staff_index,
            initial_dir,
            p0,
            p3,
            base_height,
            obstacles,
        );
        if primary.3.is_empty() || !allow_direction_flip {
            return SlurTieSegment {
                parent_id: parent_id.to_string(),
                kind,
                role,
                system_index,
                staff_index,
                direction: initial_dir,
                curve: primary.0,
                thickness_mid_sp: self.params.thickness_mid_sp,
                thickness_end_sp: self.params.thickness_end_sp,
                height_sp: primary.1,
                iterations_used: primary.2,
                flipped_direction: false,
                remaining_collisions: primary.3,
            };
        }

        let flipped_dir = initial_dir.flip();
        let shift_y = (flipped_dir.sign() - initial_dir.sign())
            * self.params.tie_endpoint_notehead_clearance_sp;
        let fp0 = Point2D::new(p0.x_sp, p0.y_sp + shift_y);
        let fp3 = Point2D::new(p3.x_sp, p3.y_sp + shift_y);
        let secondary = self.try_lift_direction(
            system_index,
            staff_index,
            flipped_dir,
            fp0,
            fp3,
            base_height,
            obstacles,
        );

        if secondary.3.len() < primary.3.len() {
            SlurTieSegment {
                parent_id: parent_id.to_string(),
                kind,
                role,
                system_index,
                staff_index,
                direction: flipped_dir,
                curve: secondary.0,
                thickness_mid_sp: self.params.thickness_mid_sp,
                thickness_end_sp: self.params.thickness_end_sp,
                height_sp: secondary.1,
                iterations_used: secondary.2,
                flipped_direction: true,
                remaining_collisions: secondary.3,
            }
        } else {
            SlurTieSegment {
                parent_id: parent_id.to_string(),
                kind,
                role,
                system_index,
                staff_index,
                direction: initial_dir,
                curve: primary.0,
                thickness_mid_sp: self.params.thickness_mid_sp,
                thickness_end_sp: self.params.thickness_end_sp,
                height_sp: primary.1,
                iterations_used: primary.2,
                flipped_direction: false,
                remaining_collisions: primary.3,
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn try_lift_direction(
        &self,
        system_index: u32,
        staff_index: u8,
        dir: ArcDirection,
        p0: Point2D,
        p3: Point2D,
        base_height: f64,
        obstacles: &[ScoreObstacle],
    ) -> (CubicBezierSp, f64, u8, Vec<String>) {
        let mut height = base_height;
        let mut best_curve = self.build_curve(p0, p3, dir, height);
        let mut best_hits = self.detect_hits(system_index, staff_index, best_curve, obstacles);
        let mut best_height = height;
        let mut best_iter = 0u8;

        if best_hits.is_empty() {
            return (best_curve, best_height, best_iter, best_hits);
        }

        let mut iter = 1u8;
        while iter <= self.params.max_lift_iterations {
            height += self.params.lift_step_sp;
            let curve = self.build_curve(p0, p3, dir, height);
            let hits = self.detect_hits(system_index, staff_index, curve, obstacles);
            if hits.len() < best_hits.len() || hits.is_empty() {
                best_curve = curve;
                best_height = height;
                best_iter = iter;
                best_hits = hits;
            }
            if best_hits.is_empty() {
                break;
            }
            iter += 1;
        }

        (best_curve, best_height, best_iter, best_hits)
    }
}

#[cfg(test)]
mod tests;
