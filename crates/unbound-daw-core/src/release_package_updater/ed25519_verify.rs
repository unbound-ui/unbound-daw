use crate::release_package_updater::error::UpdaterError;
use crate::release_package_updater::manifest::{
    ReleaseBundleManifest, TrustedKeyRing, canonical_manifest_signing_bytes,
    validate_manifest_structure,
};

const SHA512_K: [u64; 80] = [
    0x428a2f98d728ae22,
    0x7137449123ef65cd,
    0xb5c0fbcfec4d3b2f,
    0xe9b5dba58189dbbc,
    0x3956c25bf348b538,
    0x59f111f1b605d019,
    0x923f82a4af194f9b,
    0xab1c5ed5da6d8118,
    0xd807aa98a3030242,
    0x12835b0145706fbe,
    0x243185be4ee4b28c,
    0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f,
    0x80deb1fe3b1696b1,
    0x9bdc06a725c71235,
    0xc19bf174cf692694,
    0xe49b69c19ef14ad2,
    0xefbe4786384f25e3,
    0x0fc19dc68b8cd5b5,
    0x240ca1cc77ac9c65,
    0x2de92c6f592b0275,
    0x4a7484aa6ea6e483,
    0x5cb0a9dcbd41fbd4,
    0x76f988da831153b5,
    0x983e5152ee66dfab,
    0xa831c66d2db43210,
    0xb00327c898fb213f,
    0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2,
    0xd5a79147930aa725,
    0x06ca6351e003826f,
    0x142929670a0e6e70,
    0x27b70a8546d22ffc,
    0x2e1b21385c26c926,
    0x4d2c6dfc5ac42aed,
    0x53380d139d95b3df,
    0x650a73548baf63de,
    0x766a0abb3c77b2a8,
    0x81c2c92e47edaee6,
    0x92722c851482353b,
    0xa2bfe8a14cf10364,
    0xa81a664bbc423001,
    0xc24b8b70d0f89791,
    0xc76c51a30654be30,
    0xd192e819d6ef5218,
    0xd69906245565a910,
    0xf40e35855771202a,
    0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8,
    0x1e376c085141ab53,
    0x2748774cdf8eeb99,
    0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63,
    0x4ed8aa4ae3418acb,
    0x5b9cca4f7763e373,
    0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc,
    0x78a5636f43172f60,
    0x84c87814a1f0ab72,
    0x8cc702081a6439ec,
    0x90befffa23631e28,
    0xa4506cebde82bde9,
    0xbef9a3f7b2c67915,
    0xc67178f2e372532b,
    0xca273eceea26619c,
    0xd186b8c721c0c207,
    0xeada7dd6cde0eb1e,
    0xf57d4f7fee6ed178,
    0x06f067aa72176fba,
    0x0a637dc5a2c898a6,
    0x113f9804bef90dae,
    0x1b710b35131c471b,
    0x28db77f523047d84,
    0x32caab7b40c72493,
    0x3c9ebe0a15c9bebc,
    0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6,
    0x597f299cfc657e2a,
    0x5fcb6fab3ad6faec,
    0x6c44198c4a475817,
];

pub fn sha512(data: &[u8]) -> [u8; 64] {
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908,
        0xbb67ae8584caa73b,
        0x3c6ef372fe94f82b,
        0xa54ff53a5f1d36f1,
        0x510e527fade682d1,
        0x9b05688c2b3e6c1f,
        0x1f83d9abfb41bd6b,
        0x5be0cd19137e2179,
    ];

    let bit_len = (data.len() as u128) * 8;
    let mut padded = Vec::with_capacity((data.len() + 17).div_ceil(128) * 128);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 128) != 112 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0_u64; 80];
    for chunk in padded.as_chunks::<128>().0 {
        for (i, slot) in w.iter_mut().enumerate().take(16) {
            let offset = i * 8;
            let bytes = [
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
                chunk[offset + 4],
                chunk[offset + 5],
                chunk[offset + 6],
                chunk[offset + 7],
            ];
            *slot = u64::from_be_bytes(bytes);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA512_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0_u8; 64];
    for i in 0..8 {
        out[i * 8..(i + 1) * 8].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

const MASK_51: u64 = (1_u64 << 51) - 1;

#[derive(Clone, Copy, Debug)]
struct Fe([u64; 5]);

impl Fe {
    const ZERO: Self = Self([0, 0, 0, 0, 0]);
    const ONE: Self = Self([1, 0, 0, 0, 0]);

    const D: Self = Self([
        929955233495203,
        466365720129213,
        1662059464998953,
        2033849074728123,
        1442794654840575,
    ]);

    const D2: Self = Self([
        1859910466990425,
        932731440258426,
        1072319116312658,
        1815898335770999,
        633789495995903,
    ]);

    const SQRT_M1: Self = Self([
        1718705420411056,
        234908883556509,
        2233514472574048,
        2117202627021982,
        765476049583133,
    ]);

    fn from_bytes(bytes: &[u8; 32]) -> Self {
        let load = |idx: usize| -> u64 {
            let b = [
                bytes[idx],
                bytes[idx + 1],
                bytes[idx + 2],
                bytes[idx + 3],
                bytes[idx + 4],
                bytes[idx + 5],
                bytes[idx + 6],
                bytes[idx + 7],
            ];
            u64::from_le_bytes(b)
        };
        let h0 = load(0) & MASK_51;
        let h1 = (load(6) >> 3) & MASK_51;
        let h2 = (load(12) >> 6) & MASK_51;
        let h3 = (load(19) >> 1) & MASK_51;
        let h4 = (load(24) >> 12) & MASK_51;
        Self([h0, h1, h2, h3, h4])
    }

    fn from_bytes_canonical(bytes: &[u8; 32]) -> Option<Self> {
        const P_BYTES: [u8; 32] = [
            0xed, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0x7f,
        ];
        if (bytes[31] & 0x80) != 0 {
            return None;
        }
        let mut is_less = false;
        for i in (0..32).rev() {
            if bytes[i] < P_BYTES[i] {
                is_less = true;
                break;
            }
            if bytes[i] > P_BYTES[i] {
                return None;
            }
        }
        if !is_less {
            return None;
        }
        Some(Self::from_bytes(bytes))
    }

    fn to_bytes(self) -> [u8; 32] {
        let mut h0 = self.0[0];
        let mut h1 = self.0[1];
        let mut h2 = self.0[2];
        let mut h3 = self.0[3];
        let mut h4 = self.0[4];

        let mut c = h1 >> 51;
        h1 &= MASK_51;
        h2 += c;
        c = h2 >> 51;
        h2 &= MASK_51;
        h3 += c;
        c = h3 >> 51;
        h3 &= MASK_51;
        h4 += c;
        c = h4 >> 51;
        h4 &= MASK_51;
        h0 += c * 19;
        c = h0 >> 51;
        h0 &= MASK_51;
        h1 += c;

        let mut q = (h0 + 19) >> 51;
        q = (h1 + q) >> 51;
        q = (h2 + q) >> 51;
        q = (h3 + q) >> 51;
        q = (h4 + q) >> 51;

        h0 += 19 * q;
        c = h0 >> 51;
        h0 &= MASK_51;
        h1 += c;
        c = h1 >> 51;
        h1 &= MASK_51;
        h2 += c;
        c = h2 >> 51;
        h2 &= MASK_51;
        h3 += c;
        c = h3 >> 51;
        h3 &= MASK_51;
        h4 += c;
        h4 &= MASK_51;

        let l0 = h0 | (h1 << 51);
        let l1 = (h1 >> 13) | (h2 << 38);
        let l2 = (h2 >> 26) | (h3 << 25);
        let l3 = (h3 >> 39) | (h4 << 12);

        let mut out = [0_u8; 32];
        out[0..8].copy_from_slice(&l0.to_le_bytes());
        out[8..16].copy_from_slice(&l1.to_le_bytes());
        out[16..24].copy_from_slice(&l2.to_le_bytes());
        out[24..32].copy_from_slice(&l3.to_le_bytes());
        out
    }

    fn reduce(mut t: [u128; 5]) -> Self {
        let m = u128::from(MASK_51);
        for _ in 0..2 {
            let c0 = t[0] >> 51;
            t[0] &= m;
            t[1] += c0;
            let c1 = t[1] >> 51;
            t[1] &= m;
            t[2] += c1;
            let c2 = t[2] >> 51;
            t[2] &= m;
            t[3] += c2;
            let c3 = t[3] >> 51;
            t[3] &= m;
            t[4] += c3;
            let c4 = t[4] >> 51;
            t[4] &= m;
            t[0] += c4 * 19;
        }
        Self([
            t[0] as u64,
            t[1] as u64,
            t[2] as u64,
            t[3] as u64,
            t[4] as u64,
        ])
    }

    fn add(self, rhs: Self) -> Self {
        Self::reduce([
            u128::from(self.0[0]) + u128::from(rhs.0[0]),
            u128::from(self.0[1]) + u128::from(rhs.0[1]),
            u128::from(self.0[2]) + u128::from(rhs.0[2]),
            u128::from(self.0[3]) + u128::from(rhs.0[3]),
            u128::from(self.0[4]) + u128::from(rhs.0[4]),
        ])
    }

    fn sub(self, rhs: Self) -> Self {
        const P2: [u64; 5] = [
            0x000f_ffff_ffff_ffda,
            0x000f_ffff_ffff_fffe,
            0x000f_ffff_ffff_fffe,
            0x000f_ffff_ffff_fffe,
            0x000f_ffff_ffff_fffe,
        ];
        Self::reduce([
            u128::from(self.0[0]) + u128::from(P2[0]) - u128::from(rhs.0[0]),
            u128::from(self.0[1]) + u128::from(P2[1]) - u128::from(rhs.0[1]),
            u128::from(self.0[2]) + u128::from(P2[2]) - u128::from(rhs.0[2]),
            u128::from(self.0[3]) + u128::from(P2[3]) - u128::from(rhs.0[3]),
            u128::from(self.0[4]) + u128::from(P2[4]) - u128::from(rhs.0[4]),
        ])
    }

    fn neg(self) -> Self {
        Self::ZERO.sub(self)
    }

    fn mul(self, rhs: Self) -> Self {
        let a = self.0.map(u128::from);
        let b = rhs.0.map(u128::from);
        let b19_1 = b[1] * 19;
        let b19_2 = b[2] * 19;
        let b19_3 = b[3] * 19;
        let b19_4 = b[4] * 19;

        let t0 = a[0] * b[0] + a[1] * b19_4 + a[2] * b19_3 + a[3] * b19_2 + a[4] * b19_1;
        let t1 = a[0] * b[1] + a[1] * b[0] + a[2] * b19_4 + a[3] * b19_3 + a[4] * b19_2;
        let t2 = a[0] * b[2] + a[1] * b[1] + a[2] * b[0] + a[3] * b19_4 + a[4] * b19_3;
        let t3 = a[0] * b[3] + a[1] * b[2] + a[2] * b[1] + a[3] * b[0] + a[4] * b19_4;
        let t4 = a[0] * b[4] + a[1] * b[3] + a[2] * b[2] + a[3] * b[1] + a[4] * b[0];

        Self::reduce([t0, t1, t2, t3, t4])
    }

    fn sq(self) -> Self {
        self.mul(self)
    }

    fn pow22523(self) -> Self {
        let z2 = self.sq();
        let z9 = z2.sq().sq().mul(self);
        let z11 = z9.mul(z2);
        let t0 = z11.sq().mul(z9);
        let z2_10_0 = pow2k(t0, 5).mul(t0);
        let z2_20_0 = pow2k(z2_10_0, 10).mul(z2_10_0);
        let z2_40_0 = pow2k(z2_20_0, 20).mul(z2_20_0);
        let z2_50_0 = pow2k(z2_40_0, 10).mul(z2_10_0);
        let z2_100_0 = pow2k(z2_50_0, 50).mul(z2_50_0);
        let z2_200_0 = pow2k(z2_100_0, 100).mul(z2_100_0);
        let z2_250_0 = pow2k(z2_200_0, 50).mul(z2_50_0);
        pow2k(z2_250_0, 2).mul(self)
    }

    fn eq_bytes(self, rhs: Self) -> bool {
        self.to_bytes() == rhs.to_bytes()
    }

    fn is_negative(self) -> bool {
        (self.to_bytes()[0] & 1) == 1
    }
}

#[derive(Clone, Copy, Debug)]
struct ExtPoint {
    x: Fe,
    y: Fe,
    z: Fe,
    t: Fe,
}

impl ExtPoint {
    const IDENTITY: Self = Self {
        x: Fe::ZERO,
        y: Fe::ONE,
        z: Fe::ONE,
        t: Fe::ZERO,
    };

    fn from_bytes(bytes: &[u8; 32]) -> Option<Self> {
        let sign = (bytes[31] >> 7) == 1;
        let mut y_bytes = *bytes;
        y_bytes[31] &= 0x7f;
        let y = Fe::from_bytes_canonical(&y_bytes)?;
        let y2 = y.sq();
        let u = y2.sub(Fe::ONE);
        let v = y2.mul(Fe::D).add(Fe::ONE);
        let v3 = v.sq().mul(v);
        let uv3 = u.mul(v3);
        let uv7 = uv3.mul(v3).mul(v);
        let mut x = uv3.mul(uv7.pow22523());

        let vx2 = v.mul(x.sq());
        if vx2.eq_bytes(u) {
        } else if vx2.eq_bytes(u.neg()) {
            x = x.mul(Fe::SQRT_M1);
        } else {
            return None;
        }

        if x.eq_bytes(Fe::ZERO) && sign {
            return None;
        }
        if x.is_negative() != sign {
            x = x.neg();
        }
        let t = x.mul(y);
        Some(Self {
            x,
            y,
            z: Fe::ONE,
            t,
        })
    }

    fn to_bytes(self) -> [u8; 32] {
        let z_inv = fe_inv(self.z);
        let x = self.x.mul(z_inv);
        let y = self.y.mul(z_inv);
        let mut out = y.to_bytes();
        out[31] |= u8::from(x.is_negative()) << 7;
        out
    }

    fn double(self) -> Self {
        let a = self.x.sq();
        let b = self.y.sq();
        let c = self.z.sq().add(self.z.sq());
        let h = a.add(b);
        let e = h.sub(self.x.add(self.y).sq());
        let g = a.sub(b);
        let f = c.add(g);
        Self {
            x: e.mul(f),
            y: g.mul(h),
            z: f.mul(g),
            t: e.mul(h),
        }
    }

    fn add(self, rhs: Self) -> Self {
        let a = self.y.sub(self.x).mul(rhs.y.sub(rhs.x));
        let b = self.y.add(self.x).mul(rhs.y.add(rhs.x));
        let c = self.t.mul(Fe::D2).mul(rhs.t);
        let d = self.z.add(self.z).mul(rhs.z);
        let e = b.sub(a);
        let f = d.sub(c);
        let g = d.add(c);
        let h = b.add(a);
        Self {
            x: e.mul(f),
            y: g.mul(h),
            z: f.mul(g),
            t: e.mul(h),
        }
    }

    fn scalar_mul(self, scalar: &[u8; 32]) -> Self {
        let mut acc = Self::IDENTITY;
        for byte in scalar.iter().rev() {
            for bit in (0..8).rev() {
                acc = acc.double();
                if ((byte >> bit) & 1) == 1 {
                    acc = acc.add(self);
                }
            }
        }
        acc
    }
}

fn pow2k(mut x: Fe, k: usize) -> Fe {
    for _ in 0..k {
        x = x.sq();
    }
    x
}

fn fe_inv(z: Fe) -> Fe {
    let z2 = z.sq();
    let z9 = z2.sq().sq().mul(z);
    let z11 = z9.mul(z2);
    let t0 = z11.sq().mul(z9);
    let z2_10_0 = pow2k(t0, 5).mul(t0);
    let z2_20_0 = pow2k(z2_10_0, 10).mul(z2_10_0);
    let z2_40_0 = pow2k(z2_20_0, 20).mul(z2_20_0);
    let z2_50_0 = pow2k(z2_40_0, 10).mul(z2_10_0);
    let z2_100_0 = pow2k(z2_50_0, 50).mul(z2_50_0);
    let z2_200_0 = pow2k(z2_100_0, 100).mul(z2_100_0);
    let z2_250_0 = pow2k(z2_200_0, 50).mul(z2_50_0);
    pow2k(z2_250_0, 5).mul(z11)
}

fn basepoint() -> ExtPoint {
    const BASE_BYTES: [u8; 32] = [
        0x58, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
        0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
        0x66, 0x66,
    ];
    let y = Fe::from_bytes(&BASE_BYTES);
    ExtPoint::from_bytes(&BASE_BYTES).unwrap_or(ExtPoint {
        x: Fe::ZERO,
        y,
        z: Fe::ONE,
        t: Fe::ZERO,
    })
}

const ORDER_L: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10,
];

fn is_scalar_canonical(s: &[u8; 32]) -> bool {
    for i in (0..32).rev() {
        if s[i] < ORDER_L[i] {
            return true;
        }
        if s[i] > ORDER_L[i] {
            return false;
        }
    }
    false
}

fn sub_order_if_ge(buf: &mut [u8; 64], shift_bits: usize) {
    let shift_bytes = shift_bits / 8;
    let bit_offset = shift_bits % 8;
    let mut shifted = [0_u8; 64];
    let mut carry = 0_u16;
    for (i, &ord_byte) in ORDER_L.iter().enumerate() {
        let val = (u16::from(ord_byte) << bit_offset) | carry;
        let dst = i + shift_bytes;
        if dst < 64 {
            shifted[dst] = val as u8;
        }
        carry = val >> 8;
    }
    if carry != 0 && 32 + shift_bytes < 64 {
        shifted[32 + shift_bytes] = carry as u8;
    }

    let mut ge = true;
    for i in (0..64).rev() {
        if buf[i] > shifted[i] {
            break;
        }
        if buf[i] < shifted[i] {
            ge = false;
            break;
        }
    }
    if !ge {
        return;
    }
    let mut borrow = 0_i16;
    for i in 0..64 {
        let diff = i16::from(buf[i]) - i16::from(shifted[i]) - borrow;
        if diff < 0 {
            buf[i] = (diff + 256) as u8;
            borrow = 1;
        } else {
            buf[i] = diff as u8;
            borrow = 0;
        }
    }
}

fn reduce_scalar_mod_l(hash: &[u8; 64]) -> [u8; 32] {
    let mut buf = *hash;
    for shift in (0..=259).rev() {
        sub_order_if_ge(&mut buf, shift);
    }
    let mut out = [0_u8; 32];
    out.copy_from_slice(&buf[0..32]);
    out
}

pub fn verify_ed25519_signature(
    public_key: &[u8; 32],
    message: &[u8],
    signature: &[u8; 64],
) -> bool {
    let mut r_bytes = [0_u8; 32];
    let mut s_bytes = [0_u8; 32];
    r_bytes.copy_from_slice(&signature[0..32]);
    s_bytes.copy_from_slice(&signature[32..64]);

    if !is_scalar_canonical(&s_bytes) {
        return false;
    }

    let Some(a_point) = ExtPoint::from_bytes(public_key) else {
        return false;
    };
    let Some(r_point) = ExtPoint::from_bytes(&r_bytes) else {
        return false;
    };

    let mut hash_input = Vec::with_capacity(64 + message.len());
    hash_input.extend_from_slice(&r_bytes);
    hash_input.extend_from_slice(public_key);
    hash_input.extend_from_slice(message);
    let k_scalar = reduce_scalar_mod_l(&sha512(&hash_input));

    let sb = basepoint().scalar_mul(&s_bytes);
    let r_plus_ka = r_point.add(a_point.scalar_mul(&k_scalar));
    sb.to_bytes() == r_plus_ka.to_bytes()
}

pub fn decode_signature_hex(signature_hex: &str) -> Result<[u8; 64], UpdaterError> {
    if signature_hex.len() != 128 {
        return Err(UpdaterError::InvalidSignatureFormat {
            reason: format!(
                "签名长度必须为 128 个十六进制字符，实际为 {}",
                signature_hex.len()
            ),
        });
    }
    let mut out = [0_u8; 64];
    let bytes = signature_hex.as_bytes();
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = decode_hex_nibble(bytes[i * 2]).ok_or_else(|| {
            UpdaterError::InvalidSignatureFormat {
                reason: "签名包含非法十六进制字符".to_owned(),
            }
        })?;
        let lo = decode_hex_nibble(bytes[i * 2 + 1]).ok_or_else(|| {
            UpdaterError::InvalidSignatureFormat {
                reason: "签名包含非法十六进制字符".to_owned(),
            }
        })?;
        *slot = (hi << 4) | lo;
    }
    Ok(out)
}

fn decode_hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn verify_manifest_signature(
    manifest: &ReleaseBundleManifest,
    ring: &TrustedKeyRing,
    now_epoch_secs: u64,
) -> Result<(), UpdaterError> {
    validate_manifest_structure(manifest)?;

    if ring.revoked_key_ids.contains(&manifest.key_id) {
        return Err(UpdaterError::RevokedKeyId {
            key_id: manifest.key_id.clone(),
        });
    }

    let public_key =
        ring.active_keys
            .get(&manifest.key_id)
            .ok_or_else(|| UpdaterError::UnknownKeyId {
                key_id: manifest.key_id.clone(),
            })?;

    if manifest.published_epoch_secs > now_epoch_secs {
        return Err(UpdaterError::ManifestFromFuture {
            published_epoch_secs: manifest.published_epoch_secs,
            now_epoch_secs,
        });
    }

    let signature = decode_signature_hex(&manifest.signature_hex)?;
    let signing_bytes = canonical_manifest_signing_bytes(manifest)?;
    if !verify_ed25519_signature(public_key, &signing_bytes, &signature) {
        return Err(UpdaterError::SignatureVerificationFailed);
    }

    Ok(())
}
