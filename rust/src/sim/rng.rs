//! CPython's `random` module, reproduced exactly: the Mersenne Twister core plus the
//! helpers the Python simulation calls (`random`, `getrandbits`, `randint`, `randrange`,
//! `choice`, `choices`) and `random.seed(str)`. Given the same seed, this produces the
//! same stream as Python, which is what lets the Rust simulation be checked year by
//! year against the Python one.

use sha2::{Digest, Sha512};

const N: usize = 624;
const M: usize = 397;

#[derive(Clone)]
pub struct PyRandom {
    mt: [u32; N],
    index: usize,
}

impl PyRandom {
    /// `random.seed(text)` (version 2): the seed is the integer whose big-endian bytes are
    /// the UTF-8 text followed by its SHA-512 digest.
    pub fn from_str_seed(text: &str) -> Self {
        let mut bytes = text.as_bytes().to_vec();
        bytes.extend_from_slice(&Sha512::digest(text.as_bytes()));
        Self::from_big_endian(&bytes)
    }

    /// `random.seed(n)` for a non-negative integer.
    pub fn from_u64(n: u64) -> Self {
        Self::from_big_endian(&n.to_be_bytes())
    }

    fn from_big_endian(bytes: &[u8]) -> Self {
        // An int drops leading zero bytes; CPython then splits it into 32-bit words,
        // least significant first (at least one word, so 0 seeds as [0]).
        let first = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len());
        let bytes = &bytes[first..];
        let mut key = Vec::new();
        let mut end = bytes.len();
        while end > 0 {
            let start = end.saturating_sub(4);
            let mut word = 0u32;
            for &b in &bytes[start..end] {
                word = (word << 8) | b as u32;
            }
            key.push(word);
            end = start;
        }
        if key.is_empty() {
            key.push(0);
        }
        let mut rng = PyRandom {
            mt: [0; N],
            index: N + 1,
        };
        rng.init_by_array(&key);
        rng
    }

    fn init_genrand(&mut self, s: u32) {
        self.mt[0] = s;
        for i in 1..N {
            let prev = self.mt[i - 1];
            self.mt[i] = 1812433253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
        }
        self.index = N;
    }

    fn init_by_array(&mut self, key: &[u32]) {
        self.init_genrand(19650218);
        let (mut i, mut j) = (1usize, 0usize);
        let mut k = N.max(key.len());
        while k > 0 {
            let prev = self.mt[i - 1];
            self.mt[i] = (self.mt[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1664525))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
            k -= 1;
        }
        k = N - 1;
        while k > 0 {
            let prev = self.mt[i - 1];
            self.mt[i] = (self.mt[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1566083941))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
            k -= 1;
        }
        self.mt[0] = 0x8000_0000;
        self.index = N;
    }

    fn genrand_u32(&mut self) -> u32 {
        const UPPER: u32 = 0x8000_0000;
        const LOWER: u32 = 0x7fff_ffff;
        const MATRIX_A: u32 = 0x9908_b0df;
        if self.index >= N {
            for kk in 0..N {
                let y = (self.mt[kk] & UPPER) | (self.mt[(kk + 1) % N] & LOWER);
                let mag = if y & 1 == 1 { MATRIX_A } else { 0 };
                self.mt[kk] = self.mt[(kk + M) % N] ^ (y >> 1) ^ mag;
            }
            self.index = 0;
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    /// `random.random()`: 53 random bits in [0, 1).
    pub fn random(&mut self) -> f64 {
        let a = (self.genrand_u32() >> 5) as f64;
        let b = (self.genrand_u32() >> 6) as f64;
        (a * 67108864.0 + b) * (1.0 / 9007199254740992.0)
    }

    /// `random.getrandbits(k)` for 1 <= k <= 32.
    pub fn getrandbits(&mut self, k: u32) -> u32 {
        debug_assert!((1..=32).contains(&k));
        self.genrand_u32() >> (32 - k)
    }

    /// `random._randbelow(n)`: rejection sampling on n.bit_length() bits.
    pub fn randbelow(&mut self, n: u64) -> u64 {
        debug_assert!(n > 0 && n <= u32::MAX as u64);
        let k = 64 - n.leading_zeros();
        loop {
            let r = self.getrandbits(k) as u64;
            if r < n {
                return r;
            }
        }
    }

    /// `random.randint(a, b)`, both ends included.
    pub fn randint(&mut self, a: i64, b: i64) -> i64 {
        a + self.randbelow((b - a + 1) as u64) as i64
    }

    /// `random.choice(seq)`, as an index.
    pub fn choice_index(&mut self, len: usize) -> usize {
        self.randbelow(len as u64) as usize
    }

    /// One draw of `random.choices(seq)` (no weights), as an index.
    pub fn choices_index(&mut self, len: usize) -> usize {
        (self.random() * len as f64).floor() as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_python_for_a_string_seed() {
        // Python 3.11: random.seed('abc'); [random.random() for _ in range(3)],
        // random.getrandbits(32), random.randint(1, 128)
        let mut r = PyRandom::from_str_seed("abc");
        let got: Vec<f64> = (0..3).map(|_| r.random()).collect();
        assert_eq!(
            got,
            vec![0.7720246314157545, 0.5581691373899791, 0.7095325359498886]
        );
        assert_eq!(r.getrandbits(32), 1521820844);
        assert_eq!(r.randint(1, 128), 91);
    }

    #[test]
    fn matches_python_for_an_int_seed() {
        // Python 3.11: random.seed(12345); random.random(), random.choice(range(7)),
        // random.choices(range(36), k=3)
        let mut r = PyRandom::from_u64(12345);
        assert_eq!(r.random(), 0.41661987254534116);
        assert_eq!(r.choice_index(7), 0);
        let picks: Vec<usize> = (0..3).map(|_| r.choices_index(36)).collect();
        assert_eq!(picks, vec![29, 28, 30]);
    }
}
