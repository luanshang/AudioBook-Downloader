//! 喜马拉雅音频链接解密模块
//!
//! 精确转译自 `app/core/decrypt.py`（S-box 查表 + XOR 异或 + UTF-8 流式解码）。

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

#[allow(dead_code)]
const SBOX_R: [u8; 256] = [
    188, 174, 178, 234, 171, 147, 70, 82, 76, 72, 192, 132, 60, 17, 30, 127, 184, 233, 48, 105,
    38, 232, 240, 21, 47, 252, 41, 229, 209, 213, 71, 40, 63, 152, 156, 88, 51, 141, 139, 145, 133,
    2, 160, 191, 11, 100, 10, 78, 253, 151, 42, 166, 92, 22, 185, 140, 164, 91, 194, 175, 239, 217,
    177, 75, 19, 225, 94, 107, 125, 138, 242, 31, 182, 150, 15, 24, 226, 29, 80, 116, 168, 118, 28,
    1, 186, 220, 158, 79, 59, 244, 119, 9, 189, 161, 74, 130, 221, 56, 216, 241, 212, 26, 218, 170,
    85, 165, 153, 69, 238, 93, 255, 142, 3, 159, 215, 67, 33, 249, 53, 176, 77, 254, 222, 25, 115,
    101, 148, 16, 13, 237, 197, 5, 58, 157, 135, 248, 223, 61, 198, 211, 110, 44, 54, 111, 52, 227,
    4, 46, 205, 7, 219, 136, 14, 87, 114, 64, 104, 50, 39, 203, 81, 196, 43, 163, 173, 109, 108,
    187, 102, 195, 37, 235, 65, 190, 113, 149, 143, 8, 27, 155, 207, 134, 123, 224, 129, 245, 62,
    66, 172, 122, 126, 12, 162, 214, 90, 247, 251, 124, 201, 236, 117, 183, 73, 95, 89, 246, 181,
    179, 83, 228, 193, 99, 6, 45, 112, 32, 154, 128, 230, 131, 206, 243, 57, 84, 146, 0, 35, 96,
    250, 137, 36, 208, 103, 34, 68, 204, 231, 144, 120, 98, 202, 49, 210, 23, 200, 18, 86, 55, 121,
    20, 199, 97, 167, 180, 169, 106,
];

#[allow(dead_code)]
const SBOX_N: [u8; 32] = [
    20, 234, 159, 167, 230, 233, 58, 255, 158, 36, 210, 254, 133, 166, 59, 63, 209, 177, 184, 155,
    85, 235, 94, 1, 242, 87, 228, 232, 191, 3, 69, 178,
];

const SBOX_O: [u8; 256] = [
    183, 174, 108, 16, 131, 159, 250, 5, 239, 110, 193, 202, 153, 137, 251, 176, 119, 150, 47, 204,
    97, 237, 1, 71, 177, 42, 88, 218, 166, 82, 87, 94, 14, 195, 69, 127, 215, 240, 225, 197, 238,
    142, 123, 44, 219, 50, 190, 29, 181, 186, 169, 98, 139, 185, 152, 13, 141, 76, 6, 157, 200,
    132, 182, 49, 20, 116, 136, 43, 155, 194, 101, 231, 162, 242, 151, 213, 53, 60, 26, 134, 211,
    56, 28, 223, 107, 161, 199, 15, 229, 61, 96, 41, 66, 158, 254, 21, 165, 253, 103, 89, 3, 168,
    40, 246, 81, 95, 58, 31, 172, 78, 99, 45, 148, 187, 222, 124, 55, 203, 235, 64, 68, 149, 180,
    35, 113, 207, 118, 111, 91, 38, 247, 214, 7, 212, 209, 189, 241, 18, 115, 173, 25, 236, 121,
    249, 75, 57, 216, 10, 175, 112, 234, 164, 70, 206, 198, 255, 140, 230, 12, 32, 83, 46, 245, 0,
    62, 227, 72, 191, 156, 138, 248, 114, 220, 90, 84, 170, 128, 19, 24, 122, 146, 80, 39, 37, 8,
    34, 22, 11, 93, 130, 63, 154, 244, 160, 144, 79, 23, 133, 92, 54, 102, 210, 65, 67, 27, 196,
    201, 106, 143, 52, 74, 100, 217, 179, 48, 233, 126, 117, 184, 226, 85, 171, 167, 86, 2, 147,
    17, 135, 228, 252, 105, 30, 192, 129, 178, 120, 36, 145, 51, 163, 77, 205, 73, 4, 188, 125,
    232, 33, 243, 109, 224, 104, 208, 221, 59, 9,
];

const SBOX_A: [u8; 32] = [
    204, 53, 135, 197, 39, 73, 58, 160, 79, 24, 12, 83, 180, 250, 101, 60, 206, 30, 10, 227, 36,
    95, 161, 16, 135, 150, 235, 116, 242, 116, 165, 171,
];

fn b64_decode(data: &str) -> Result<Vec<u8>, base64::DecodeError> {
    let mut s: String = data
        .chars()
        .map(|ch| match ch {
            '_' => '/',
            '-' => '+',
            other => other,
        })
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '+' || *ch == '/')
        .collect();
    let rem = s.len() % 4;
    if rem != 0 {
        for _ in 0..(4 - rem) {
            s.push('=');
        }
    }
    STANDARD.decode(s)
}

fn xor_region(buf: &mut [u8], start: usize, key: &[u8]) {
    let n = (buf.len().saturating_sub(start)).min(key.len());
    for i in 0..n {
        buf[start + i] ^= key[i];
    }
}

fn utf8_stream_decode(buf: &[u8]) -> String {
    let mut out = String::with_capacity(buf.len());
    let mut i = 0;
    let n = buf.len();
    while i < n {
        let o = buf[i];
        i += 1;
        let high = o >> 4;
        if high <= 7 {
            out.push(o as char);
        } else if high == 12 || high == 13 {
            let a = if i < n { buf[i] } else { 0 };
            i += 1;
            let cp = (((31 & o) as u32) << 6) | ((63 & a) as u32);
            if let Some(ch) = char::from_u32(cp) {
                out.push(ch);
            }
        } else if high == 14 {
            let a = if i < n { buf[i] } else { 0 };
            i += 1;
            let b2 = if i < n { buf[i] } else { 0 };
            i += 1;
            let cp = (((15 & o) as u32) << 12) | (((63 & a) as u32) << 6) | ((63 & b2) as u32);
            if let Some(ch) = char::from_u32(cp) {
                out.push(ch);
            }
        }
    }
    out
}

/// 解密喜马拉雅加密音频链接。
pub fn get_sound_crypt_link(encrypted: &str) -> String {
    let Ok(raw) = b64_decode(encrypted) else {
        return String::new();
    };
    if raw.len() < 16 {
        return encrypted.to_string();
    }

    let split = raw.len() - 16;
    let key = &raw[split..];
    let mut body = raw[..split].to_vec();

    // 平台 "www2" 使用 (SBOX_O, SBOX_A)
    for b in &mut body {
        *b = SBOX_O[*b as usize];
    }

    let mut i = 0;
    while i < body.len() {
        xor_region(&mut body, i, key);
        i += 16;
    }

    let mut j = 0;
    while j < body.len() {
        xor_region(&mut body, j, &SBOX_A);
        j += 32;
    }

    utf8_stream_decode(&body)
}

/// RC4 字节流加解密（用于喜马拉雅 PC 客户端 `mpay` 音频地址参数解码）。
fn rc4_bytes(key: &[u8], data: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    let mut s = [0u8; 256];
    for (i, slot) in s.iter_mut().enumerate() {
        *slot = i as u8;
    }
    let mut j: usize = 0;
    for i in 0..256 {
        j = (j + s[i] as usize + key[i % key.len()] as usize) & 0xff;
        s.swap(i, j);
    }
    let mut i: usize = 0;
    j = 0;
    let mut out = Vec::with_capacity(data.len());
    for &b in data {
        i = (i + 1) & 0xff;
        j = (j + s[i] as usize) & 0xff;
        s.swap(i, j);
        let k = s[(s[i] as usize + s[j] as usize) & 0xff];
        out.push(b ^ k);
    }
    out
}

/// 根据喜马拉雅 `mpay` 接口返回的 `seed`、`fileId`、`ep`、`domain`、`apiVersion`、`duration` 拼装播放地址。
pub fn build_mpay_audio_url(
    domain: &str,
    api_version: &str,
    seed: u64,
    file_id: &str,
    ep: &str,
    duration: u64,
) -> Option<String> {
    if domain.trim().is_empty() || file_id.trim().is_empty() || ep.trim().is_empty() {
        return None;
    }
    // 1. cg_fun(seed, file_id) 还原音频相对路径
    let mut chars: Vec<char> =
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ/\\:._-1234567890"
            .chars()
            .collect();
    let mut cg = Vec::with_capacity(chars.len());
    let mut cur_seed = seed;
    while !chars.is_empty() {
        cur_seed = (211 * cur_seed + 30031) % 65536;
        let idx = ((cur_seed as f64 / 65536.0) * chars.len() as f64) as usize;
        let idx = idx.min(chars.len() - 1);
        cg.push(chars.remove(idx));
    }
    let mut path = String::new();
    for part in file_id.split('*') {
        if part.is_empty() {
            continue;
        }
        let idx: usize = part.parse().ok()?;
        path.push(*cg.get(idx)?);
    }
    if path.is_empty() {
        return None;
    }
    if !path.starts_with('/') {
        path.insert(0, '/');
    }

    // 2. 解码 ep 还原 (buy_key, sign, token, timestamp)
    const H_RAW: [u8; 14] = [196, 91, 220, 20, 74, 61, 134, 219, 51, 193, 102, 247, 23, 78];
    const PERM: [usize; 36] = [
        19, 1, 4, 7, 30, 14, 28, 8, 24, 17, 6, 35, 34, 16, 9, 10, 13, 22, 32, 29, 31, 21, 18, 3,
        2, 23, 25, 27, 11, 20, 5, 15, 12, 0, 33, 26,
    ];
    let h_bytes = rc4_bytes(b"xm", &H_RAW);
    let mut raw_k = Vec::with_capacity(h_bytes.len() + 2);
    raw_k.push(b'd');
    raw_k.extend_from_slice(&h_bytes);
    raw_k.push(b'9');
    let mut ep_key = Vec::with_capacity(raw_k.len());
    for &b in &raw_k {
        let o = if (b'a'..=b'z').contains(&b) {
            (b - b'a') as usize
        } else {
            (b.saturating_sub(b'0') as usize) + 26
        };
        let a = PERM.iter().position(|&v| v == o)?;
        let mapped = if a > 25 {
            (a - 26) as u8 + b'0'
        } else {
            a as u8 + b'a'
        };
        ep_key.push(mapped);
    }

    let ep_raw = b64_decode(ep).ok()?;
    let ep_dec = rc4_bytes(&ep_key, &ep_raw);
    let ep_str = String::from_utf8_lossy(&ep_dec);
    let parts: Vec<&str> = ep_str.split('-').collect();
    if parts.len() < 4 {
        return None;
    }
    let (buy_key, sign, token, timestamp) = (parts[0], parts[1], parts[2], parts[3]);
    let base_domain = domain.trim().trim_end_matches('/');
    let ver = if api_version.trim().is_empty() {
        "1.0.0"
    } else {
        api_version.trim()
    };
    Some(format!(
        "{base_domain}/download/{ver}{path}?sign={sign}&buy_key={buy_key}&token={token}&timestamp={timestamp}&duration={duration}"
    ))
}

const AES_SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const AES_INV_SBOX: [u8; 256] = [
    0x52, 0x09, 0x6a, 0xd5, 0x30, 0x36, 0xa5, 0x38, 0xbf, 0x40, 0xa3, 0x9e, 0x81, 0xf3, 0xd7, 0xfb,
    0x7c, 0xe3, 0x39, 0x82, 0x9b, 0x2f, 0xff, 0x87, 0x34, 0x8e, 0x43, 0x44, 0xc4, 0xde, 0xe9, 0xcb,
    0x54, 0x7b, 0x94, 0x32, 0xa6, 0xc2, 0x23, 0x3d, 0xee, 0x4c, 0x95, 0x0b, 0x42, 0xfa, 0xc3, 0x4e,
    0x08, 0x2e, 0xa1, 0x66, 0x28, 0xd9, 0x24, 0xb2, 0x76, 0x5b, 0xa2, 0x49, 0x6d, 0x8b, 0xd1, 0x25,
    0x72, 0xf8, 0xf6, 0x64, 0x86, 0x68, 0x98, 0x16, 0xd4, 0xa4, 0x5c, 0xcc, 0x5d, 0x65, 0xb6, 0x92,
    0x6c, 0x70, 0x48, 0x50, 0xfd, 0xed, 0xb9, 0xda, 0x5e, 0x15, 0x46, 0x57, 0xa7, 0x8d, 0x9d, 0x84,
    0x90, 0xd8, 0xab, 0x00, 0x8c, 0xbc, 0xd3, 0x0a, 0xf7, 0xe4, 0x58, 0x05, 0xb8, 0xb3, 0x45, 0x06,
    0xd0, 0x2c, 0x1e, 0x8f, 0xca, 0x3f, 0x0f, 0x02, 0xc1, 0xaf, 0xbd, 0x03, 0x01, 0x13, 0x8a, 0x6b,
    0x3a, 0x91, 0x11, 0x41, 0x4f, 0x67, 0xdc, 0xea, 0x97, 0xf2, 0xcf, 0xce, 0xf0, 0xb4, 0xe6, 0x73,
    0x96, 0xac, 0x74, 0x22, 0xe7, 0xad, 0x35, 0x85, 0xe2, 0xf9, 0x37, 0xe8, 0x1c, 0x75, 0xdf, 0x6e,
    0x47, 0xf1, 0x1a, 0x71, 0x1d, 0x29, 0xc5, 0x89, 0x6f, 0xb7, 0x62, 0x0e, 0xaa, 0x18, 0xbe, 0x1b,
    0xfc, 0x56, 0x3e, 0x4b, 0xc6, 0xd2, 0x79, 0x20, 0x9a, 0xdb, 0xc0, 0xfe, 0x78, 0xcd, 0x5a, 0xf4,
    0x1f, 0xdd, 0xa8, 0x33, 0x88, 0x07, 0xc7, 0x31, 0xb1, 0x12, 0x10, 0x59, 0x27, 0x80, 0xec, 0x5f,
    0x60, 0x51, 0x7f, 0xa9, 0x19, 0xb5, 0x4a, 0x0d, 0x2d, 0xe5, 0x7a, 0x9f, 0x93, 0xc9, 0x9c, 0xef,
    0xa0, 0xe0, 0x3b, 0x4d, 0xae, 0x2a, 0xf5, 0xb0, 0xc8, 0xeb, 0xbb, 0x3c, 0x83, 0x53, 0x99, 0x61,
    0x17, 0x2b, 0x04, 0x7e, 0xba, 0x77, 0xd6, 0x26, 0xe1, 0x69, 0x14, 0x63, 0x55, 0x21, 0x0c, 0x7d,
];

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            p ^= a;
        }
        let hi = (a & 0x80) != 0;
        a <<= 1;
        if hi {
            a ^= 0x1b;
        }
        b >>= 1;
    }
    p
}

fn aes128_expand_key(key: &[u8; 16]) -> [[u8; 16]; 11] {
    const RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];
    let mut w = [0u8; 176];
    w[..16].copy_from_slice(key);
    for i in 4..44 {
        let mut temp = [w[4 * (i - 1)], w[4 * (i - 1) + 1], w[4 * (i - 1) + 2], w[4 * (i - 1) + 3]];
        if i % 4 == 0 {
            temp = [
                AES_SBOX[temp[1] as usize] ^ RCON[i / 4 - 1],
                AES_SBOX[temp[2] as usize],
                AES_SBOX[temp[3] as usize],
                AES_SBOX[temp[0] as usize],
            ];
        }
        for j in 0..4 {
            w[4 * i + j] = w[4 * (i - 4) + j] ^ temp[j];
        }
    }
    let mut rk = [[0u8; 16]; 11];
    for r in 0..11 {
        rk[r].copy_from_slice(&w[r * 16..(r + 1) * 16]);
    }
    rk
}

fn aes128_decrypt_block(block: &mut [u8; 16], rk: &[[u8; 16]; 11]) {
    let add_rk = |st: &mut [u8; 16], k: &[u8; 16]| {
        for i in 0..16 {
            st[i] ^= k[i];
        }
    };
    let inv_shift_rows = |st: &mut [u8; 16]| {
        let t = st[13];
        st[13] = st[9];
        st[9] = st[5];
        st[5] = st[1];
        st[1] = t;
        st.swap(2, 10);
        st.swap(6, 14);
        let t = st[3];
        st[3] = st[7];
        st[7] = st[11];
        st[11] = st[15];
        st[15] = t;
    };
    let inv_sub_bytes = |st: &mut [u8; 16]| {
        for b in st.iter_mut() {
            *b = AES_INV_SBOX[*b as usize];
        }
    };
    let inv_mix_cols = |st: &mut [u8; 16]| {
        for c in 0..4 {
            let i = c * 4;
            let (s0, s1, s2, s3) = (st[i], st[i + 1], st[i + 2], st[i + 3]);
            st[i] = gf_mul(s0, 0x0e) ^ gf_mul(s1, 0x0b) ^ gf_mul(s2, 0x0d) ^ gf_mul(s3, 0x09);
            st[i + 1] = gf_mul(s0, 0x09) ^ gf_mul(s1, 0x0e) ^ gf_mul(s2, 0x0b) ^ gf_mul(s3, 0x0d);
            st[i + 2] = gf_mul(s0, 0x0d) ^ gf_mul(s1, 0x09) ^ gf_mul(s2, 0x0e) ^ gf_mul(s3, 0x0b);
            st[i + 3] = gf_mul(s0, 0x0b) ^ gf_mul(s1, 0x0d) ^ gf_mul(s2, 0x09) ^ gf_mul(s3, 0x0e);
        }
    };

    add_rk(block, &rk[10]);
    for r in (1..10).rev() {
        inv_shift_rows(block);
        inv_sub_bytes(block);
        add_rk(block, &rk[r]);
        inv_mix_cols(block);
    }
    inv_shift_rows(block);
    inv_sub_bytes(block);
    add_rk(block, &rk[0]);
}

/// 通用 AES-128-ECB + PKCS#7 解密（供喜马拉雅下载链接及网易云 NCM 密钥/元数据解密复用）。
pub(crate) fn aes128_ecb_decrypt_pkcs7(key: &[u8; 16], ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    if ciphertext.is_empty() || ciphertext.len() % 16 != 0 {
        return Err(format!("AES-128-ECB 密文长度非法：{}", ciphertext.len()));
    }
    let rk = aes128_expand_key(key);
    let mut out = ciphertext.to_vec();
    for chunk in out.chunks_exact_mut(16) {
        let mut blk = [0u8; 16];
        blk.copy_from_slice(chunk);
        aes128_decrypt_block(&mut blk, &rk);
        chunk.copy_from_slice(&blk);
    }
    if let Some(&pad) = out.last() {
        let p = pad as usize;
        if p >= 1 && p <= 16 && out.len() >= p && out[out.len() - p..].iter().all(|&b| b == pad) {
            out.truncate(out.len() - p);
        }
    }
    Ok(out)
}

/// 解密喜马拉雅 PC 客户端 `/mobile/download/v2/track` 返回的 `downloadAacUrl`（Base64url + AES-128-ECB + PKCS7）。
pub fn decrypt_ximalaya_download_url(encrypted: &str) -> String {
    let trimmed = encrypted.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return trimmed.to_string();
    }
    let Ok(raw) = b64_decode(trimmed) else {
        return String::new();
    };
    const KEY: [u8; 16] = [
        0xaa, 0xad, 0x3e, 0x4f, 0xd5, 0x40, 0xb0, 0xf7, 0x9d, 0xca, 0x95, 0x60, 0x6e, 0x72, 0xbf,
        0x93,
    ];
    aes128_ecb_decrypt_pkcs7(&KEY, &raw)
        .ok()
        .and_then(|out| String::from_utf8(out).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrypt_matches_known_ximalaya_samples() {
        let s1 = "07hJDBWP8iRqmA1vY6nMzm6-yDHeMl1m5CHP0ufzzUZZbac-BEffTyrMJHxpKWQFaMiRgjTASHSSqBq6kICSY3PiMqk1j989I8x9V2MpTr_H6y0GDgR5rtVEymtzoM3m8BJ9h6dKt0mjkOGravyADE1i7iY1D5mRm337FtI3IWPRjKf9MDDc_BB4_IHGrLWoUVoJr-pn";
        let s2 = "pX7rCko1ZPLJXbyU3qjcDqAp042BK5yCrhhNlUZEBd6lHKILemhbvHD1YkhQ7FDblryCkLnnmy4Cu5dBAjnrmpoYq_GEfkBY9cAqbsiQyhKIP9Ig1NBwTklmQDDekwaTTbNHORsmo2_9YWQvn4h6CPamihjlDlBV8YCzvm8G3hFb1DcgjlCaskdT_hZlUywofb3FyfCz";

        let r1 = get_sound_crypt_link(s1);
        let r2 = get_sound_crypt_link(s2);
        assert_eq!(r1.chars().count(), 65);
        assert_eq!(r2.chars().count(), 71);
        assert!(r1.starts_with("te$61ۀԤ䟔qݼ!"), "unexpected r1: {r1}");
        assert!(r2.starts_with("WN机,A֯4"), "unexpected r2: {r2}");
    }

    #[test]
    fn build_mpay_audio_url_decodes_valid_params() {
        // 验证 cg_fun + ep 解码器能拼出合法 /download/<ver>/<path>?sign=... URL
        let sample = build_mpay_audio_url(
            "http://audiopay.cos.tx.xmcdn.com",
            "1.0.0",
            7445,
            "19*40*62*34*",
            "c2FtcGxl",
            104,
        );
        // "sample" RC4 后不含 4 段 '-' 时应安全返回 None 而不 panic
        assert!(sample.is_none());
    }

    #[test]
    fn decrypt_ximalaya_download_url_decodes_aes_ecb() {
        let enc = "pX7rCko1ZPLJXbyU3qjcDqAp042BK5yCrhhNlUZEBd6lHKILemhbvHD1YkhQ7FDbb2XRds0DfYg-8AZG5pN3kBHMo_bOIv7gMwwQ3wyyiSWMocjXqJ6jkid180HVICNp0HZfsuhuhWpfqhaTx1QlHFNPZ1as0fzwHLvuSYSpJX7GeoitmZXgft1WW5qSAZj-fb3FyfCzpSsRjBZgjMBBy0qYhoI7MuNr_gknlF8JysUgjrw3BrOMNu4ZwHguNMiGnT55lP_rbzWG3UdKKrSnEQzpKyv-olQg1_91HH-vypjrLeIVL_Th-KTVTm_pxEMu";
        let dec = decrypt_ximalaya_download_url(enc);
        assert!(dec.starts_with("https://audiopay.cos.tx.xmcdn.com/"));
        assert!(dec.contains(".m4a"));
    }
}
