// SPDX-License-Identifier: GPL-3.0-only
// Pure Rust SM3 (GB/T 32905) hash matching hongguo-drama/src/native/sm3.js.

pub fn sm3(input: &[u8]) -> [u8; 32] {
    let padded_len = ((input.len() + 9 + 63) / 64) * 64;
    let mut data = vec![0u8; padded_len];
    data[..input.len()].copy_from_slice(input);
    data[input.len()] = 0x80;
    let bit_len = (input.len() as u64) * 8;
    data[padded_len - 8..].copy_from_slice(&bit_len.to_be_bytes());

    let mut state: [u32; 8] = [
        0x7380_166f,
        0x4914_b2b9,
        0x1724_42d7,
        0xda8a_0600,
        0xa96f_30bc,
        0x1631_38aa,
        0xe38d_ee4d,
        0xb0fb_0e4e,
    ];
    let mut words = [0u32; 68];

    for chunk in data.chunks_exact(64) {
        for i in 0..16 {
            words[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..68 {
            let x = words[i - 16] ^ words[i - 9] ^ words[i - 3].rotate_left(15);
            words[i] = x
                ^ x.rotate_left(15)
                ^ x.rotate_left(23)
                ^ words[i - 13].rotate_left(7)
                ^ words[i - 6];
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64u32 {
            let a12 = a.rotate_left(12);
            let t_const = if i < 16 { 0x79cc_4519u32 } else { 0x7a87_9d8au32 };
            let s1 = a12
                .wrapping_add(e)
                .wrapping_add(t_const.rotate_left(i & 31))
                .rotate_left(7);
            let s2 = s1 ^ a12;
            let ff = if i < 16 {
                a ^ b ^ c
            } else {
                (a & b) | (a & c) | (b & c)
            };
            let gg = if i < 16 {
                e ^ f ^ g
            } else {
                (e & f) | ((!e) & g)
            };
            let idx = i as usize;
            let t1 = ff
                .wrapping_add(d)
                .wrapping_add(s2)
                .wrapping_add(words[idx] ^ words[idx + 4]);
            let t2 = gg.wrapping_add(h).wrapping_add(s1).wrapping_add(words[idx]);
            d = c;
            c = b.rotate_left(9);
            b = a;
            a = t1;
            h = g;
            g = f.rotate_left(19);
            f = e;
            e = t2 ^ t2.rotate_left(9) ^ t2.rotate_left(17);
        }

        let next = [a, b, c, d, e, f, g, h];
        for i in 0..8 {
            state[i] ^= next[i];
        }
    }

    let mut digest = [0u8; 32];
    for i in 0..8 {
        digest[i * 4..i * 4 + 4].copy_from_slice(&state[i].to_be_bytes());
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::sm3;

    #[test]
    fn sm3_standard_vectors() {
        assert_eq!(
            hex::encode(sm3(b"abc")),
            "66c7f0f462eeedd9d1f2d46bdc10e4e24167c4875cf2f7a2297da02b8f4ba8e0"
        );
        assert_eq!(
            hex::encode(sm3(b"")),
            "1ab21d8355cfa17f8e61194831e81a8f22bec8c728fefb747ed035eb5082aa2b"
        );
    }
}
