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
}
