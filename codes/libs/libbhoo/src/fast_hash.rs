//! Fast non-cryptographic FxHash hasher for internal UI and renderer tables.
//! Zero external dependencies; deterministic and portable across native & WASM targets.

use std::{
    collections::{HashMap, HashSet},
    hash::{BuildHasherDefault, Hasher},
};

const K: u64 = 0x517c_c1b7_2722_0a95;

#[derive(Default, Clone)]
pub(crate) struct FastHasher {
    hash: u64,
}

impl FastHasher {
    #[inline]
    #[allow(dead_code)]
    pub(crate) const fn new() -> Self {
        Self { hash: 0 }
    }

    #[inline]
    fn add_word(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(K);
    }

    #[inline]
    #[allow(dead_code)]
    pub(crate) fn finish_u64(&self) -> u64 {
        self.hash
    }
}

impl Hasher for FastHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.hash
    }

    #[inline]
    fn write(&mut self, mut bytes: &[u8]) {
        while bytes.len() >= 8 {
            let (chunk, rest) = bytes.split_at(8);
            self.add_word(u64::from_ne_bytes(chunk.try_into().unwrap()));
            bytes = rest;
        }
        if bytes.len() >= 4 {
            let (chunk, rest) = bytes.split_at(4);
            self.add_word(u64::from(u32::from_ne_bytes(chunk.try_into().unwrap())));
            bytes = rest;
        }
        if bytes.len() >= 2 {
            let (chunk, rest) = bytes.split_at(2);
            self.add_word(u64::from(u16::from_ne_bytes(chunk.try_into().unwrap())));
            bytes = rest;
        }
        if let Some(&b) = bytes.first() {
            self.add_word(u64::from(b));
        }
    }

    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add_word(u64::from(i));
    }

    #[inline]
    fn write_u16(&mut self, i: u16) {
        self.add_word(u64::from(i));
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add_word(u64::from(i));
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add_word(i);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add_word(i as u64);
    }

    #[inline]
    fn write_i32(&mut self, i: i32) {
        self.add_word(i as u64);
    }

    #[inline]
    fn write_i64(&mut self, i: i64) {
        self.add_word(i as u64);
    }
}

pub(crate) type FastBuildHasher = BuildHasherDefault<FastHasher>;
pub(crate) type FastHashMap<K, V> = HashMap<K, V, FastBuildHasher>;
pub(crate) type FastHashSet<T> = HashSet<T, FastBuildHasher>;

#[inline]
#[allow(dead_code)]
pub(crate) const fn hash_u64(v: u64) -> u64 {
    v.wrapping_mul(K)
}
