use std::sync::Mutex;

use rayon::prelude::*;

use crate::coder::{fresh, join, split, Coin, Odds, Source, Writer};
use crate::shapes::{heads, rests, Library, PARTS, SIDE, TRAITS};
use crate::words::Words;

const BLOCK: usize = 16;
const GRAIN: f32 = 256.0;
const FIRST: u32 = 0x620;
const HEAPS: usize = 8;

struct Numbers {
    zero: Vec<Odds>,
    sizes: Vec<Odds>,
    tops: Vec<Odds>,
}

impl Numbers {
    fn new(kinds: usize) -> Self {
        Numbers { zero: fresh(kinds), sizes: fresh(kinds * 32), tops: fresh(kinds * 128) }
    }

    fn code(&mut self, coin: &mut impl Coin, kind: usize, value: i32) -> i32 {
        if coin.bit(&mut self.zero[kind], u32::from(value != 0)) == 0 {
            return 0;
        }
        let below = coin.even(1, u32::from(value < 0));
        let size = value.unsigned_abs().wrapping_sub(1);
        let size = coin.number(&mut self.sizes[kind * 32..][..32], &mut self.tops[kind * 128..][..128], size) as i32 + 1;
        if below == 1 {
            -size
        } else {
            size
        }
    }
}

fn block(coin: &mut impl Coin, values: &mut [i8]) {
    let mut numbers = Numbers::new(BLOCK * 6);
    for row in values.chunks_exact_mut(BLOCK) {
        let mut near = 0;
        for (n, value) in row.iter_mut().enumerate() {
            let level = [0, 1, 2, 3, 3, 4, 4, 4, 4].get(near).copied().unwrap_or(5);
            *value = numbers.code(coin, n * 6 + level, i32::from(*value)) as i8;
            near = (near + 2 * value.unsigned_abs() as usize).div_ceil(2);
        }
    }
}

fn columns(all: &[i8], wide: usize, at: usize) -> Vec<i8> {
    all.chunks_exact(wide).flat_map(|row| &row[at..at + BLOCK]).copied().collect()
}

fn pack_grid(all: &[i8], wide: usize) -> Vec<Vec<u8>> {
    let pack = |at: usize| {
        let mut writer = Writer::new();
        block(&mut writer, &mut columns(all, wide, at * BLOCK));
        writer.done()
    };
    (0..wide / BLOCK).into_par_iter().map(pack).collect()
}

fn read_grid(parts: &[&[u8]], rows: usize) -> Vec<i8> {
    let read = |part: &&[u8]| {
        let mut values = vec![0i8; rows * BLOCK];
        block(&mut Source::new(part), &mut values);
        values
    };
    let blocks: Vec<Vec<i8>> = parts.par_iter().map(read).collect();
    let mut all = Vec::with_capacity(rows * parts.len() * BLOCK);
    for row in 0..rows {
        blocks.iter().for_each(|block| all.extend_from_slice(&block[row * BLOCK..][..BLOCK]));
    }
    all
}

type Traits = [f32; TRAITS];

fn sides(coin: &mut impl Coin, traits: &mut [Traits], labels: &mut [u8]) {
    let (mut numbers, mut steps) = (Numbers::new(TRAITS), Numbers::new(1));
    let mut before = 0;
    for (traits, label) in traits.iter_mut().zip(labels) {
        for (n, value) in traits.iter_mut().enumerate() {
            *value = numbers.code(coin, n, (*value * GRAIN).round() as i32) as f32 / GRAIN;
        }
        *label = (before + steps.code(coin, 0, i32::from(*label) - before)) as u8;
        before = i32::from(*label);
    }
}

fn pack_sides(traits: &[Traits], labels: &[u8]) -> Vec<u8> {
    let mut writer = Writer::new();
    sides(&mut writer, &mut traits.to_vec(), &mut labels.to_vec());
    writer.done()
}

fn read_sides(part: &[u8], rows: usize) -> (Vec<Traits>, Vec<u8>) {
    let (mut traits, mut labels) = (vec![[0.0; TRAITS]; rows], vec![0; rows]);
    sides(&mut Source::new(part), &mut traits, &mut labels);
    (traits, labels)
}

struct Spelling {
    shared: Vec<Odds>,
    letters: Vec<Odds>,
    sizes: Vec<Odds>,
    tops: Vec<Odds>,
}

fn spell(coin: &mut impl Coin, words: &mut [(Vec<u8>, u32)]) {
    let mut odds = Spelling { shared: fresh(32 * 32), letters: fresh(64 * 64 * 64), sizes: fresh(32 * 32), tops: fresh(32 * 128) };
    let mut before: Vec<u8> = Vec::new();
    for (word, count) in words {
        let same = before.iter().zip(word.iter()).take_while(|(a, b)| a == b).count().min(31);
        let same = coin.tree(&mut odds.shared[before.len().min(31) * 32..][..32], 5, same as u32) as usize;
        let mut made = before[..same].to_vec();
        loop {
            let back = |n: usize| made.len().checked_sub(n).map_or(0, |at| made[at] as usize);
            let next = word.get(made.len()).copied().unwrap_or(0);
            let next = coin.tree(&mut odds.letters[(back(2) * 64 + back(1)) * 64..][..64], 6, u32::from(next)) as u8;
            if next == 0 {
                break;
            }
            made.push(next);
        }
        let kind = made.len().min(31);
        *count = coin.number(&mut odds.sizes[kind * 32..][..32], &mut odds.tops[kind * 128..][..128], *count);
        word.clone_from(&made);
        before = made;
    }
}

fn number(bytes: &[u8]) -> usize {
    u32::from_le_bytes(bytes.try_into().unwrap()) as usize
}

pub fn pack(library: &Library, basis: &[f32], words: &[(String, u32)]) -> Vec<u8> {
    let mut parts = vec![library.texts.join("\n").into_bytes()];
    let most: Vec<f32> = basis.chunks_exact(SIDE * SIDE).map(|row| row.iter().fold(0f32, |m, v| m.max(v.abs()))).collect();
    let rows = basis.chunks_exact(SIDE * SIDE).zip(&most);
    let small: Vec<i8> = rows.flat_map(|(row, most)| row.iter().map(move |v| (v / most * 127.0).round() as i8)).collect();
    parts.push(most.iter().flat_map(|v| v.to_le_bytes()).collect());
    parts.extend(pack_grid(&small, SIDE * SIDE));
    let sets = [(&library.pictures, &library.traits, &library.labels), (&library.digits, &library.digit_traits, &library.digit_places)];
    for (pictures, traits, labels) in sets {
        parts.push((labels.len() as u32).to_le_bytes().to_vec());
        parts.push(pack_sides(traits, labels));
        parts.extend(pack_grid(pictures, PARTS));
    }
    let mut spelled: Vec<(Vec<u8>, u32)> =
        words.iter().map(|(word, count)| (word.chars().map(|c| (c as u32 - FIRST) as u8).collect(), *count)).collect();
    spelled.sort();
    for heap in spelled.chunks_mut(words.len().div_ceil(HEAPS)) {
        let mut writer = Writer::new();
        spell(&mut writer, heap);
        parts.push((heap.len() as u32).to_le_bytes().to_vec());
        parts.push(writer.done());
    }
    join(&parts)
}

pub fn library(all: &[u8]) -> Library {
    let parts = split(all);
    let texts = std::str::from_utf8(parts[0]).unwrap().split('\n').map(String::from).collect();
    let most: Vec<f32> = parts[1].chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap()) / 127.0).collect();
    let (blocks, rest) = parts[2..].split_at(SIDE * SIDE / BLOCK);
    let one = 2 + PARTS / BLOCK;
    let set = |rest: &[&[u8]]| {
        let rows = number(rest[0]);
        rayon::join(|| read_grid(&rest[2..one], rows), || read_sides(rest[1], rows))
    };
    let (small, (letters, digits)) =
        rayon::join(|| read_grid(blocks, PARTS), || rayon::join(|| set(&rest[..one]), || set(&rest[one..2 * one])));
    let basis = small.chunks_exact(SIDE * SIDE).zip(&most).flat_map(|(row, most)| row.iter().map(move |v| f32::from(*v) * most)).collect();
    let ((pictures, (traits, labels)), (digits, (digit_traits, digit_places))) = (letters, digits);
    Library {
        rests: rests(&pictures),
        heads: heads(&pictures),
        met: Mutex::default(),
        texts,
        basis,
        pictures,
        traits,
        labels,
        digits,
        digit_traits,
        digit_places,
    }
}

pub fn words(all: &[u8]) -> Words {
    let parts = split(all);
    let heaps: Vec<&[&[u8]]> = parts[parts.len() - 2 * HEAPS..].chunks_exact(2).collect();
    let read = |heap: &&[&[u8]]| {
        let mut words = vec![(Vec::new(), 0); number(heap[0])];
        spell(&mut Source::new(heap[1]), &mut words);
        let text = |word: &[u8]| -> Box<str> { word.iter().map(|c| char::from_u32(u32::from(*c) + FIRST).unwrap()).collect() };
        words.iter().map(|(word, count)| (text(word), *count)).collect::<Vec<_>>()
    };
    Words::new(heaps.par_iter().map(read).collect::<Vec<_>>().into_iter().flatten())
}
