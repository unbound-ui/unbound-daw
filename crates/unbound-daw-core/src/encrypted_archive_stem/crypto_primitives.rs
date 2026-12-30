use crate::encrypted_archive_stem::container::ArchiveCryptoError;

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_H0;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    let mut offset = 0;
    while offset < padded.len() {
        let block = &padded[offset..offset + 64];
        for i in 0..16 {
            let b0 = u32::from(block[i * 4]);
            let b1 = u32::from(block[i * 4 + 1]);
            let b2 = u32::from(block[i * 4 + 2]);
            let b3 = u32::from(block[i * 4 + 3]);
            w[i] = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
        offset += 64;
    }

    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        let bytes = word.to_be_bytes();
        out[i * 4..i * 4 + 4].copy_from_slice(&bytes);
    }
    out
}

pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut inner = Vec::with_capacity(64 + data.len());
    let mut outer = [0u8; 64 + 32];
    for i in 0..64 {
        inner.push(key_block[i] ^ 0x36);
        outer[i] = key_block[i] ^ 0x5c;
    }
    inner.extend_from_slice(data);
    let inner_hash = sha256(&inner);
    outer[64..96].copy_from_slice(&inner_hash);
    sha256(&outer)
}

pub fn hkdf_extract(salt: &[u8], ikm: &[u8]) -> [u8; 32] {
    if salt.is_empty() {
        hmac_sha256(&[0u8; 32], ikm)
    } else {
        hmac_sha256(salt, ikm)
    }
}

pub fn hkdf_expand(
    prk: &[u8; 32],
    info: &[u8],
    okm_len: usize,
) -> Result<Vec<u8>, ArchiveCryptoError> {
    if okm_len > 255 * 32 {
        return Err(ArchiveCryptoError::TruncatedContainer);
    }
    let blocks = okm_len.div_ceil(32);
    let mut okm = Vec::with_capacity(okm_len);
    let mut prev: Vec<u8> = Vec::new();
    let mut counter: u8 = 1;
    for _ in 0..blocks {
        let mut msg = Vec::with_capacity(prev.len() + info.len() + 1);
        msg.extend_from_slice(&prev);
        msg.extend_from_slice(info);
        msg.push(counter);
        let t = hmac_sha256(prk, &msg);
        let remaining = okm_len - okm.len();
        let take = remaining.min(32);
        okm.extend_from_slice(&t[..take]);
        prev = t.to_vec();
        counter = counter.wrapping_add(1);
    }
    Ok(okm)
}

pub fn hkdf_sha256(
    salt: &[u8],
    ikm: &[u8],
    info: &[u8],
    okm_len: usize,
) -> Result<Vec<u8>, ArchiveCryptoError> {
    let prk = hkdf_extract(salt, ikm);
    hkdf_expand(&prk, info, okm_len)
}

pub fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32, dk_len: usize) -> Vec<u8> {
    let block_count = dk_len.div_ceil(32);
    let mut dk = Vec::with_capacity(dk_len);
    for block_idx in 1..=block_count {
        let mut salt_block = Vec::with_capacity(salt.len() + 4);
        salt_block.extend_from_slice(salt);
        salt_block.extend_from_slice(&(block_idx as u32).to_be_bytes());
        let mut u = hmac_sha256(password, &salt_block);
        let mut t = u;
        for _ in 1..iterations {
            u = hmac_sha256(password, &u);
            for i in 0..32 {
                t[i] ^= u[i];
            }
        }
        let remaining = dk_len - dk.len();
        let take = remaining.min(32);
        dk.extend_from_slice(&t[..take]);
    }
    dk
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    let b0 = u32::from(bytes[offset]);
    let b1 = u32::from(bytes[offset + 1]);
    let b2 = u32::from(bytes[offset + 2]);
    let b3 = u32::from(bytes[offset + 3]);
    b0 | (b1 << 8) | (b2 << 16) | (b3 << 24)
}

fn quarter_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(16);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(12);

    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(8);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(7);
}

pub fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    let initial: [u32; 16] = [
        0x61707865,
        0x3320646e,
        0x79622d32,
        0x6b206574,
        read_u32_le(key, 0),
        read_u32_le(key, 4),
        read_u32_le(key, 8),
        read_u32_le(key, 12),
        read_u32_le(key, 16),
        read_u32_le(key, 20),
        read_u32_le(key, 24),
        read_u32_le(key, 28),
        counter,
        read_u32_le(nonce, 0),
        read_u32_le(nonce, 4),
        read_u32_le(nonce, 8),
    ];
    let mut state = initial;
    for _ in 0..10 {
        quarter_round(&mut state, 0, 4, 8, 12);
        quarter_round(&mut state, 1, 5, 9, 13);
        quarter_round(&mut state, 2, 6, 10, 14);
        quarter_round(&mut state, 3, 7, 11, 15);
        quarter_round(&mut state, 0, 5, 10, 15);
        quarter_round(&mut state, 1, 6, 11, 12);
        quarter_round(&mut state, 2, 7, 8, 13);
        quarter_round(&mut state, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        let word = state[i].wrapping_add(initial[i]);
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    out
}

pub fn chacha20_xor(
    key: &[u8; 32],
    initial_counter: u32,
    nonce: &[u8; 12],
    data: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter = initial_counter;
    let mut offset = 0;
    while offset < data.len() {
        let keystream = chacha20_block(key, counter, nonce);
        let chunk_len = (data.len() - offset).min(64);
        for i in 0..chunk_len {
            out.push(data[offset + i] ^ keystream[i]);
        }
        offset += chunk_len;
        counter = counter.wrapping_add(1);
    }
    out
}

pub fn poly1305_mac(key: &[u8; 32], msg: &[u8]) -> [u8; 16] {
    let r0 = read_u32_le(key, 0) & 0x3ffffff;
    let r1 = (read_u32_le(key, 3) >> 2) & 0x3ffff03;
    let r2 = (read_u32_le(key, 6) >> 4) & 0x3ffc0ff;
    let r3 = (read_u32_le(key, 9) >> 6) & 0x3f03fff;
    let r4 = (read_u32_le(key, 12) >> 8) & 0x00fffff;

    let s1 = r1 * 5;
    let s2 = r2 * 5;
    let s3 = r3 * 5;
    let s4 = r4 * 5;

    let mut h0: u32 = 0;
    let mut h1: u32 = 0;
    let mut h2: u32 = 0;
    let mut h3: u32 = 0;
    let mut h4: u32 = 0;

    let mut offset = 0;
    while offset < msg.len() {
        let mut block = [0u8; 17];
        let take = (msg.len() - offset).min(16);
        block[..take].copy_from_slice(&msg[offset..offset + take]);
        block[take] = 1;

        let t0 = read_u32_le(&block, 0);
        let t1 = read_u32_le(&block, 4);
        let t2 = read_u32_le(&block, 8);
        let t3 = read_u32_le(&block, 12);
        let t4 = u32::from(block[16]);

        h0 = h0.wrapping_add(t0 & 0x3ffffff);
        h1 = h1.wrapping_add(((t0 >> 26) | (t1 << 6)) & 0x3ffffff);
        h2 = h2.wrapping_add(((t1 >> 20) | (t2 << 12)) & 0x3ffffff);
        h3 = h3.wrapping_add(((t2 >> 14) | (t3 << 18)) & 0x3ffffff);
        h4 = h4.wrapping_add((t3 >> 8) | (t4 << 24));

        let d0 = u64::from(h0) * u64::from(r0)
            + u64::from(h1) * u64::from(s4)
            + u64::from(h2) * u64::from(s3)
            + u64::from(h3) * u64::from(s2)
            + u64::from(h4) * u64::from(s1);
        let mut d1 = u64::from(h0) * u64::from(r1)
            + u64::from(h1) * u64::from(r0)
            + u64::from(h2) * u64::from(s4)
            + u64::from(h3) * u64::from(s3)
            + u64::from(h4) * u64::from(s2);
        let mut d2 = u64::from(h0) * u64::from(r2)
            + u64::from(h1) * u64::from(r1)
            + u64::from(h2) * u64::from(r0)
            + u64::from(h3) * u64::from(s4)
            + u64::from(h4) * u64::from(s3);
        let mut d3 = u64::from(h0) * u64::from(r3)
            + u64::from(h1) * u64::from(r2)
            + u64::from(h2) * u64::from(r1)
            + u64::from(h3) * u64::from(r0)
            + u64::from(h4) * u64::from(s4);
        let mut d4 = u64::from(h0) * u64::from(r4)
            + u64::from(h1) * u64::from(r3)
            + u64::from(h2) * u64::from(r2)
            + u64::from(h3) * u64::from(r1)
            + u64::from(h4) * u64::from(r0);

        let mut c = (d0 >> 26) as u32;
        h0 = (d0 as u32) & 0x3ffffff;
        d1 += u64::from(c);
        c = (d1 >> 26) as u32;
        h1 = (d1 as u32) & 0x3ffffff;
        d2 += u64::from(c);
        c = (d2 >> 26) as u32;
        h2 = (d2 as u32) & 0x3ffffff;
        d3 += u64::from(c);
        c = (d3 >> 26) as u32;
        h3 = (d3 as u32) & 0x3ffffff;
        d4 += u64::from(c);
        c = (d4 >> 26) as u32;
        h4 = (d4 as u32) & 0x3ffffff;
        h0 = h0.wrapping_add(c.wrapping_mul(5));
        c = h0 >> 26;
        h0 &= 0x3ffffff;
        h1 = h1.wrapping_add(c);

        offset += take;
    }

    let mut c = h1 >> 26;
    h1 &= 0x3ffffff;
    h2 = h2.wrapping_add(c);
    c = h2 >> 26;
    h2 &= 0x3ffffff;
    h3 = h3.wrapping_add(c);
    c = h3 >> 26;
    h3 &= 0x3ffffff;
    h4 = h4.wrapping_add(c);
    c = h4 >> 26;
    h4 &= 0x3ffffff;
    h0 = h0.wrapping_add(c.wrapping_mul(5));
    c = h0 >> 26;
    h0 &= 0x3ffffff;
    h1 = h1.wrapping_add(c);

    let mut g0 = h0.wrapping_add(5);
    c = g0 >> 26;
    g0 &= 0x3ffffff;
    let mut g1 = h1.wrapping_add(c);
    c = g1 >> 26;
    g1 &= 0x3ffffff;
    let mut g2 = h2.wrapping_add(c);
    c = g2 >> 26;
    g2 &= 0x3ffffff;
    let mut g3 = h3.wrapping_add(c);
    c = g3 >> 26;
    g3 &= 0x3ffffff;
    let g4 = h4.wrapping_add(c).wrapping_sub(1 << 26);

    let mask = (g4 >> 31).wrapping_sub(1);
    g0 &= mask;
    g1 &= mask;
    g2 &= mask;
    g3 &= mask;
    let g4_masked = g4 & mask;
    let inv_mask = !mask;
    h0 = (h0 & inv_mask) | g0;
    h1 = (h1 & inv_mask) | g1;
    h2 = (h2 & inv_mask) | g2;
    h3 = (h3 & inv_mask) | g3;
    h4 = (h4 & inv_mask) | g4_masked;

    let mut f0 = ((h0) | (h1 << 26)) as u64;
    let mut f1 = ((h1 >> 6) | (h2 << 20)) as u64;
    let mut f2 = ((h2 >> 12) | (h3 << 14)) as u64;
    let mut f3 = ((h3 >> 18) | (h4 << 8)) as u64;

    f0 += u64::from(read_u32_le(key, 16));
    f1 += (f0 >> 32) + u64::from(read_u32_le(key, 20));
    f2 += (f1 >> 32) + u64::from(read_u32_le(key, 24));
    f3 += (f2 >> 32) + u64::from(read_u32_le(key, 28));

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&(f0 as u32).to_le_bytes());
    out[4..8].copy_from_slice(&(f1 as u32).to_le_bytes());
    out[8..12].copy_from_slice(&(f2 as u32).to_le_bytes());
    out[12..16].copy_from_slice(&(f3 as u32).to_le_bytes());
    out
}

fn pad16_into(buf: &mut Vec<u8>, len: usize) {
    let rem = len % 16;
    if rem != 0 {
        let pad = 16 - rem;
        buf.resize(buf.len() + pad, 0);
    }
}

fn poly1305_aead_input(aad: &[u8], ciphertext: &[u8]) -> Vec<u8> {
    let mut mac_data = Vec::with_capacity(aad.len() + ciphertext.len() + 48);
    mac_data.extend_from_slice(aad);
    pad16_into(&mut mac_data, aad.len());
    mac_data.extend_from_slice(ciphertext);
    pad16_into(&mut mac_data, ciphertext.len());
    mac_data.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_data.extend_from_slice(&(ciphertext.len() as u64).to_le_bytes());
    mac_data
}

pub fn chacha20_poly1305_encrypt(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    plaintext: &[u8],
) -> (Vec<u8>, [u8; 16]) {
    let poly_block = chacha20_block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&poly_block[..32]);
    let ciphertext = chacha20_xor(key, 1, nonce, plaintext);
    let mac_data = poly1305_aead_input(aad, &ciphertext);
    let tag = poly1305_mac(&poly_key, &mac_data);
    (ciphertext, tag)
}

pub fn chacha20_poly1305_decrypt(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    ciphertext: &[u8],
    tag: &[u8; 16],
) -> Option<Vec<u8>> {
    let poly_block = chacha20_block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&poly_block[..32]);
    let mac_data = poly1305_aead_input(aad, ciphertext);
    let expected = poly1305_mac(&poly_key, &mac_data);
    if !constant_time_eq(&expected, tag) {
        return None;
    }
    Some(chacha20_xor(key, 1, nonce, ciphertext))
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

pub fn merkle_root_from_leaves(leaves: &[[u8; 32]]) -> [u8; 32] {
    if leaves.is_empty() {
        return sha256(b"UDAW_MERKLE_EMPTY");
    }
    let mut level: Vec<[u8; 32]> = Vec::with_capacity(leaves.len());
    for leaf in leaves {
        let mut buf = [0u8; 33];
        buf[0] = 0x00;
        buf[1..33].copy_from_slice(leaf);
        level.push(sha256(&buf));
    }
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        let mut i = 0;
        while i < level.len() {
            let left = level[i];
            let right = if i + 1 < level.len() {
                level[i + 1]
            } else {
                level[i]
            };
            let mut buf = [0u8; 65];
            buf[0] = 0x01;
            buf[1..33].copy_from_slice(&left);
            buf[33..65].copy_from_slice(&right);
            next.push(sha256(&buf));
            i += 2;
        }
        level = next;
    }
    level[0]
}

pub fn derive_chunk_nonce(base_nonce: &[u8; 12], chunk_index: u64) -> [u8; 12] {
    let mut nonce = *base_nonce;
    let idx_bytes = chunk_index.to_be_bytes();
    for i in 0..8 {
        nonce[4 + i] ^= idx_bytes[i];
    }
    nonce
}

pub fn hex_encode_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(HEX[(b >> 4) as usize]));
        out.push(char::from(HEX[(b & 0x0f) as usize]));
    }
    out
}

pub fn hex_decode_fixed<const N: usize>(hex: &str) -> Option<[u8; N]> {
    let bytes = hex.as_bytes();
    if bytes.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for i in 0..N {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
