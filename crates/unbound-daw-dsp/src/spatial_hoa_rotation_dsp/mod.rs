use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const DEG_TO_RAD: f64 = PI / 180.0;
const RAD_TO_DEG: f64 = 180.0 / PI;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const SQRT_3: f64 = 1.732_050_807_568_877_2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_SMOOTHING_MS: f64 = 10_000.0;
const DENORMAL_FLUSH_F64: f64 = 1.0e-30;
const DENORMAL_FLUSH_F32: f32 = 1.0e-20;
const DEFAULT_ORTHO_TOLERANCE: f64 = 1.0e-9;
const ANGLE_SNAP_EPSILON_RAD: f64 = 1.0e-12;
const NORM_EPSILON: f64 = 1.0e-15;
const HOA_FOA_CHANNELS: usize = 4;
const HOA_SOA_CHANNELS: usize = 9;
const ORDER1_DIM: usize = 3;
const ORDER2_DIM: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbisonicOrder {
    First,
    Second,
}

impl AmbisonicOrder {
    pub const fn order(self) -> usize {
        match self {
            Self::First => 1,
            Self::Second => 2,
        }
    }

    pub const fn channel_count(self) -> usize {
        match self {
            Self::First => HOA_FOA_CHANNELS,
            Self::Second => HOA_SOA_CHANNELS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl Default for EulerAnglesDeg {
    fn default() -> Self {
        Self::zero()
    }
}

impl EulerAnglesDeg {
    pub const fn zero() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }
    }

    pub const fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Self {
        Self {
            yaw_deg,
            pitch_deg,
            roll_deg,
        }
    }

    pub fn is_finite(self) -> bool {
        self.yaw_deg.is_finite() && self.pitch_deg.is_finite() && self.roll_deg.is_finite()
    }

    pub fn to_rad(self) -> Result<EulerAnglesRad, RotationError> {
        if !self.is_finite() {
            return Err(RotationError::InvalidAngle);
        }
        Ok(EulerAnglesRad {
            yaw_rad: wrap_rad_pi(self.yaw_deg * DEG_TO_RAD),
            pitch_rad: wrap_rad_pi(self.pitch_deg * DEG_TO_RAD),
            roll_rad: wrap_rad_pi(self.roll_deg * DEG_TO_RAD),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesRad {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
}

impl Default for EulerAnglesRad {
    fn default() -> Self {
        Self::zero()
    }
}

impl EulerAnglesRad {
    pub const fn zero() -> Self {
        Self {
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
        }
    }

    pub const fn new(yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> Self {
        Self {
            yaw_rad,
            pitch_rad,
            roll_rad,
        }
    }

    pub fn is_finite(self) -> bool {
        self.yaw_rad.is_finite() && self.pitch_rad.is_finite() && self.roll_rad.is_finite()
    }

    pub fn wrapped(self) -> Result<Self, RotationError> {
        if !self.is_finite() {
            return Err(RotationError::InvalidAngle);
        }
        Ok(Self {
            yaw_rad: wrap_rad_pi(self.yaw_rad),
            pitch_rad: wrap_rad_pi(self.pitch_rad),
            roll_rad: wrap_rad_pi(self.roll_rad),
        })
    }

    pub fn to_deg(self) -> EulerAnglesDeg {
        EulerAnglesDeg {
            yaw_deg: flush_denormal_f64(self.yaw_rad * RAD_TO_DEG),
            pitch_deg: flush_denormal_f64(self.pitch_rad * RAD_TO_DEG),
            roll_deg: flush_denormal_f64(self.roll_rad * RAD_TO_DEG),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationError {
    InvalidSampleRate,
    InvalidSmoothingTime,
    InvalidAngle,
    InvalidTolerance,
    MatrixNotOrthogonal,
    MatrixDeterminantInvalid,
    ChannelCountMismatch,
    BufferLengthMismatch,
}

impl fmt::Display for RotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限正数且位于允许范围内",
            Self::InvalidSmoothingTime => "平滑时间无效：必须为有限非负数且不超过上限",
            Self::InvalidAngle => "旋转角度无效：存在非有限数值",
            Self::InvalidTolerance => "正交校验容差无效：必须为有限正数",
            Self::MatrixNotOrthogonal => "旋转矩阵正交性校验失败：无法保证声场能量守恒",
            Self::MatrixDeterminantInvalid => "旋转矩阵行列式校验失败：必须接近正一",
            Self::ChannelCountMismatch => "声道数量与目标阶数不匹配",
            Self::BufferLengthMismatch => "输入与输出缓冲长度不一致",
        };
        f.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoaRotationMatrix {
    pub order1: [[f64; ORDER1_DIM]; ORDER1_DIM],
    pub order2: [[f64; ORDER2_DIM]; ORDER2_DIM],
}

impl Default for HoaRotationMatrix {
    fn default() -> Self {
        Self::identity()
    }
}

impl HoaRotationMatrix {
    pub const fn identity() -> Self {
        Self {
            order1: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            order2: [
                [1.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn from_euler_deg(angles: EulerAnglesDeg) -> Result<Self, RotationError> {
        let rad = angles.to_rad()?;
        Self::from_euler_rad(rad)
    }

    pub fn from_euler_rad(angles: EulerAnglesRad) -> Result<Self, RotationError> {
        let wrapped = angles.wrapped()?;
        let (sy, cy) = sin_cos_f64(wrapped.yaw_rad);
        let (sp, cp) = sin_cos_f64(wrapped.pitch_rad);
        let (sr, cr) = sin_cos_f64(wrapped.roll_rad);

        let rxx = cy * cp;
        let rxy = cy * sp * sr - sy * cr;
        let rxz = cy * sp * cr + sy * sr;

        let ryx = sy * cp;
        let ryy = sy * sp * sr + cy * cr;
        let ryz = sy * sp * cr - cy * sr;

        let rzx = -sp;
        let rzy = cp * sr;
        let rzz = cp * cr;

        let order1 = [
            [
                flush_denormal_f64(ryy),
                flush_denormal_f64(ryz),
                flush_denormal_f64(ryx),
            ],
            [
                flush_denormal_f64(rzy),
                flush_denormal_f64(rzz),
                flush_denormal_f64(rzx),
            ],
            [
                flush_denormal_f64(rxy),
                flush_denormal_f64(rxz),
                flush_denormal_f64(rxx),
            ],
        ];
        let order2 = build_order2_matrix(&order1);
        Ok(Self { order1, order2 })
    }

    pub fn orthogonality_error_order1(&self) -> f64 {
        let mut max_err = 0.0_f64;
        let mut i = 0;
        while i < ORDER1_DIM {
            let mut j = 0;
            while j < ORDER1_DIM {
                let mut dot = 0.0_f64;
                let mut k = 0;
                while k < ORDER1_DIM {
                    dot += self.order1[k][i] * self.order1[k][j];
                    k += 1;
                }
                let expected = if i == j { 1.0 } else { 0.0 };
                let err = abs_f64(dot - expected);
                if !err.is_finite() {
                    return f64::INFINITY;
                }
                if err > max_err {
                    max_err = err;
                }
                j += 1;
            }
            i += 1;
        }
        max_err
    }

    pub fn orthogonality_error_order2(&self) -> f64 {
        let mut max_err = 0.0_f64;
        let mut i = 0;
        while i < ORDER2_DIM {
            let mut j = 0;
            while j < ORDER2_DIM {
                let mut dot = 0.0_f64;
                let mut k = 0;
                while k < ORDER2_DIM {
                    dot += self.order2[k][i] * self.order2[k][j];
                    k += 1;
                }
                let expected = if i == j { 1.0 } else { 0.0 };
                let err = abs_f64(dot - expected);
                if !err.is_finite() {
                    return f64::INFINITY;
                }
                if err > max_err {
                    max_err = err;
                }
                j += 1;
            }
            i += 1;
        }
        max_err
    }

    pub fn determinant_order1(&self) -> f64 {
        let m = &self.order1;
        let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        sanitize_f64(det)
    }

    pub fn verify_orthogonal(&self, tolerance: f64) -> Result<(), RotationError> {
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(RotationError::InvalidTolerance);
        }
        if self.orthogonality_error_order1() > tolerance
            || self.orthogonality_error_order2() > tolerance
        {
            return Err(RotationError::MatrixNotOrthogonal);
        }
        let det = self.determinant_order1();
        if !det.is_finite() || abs_f64(det - 1.0) > tolerance {
            return Err(RotationError::MatrixDeterminantInvalid);
        }
        Ok(())
    }

    pub fn verify_default_orthogonal(&self) -> Result<(), RotationError> {
        self.verify_orthogonal(DEFAULT_ORTHO_TOLERANCE)
    }

    pub fn apply_first_order_f64(&self, input: [f64; HOA_FOA_CHANNELS]) -> [f64; HOA_FOA_CHANNELS] {
        let w = sanitize_f64(input[0]);
        let src = [
            sanitize_f64(input[1]),
            sanitize_f64(input[2]),
            sanitize_f64(input[3]),
        ];
        let mut out = [0.0_f64; HOA_FOA_CHANNELS];
        out[0] = w;
        let mut r = 0;
        while r < ORDER1_DIM {
            let acc = self.order1[r][0] * src[0]
                + self.order1[r][1] * src[1]
                + self.order1[r][2] * src[2];
            out[1 + r] = sanitize_f64(acc);
            r += 1;
        }
        out
    }

    pub fn apply_second_order_f64(
        &self,
        input: [f64; HOA_SOA_CHANNELS],
    ) -> [f64; HOA_SOA_CHANNELS] {
        let w = sanitize_f64(input[0]);
        let src1 = [
            sanitize_f64(input[1]),
            sanitize_f64(input[2]),
            sanitize_f64(input[3]),
        ];
        let src2 = [
            sanitize_f64(input[4]),
            sanitize_f64(input[5]),
            sanitize_f64(input[6]),
            sanitize_f64(input[7]),
            sanitize_f64(input[8]),
        ];
        let mut out = [0.0_f64; HOA_SOA_CHANNELS];
        out[0] = w;
        let mut r1 = 0;
        while r1 < ORDER1_DIM {
            let acc = self.order1[r1][0] * src1[0]
                + self.order1[r1][1] * src1[1]
                + self.order1[r1][2] * src1[2];
            out[1 + r1] = sanitize_f64(acc);
            r1 += 1;
        }
        let mut r2 = 0;
        while r2 < ORDER2_DIM {
            let acc = self.order2[r2][0] * src2[0]
                + self.order2[r2][1] * src2[1]
                + self.order2[r2][2] * src2[2]
                + self.order2[r2][3] * src2[3]
                + self.order2[r2][4] * src2[4];
            out[4 + r2] = sanitize_f64(acc);
            r2 += 1;
        }
        out
    }

    pub fn apply_first_order(&self, input: [f32; HOA_FOA_CHANNELS]) -> [f32; HOA_FOA_CHANNELS] {
        let out64 = self.apply_first_order_f64([
            f64::from(input[0]),
            f64::from(input[1]),
            f64::from(input[2]),
            f64::from(input[3]),
        ]);
        [
            sanitize_f32(out64[0] as f32),
            sanitize_f32(out64[1] as f32),
            sanitize_f32(out64[2] as f32),
            sanitize_f32(out64[3] as f32),
        ]
    }

    pub fn apply_second_order(&self, input: [f32; HOA_SOA_CHANNELS]) -> [f32; HOA_SOA_CHANNELS] {
        let out64 = self.apply_second_order_f64([
            f64::from(input[0]),
            f64::from(input[1]),
            f64::from(input[2]),
            f64::from(input[3]),
            f64::from(input[4]),
            f64::from(input[5]),
            f64::from(input[6]),
            f64::from(input[7]),
            f64::from(input[8]),
        ]);
        [
            sanitize_f32(out64[0] as f32),
            sanitize_f32(out64[1] as f32),
            sanitize_f32(out64[2] as f32),
            sanitize_f32(out64[3] as f32),
            sanitize_f32(out64[4] as f32),
            sanitize_f32(out64[5] as f32),
            sanitize_f32(out64[6] as f32),
            sanitize_f32(out64[7] as f32),
            sanitize_f32(out64[8] as f32),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoaRotator {
    order: AmbisonicOrder,
    sample_rate_hz: f64,
    smoothing_ms: f64,
    coeff: f64,
    current_rad: EulerAnglesRad,
    target_rad: EulerAnglesRad,
    matrix: HoaRotationMatrix,
    dirty: bool,
}

impl HoaRotator {
    pub fn new(
        order: AmbisonicOrder,
        sample_rate_hz: f64,
        smoothing_ms: f64,
    ) -> Result<Self, RotationError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(RotationError::InvalidSampleRate);
        }
        let coeff = compute_smoothing_coeff(sample_rate_hz, smoothing_ms)?;
        Ok(Self {
            order,
            sample_rate_hz,
            smoothing_ms,
            coeff,
            current_rad: EulerAnglesRad::zero(),
            target_rad: EulerAnglesRad::zero(),
            matrix: HoaRotationMatrix::identity(),
            dirty: false,
        })
    }

    pub const fn order(&self) -> AmbisonicOrder {
        self.order
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn smoothing_ms(&self) -> f64 {
        self.smoothing_ms
    }

    pub fn current_angles_rad(&self) -> EulerAnglesRad {
        self.current_rad
    }

    pub fn current_angles_deg(&self) -> EulerAnglesDeg {
        self.current_rad.to_deg()
    }

    pub fn target_angles_deg(&self) -> EulerAnglesDeg {
        self.target_rad.to_deg()
    }

    pub fn current_matrix(&self) -> HoaRotationMatrix {
        self.matrix
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), RotationError> {
        self.coeff = compute_smoothing_coeff(self.sample_rate_hz, smoothing_ms)?;
        self.smoothing_ms = smoothing_ms;
        Ok(())
    }

    pub fn set_target_rad(&mut self, angles: EulerAnglesRad) -> Result<(), RotationError> {
        let wrapped = angles.wrapped()?;
        self.target_rad = wrapped;
        self.dirty = true;
        Ok(())
    }

    pub fn set_target_deg(&mut self, angles: EulerAnglesDeg) -> Result<(), RotationError> {
        let rad = angles.to_rad()?;
        self.set_target_rad(rad)
    }

    pub fn snap_to_target(&mut self) {
        self.current_rad = self.target_rad;
        if let Ok(mat) = HoaRotationMatrix::from_euler_rad(self.current_rad) {
            self.matrix = mat;
        }
        self.dirty = false;
    }

    pub fn reset(&mut self) {
        self.current_rad = EulerAnglesRad::zero();
        self.target_rad = EulerAnglesRad::zero();
        self.matrix = HoaRotationMatrix::identity();
        self.dirty = false;
    }

    fn advance_smoothing(&mut self) {
        if !self.dirty {
            return;
        }
        let dy = wrap_rad_pi(self.target_rad.yaw_rad - self.current_rad.yaw_rad);
        let dp = wrap_rad_pi(self.target_rad.pitch_rad - self.current_rad.pitch_rad);
        let dr = wrap_rad_pi(self.target_rad.roll_rad - self.current_rad.roll_rad);

        if self.coeff >= 1.0
            || (abs_f64(dy) <= ANGLE_SNAP_EPSILON_RAD
                && abs_f64(dp) <= ANGLE_SNAP_EPSILON_RAD
                && abs_f64(dr) <= ANGLE_SNAP_EPSILON_RAD)
        {
            self.current_rad = self.target_rad;
            self.dirty = false;
        } else {
            self.current_rad = EulerAnglesRad {
                yaw_rad: wrap_rad_pi(self.current_rad.yaw_rad + self.coeff * dy),
                pitch_rad: wrap_rad_pi(self.current_rad.pitch_rad + self.coeff * dp),
                roll_rad: wrap_rad_pi(self.current_rad.roll_rad + self.coeff * dr),
            };
        }

        if let Ok(mat) = HoaRotationMatrix::from_euler_rad(self.current_rad) {
            self.matrix = mat;
        }
    }

    pub fn process_frame_foa(&mut self, input: [f32; HOA_FOA_CHANNELS]) -> [f32; HOA_FOA_CHANNELS] {
        self.advance_smoothing();
        self.matrix.apply_first_order(input)
    }

    pub fn process_frame_soa(&mut self, input: [f32; HOA_SOA_CHANNELS]) -> [f32; HOA_SOA_CHANNELS] {
        self.advance_smoothing();
        self.matrix.apply_second_order(input)
    }

    pub fn process_block_foa(
        &mut self,
        input: &[[f32; HOA_FOA_CHANNELS]],
        output: &mut [[f32; HOA_FOA_CHANNELS]],
    ) -> Result<(), RotationError> {
        if input.len() != output.len() {
            return Err(RotationError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_frame_foa(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_soa(
        &mut self,
        input: &[[f32; HOA_SOA_CHANNELS]],
        output: &mut [[f32; HOA_SOA_CHANNELS]],
    ) -> Result<(), RotationError> {
        if input.len() != output.len() {
            return Err(RotationError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_frame_soa(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_planar_in_place(
        &mut self,
        channels: &mut [&mut [f32]],
    ) -> Result<(), RotationError> {
        let expected = self.order.channel_count();
        if channels.len() != expected {
            return Err(RotationError::ChannelCountMismatch);
        }
        let frames = channels[0].len();
        let mut ch = 1;
        while ch < expected {
            if channels[ch].len() != frames {
                return Err(RotationError::BufferLengthMismatch);
            }
            ch += 1;
        }

        let mut frame = 0;
        while frame < frames {
            match self.order {
                AmbisonicOrder::First => {
                    let out = self.process_frame_foa([
                        channels[0][frame],
                        channels[1][frame],
                        channels[2][frame],
                        channels[3][frame],
                    ]);
                    channels[0][frame] = out[0];
                    channels[1][frame] = out[1];
                    channels[2][frame] = out[2];
                    channels[3][frame] = out[3];
                }
                AmbisonicOrder::Second => {
                    let out = self.process_frame_soa([
                        channels[0][frame],
                        channels[1][frame],
                        channels[2][frame],
                        channels[3][frame],
                        channels[4][frame],
                        channels[5][frame],
                        channels[6][frame],
                        channels[7][frame],
                        channels[8][frame],
                    ]);
                    let mut c = 0;
                    while c < HOA_SOA_CHANNELS {
                        channels[c][frame] = out[c];
                        c += 1;
                    }
                }
            }
            frame += 1;
        }
        Ok(())
    }
}

pub fn encode_sn3d_first_order(azimuth_deg: f64, elevation_deg: f64) -> [f64; HOA_FOA_CHANNELS] {
    let unit = spherical_to_unit_vec(azimuth_deg, elevation_deg);
    [
        1.0,
        sanitize_f64(unit[1]),
        sanitize_f64(unit[2]),
        sanitize_f64(unit[0]),
    ]
}

pub fn encode_sn3d_second_order(azimuth_deg: f64, elevation_deg: f64) -> [f64; HOA_SOA_CHANNELS] {
    let unit = spherical_to_unit_vec(azimuth_deg, elevation_deg);
    let x = unit[0];
    let y = unit[1];
    let z = unit[2];
    [
        1.0,
        sanitize_f64(y),
        sanitize_f64(z),
        sanitize_f64(x),
        sanitize_f64(SQRT_3 * x * y),
        sanitize_f64(SQRT_3 * y * z),
        sanitize_f64(0.5 * (3.0 * z * z - 1.0)),
        sanitize_f64(SQRT_3 * x * z),
        sanitize_f64(0.5 * SQRT_3 * (x * x - y * y)),
    ]
}

fn spherical_to_unit_vec(azimuth_deg: f64, elevation_deg: f64) -> [f64; 3] {
    let az = if azimuth_deg.is_finite() {
        wrap_rad_pi(azimuth_deg * DEG_TO_RAD)
    } else {
        0.0
    };
    let el = if elevation_deg.is_finite() {
        elevation_deg.clamp(-90.0, 90.0) * DEG_TO_RAD
    } else {
        0.0
    };
    let (sin_az, cos_az) = sin_cos_f64(az);
    let (sin_el, cos_el) = sin_cos_f64(el);
    let x = cos_el * cos_az;
    let y = cos_el * sin_az;
    let z = sin_el;
    let norm = sqrt_f64(x * x + y * y + z * z);
    if norm > NORM_EPSILON {
        let inv = 1.0 / norm;
        [x * inv, y * inv, z * inv]
    } else {
        [1.0, 0.0, 0.0]
    }
}

fn r1_at(r1: &[[f64; ORDER1_DIM]; ORDER1_DIM], m: i32, n: i32) -> f64 {
    r1[(m + 1) as usize][(n + 1) as usize]
}

fn p_order2(r1: &[[f64; ORDER1_DIM]; ORDER1_DIM], i: i32, a: i32, b: i32) -> f64 {
    if b == 2 {
        r1_at(r1, i, 1) * r1_at(r1, a, 1) - r1_at(r1, i, -1) * r1_at(r1, a, -1)
    } else if b == -2 {
        r1_at(r1, i, 1) * r1_at(r1, a, -1) + r1_at(r1, i, -1) * r1_at(r1, a, 1)
    } else {
        r1_at(r1, i, 0) * r1_at(r1, a, b)
    }
}

fn build_order2_matrix(r1: &[[f64; ORDER1_DIM]; ORDER1_DIM]) -> [[f64; ORDER2_DIM]; ORDER2_DIM] {
    let mut m2 = [[0.0_f64; ORDER2_DIM]; ORDER2_DIM];
    let mut m = -2_i32;
    while m <= 2 {
        let abs_m = if m < 0 { -m } else { m };
        let d = if m == 0 { 1.0 } else { 0.0 };
        let mut n = -2_i32;
        while n <= 2 {
            let denom = if n == 2 || n == -2 {
                12.0
            } else {
                (4 - n * n) as f64
            };
            let u_coeff = sqrt_f64(((4 - m * m) as f64) / denom);
            let v_coeff = 0.5
                * sqrt_f64((1.0 + d) * ((2 + abs_m - 1) * (2 + abs_m)) as f64 / denom)
                * (1.0 - 2.0 * d);
            let u_val = if u_coeff != 0.0 {
                p_order2(r1, 0, m, n)
            } else {
                0.0
            };
            let v_val = match m {
                0 => p_order2(r1, 1, 1, n) + p_order2(r1, -1, -1, n),
                1 => SQRT_2 * p_order2(r1, 1, 0, n),
                2 => p_order2(r1, 1, 1, n) - p_order2(r1, -1, -1, n),
                -1 => SQRT_2 * p_order2(r1, -1, 0, n),
                _ => p_order2(r1, 1, -1, n) + p_order2(r1, -1, 1, n),
            };
            let entry = u_coeff * u_val + v_coeff * v_val;
            m2[(m + 2) as usize][(n + 2) as usize] = sanitize_f64(entry);
            n += 1;
        }
        m += 1;
    }
    m2
}

fn compute_smoothing_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> Result<f64, RotationError> {
    if !smoothing_ms.is_finite() || smoothing_ms < 0.0 || smoothing_ms > MAX_SMOOTHING_MS {
        return Err(RotationError::InvalidSmoothingTime);
    }
    if smoothing_ms == 0.0 {
        return Ok(1.0);
    }
    let tau_samples = sample_rate_hz * smoothing_ms * 0.001;
    if tau_samples <= 0.0 || !tau_samples.is_finite() {
        return Ok(1.0);
    }
    let alpha = 1.0 - exp_neg_f64(1.0 / tau_samples);
    Ok(alpha.clamp(0.0, 1.0))
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal_f64(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLUSH_F64 {
        0.0
    } else {
        x
    }
}

fn sanitize_f64(x: f64) -> f64 {
    if x.is_finite() {
        flush_denormal_f64(x)
    } else {
        0.0
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() {
        let abs_x = if x < 0.0 { -x } else { x };
        if abs_x < DENORMAL_FLUSH_F32 || x.is_subnormal() {
            0.0
        } else {
            x
        }
    } else {
        0.0
    }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn wrap_rad_pi(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let shifted = (angle + PI) / TAU;
    let k = floor_f64(shifted);
    let wrapped = angle - k * TAU;
    if wrapped > PI {
        wrapped - TAU
    } else if wrapped < -PI {
        wrapped + TAU
    } else {
        wrapped
    }
}

fn sin_poly_reduced(x: f64) -> f64 {
    let x2 = x * x;
    let mut acc = 1.0 / 1_307_674_368_000.0;
    acc = acc * x2 - 1.0 / 6_227_020_800.0;
    acc = acc * x2 + 1.0 / 39_916_800.0;
    acc = acc * x2 - 1.0 / 362_880.0;
    acc = acc * x2 + 1.0 / 5_040.0;
    acc = acc * x2 - 1.0 / 120.0;
    acc = acc * x2 + 1.0 / 6.0;
    x * (1.0 - x2 * acc)
}

fn cos_poly_reduced(x: f64) -> f64 {
    let x2 = x * x;
    let mut acc = 1.0 / 87_178_291_200.0;
    acc = acc * x2 - 1.0 / 479_001_600.0;
    acc = acc * x2 + 1.0 / 3_628_800.0;
    acc = acc * x2 - 1.0 / 40_320.0;
    acc = acc * x2 + 1.0 / 720.0;
    acc = acc * x2 - 1.0 / 24.0;
    acc = acc * x2 + 0.5;
    1.0 - x2 * acc
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let r = wrap_rad_pi(angle);
    let q_f = floor_f64((r + FRAC_PI_4) / FRAC_PI_2);
    let q = q_f as i64;
    let u = r - q_f * FRAC_PI_2;
    let s = sin_poly_reduced(u);
    let c = cos_poly_reduced(u);
    match q & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1));
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_neg_f64(x: f64) -> f64 {
    if !x.is_finite() || x >= 700.0 {
        return 0.0;
    }
    if x <= 0.0 {
        return 1.0;
    }
    let kf = floor_f64(x / LN_2 + 0.5);
    let k = kf as i64;
    let r = x - kf * LN_2;
    let neg_r = -r;
    let mut poly = 1.0_f64;
    let mut term = 1.0_f64;
    let mut n = 1;
    while n <= 12 {
        term *= neg_r / (n as f64);
        poly += term;
        n += 1;
    }
    let exp_bits = (1023_i64 - k) as u64;
    let scale = f64::from_bits(exp_bits << 52);
    poly * scale
}

#[cfg(test)]
mod tests;
