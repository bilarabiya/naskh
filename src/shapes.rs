use std::sync::{Arc, Mutex};

use ab_glyph_rasterizer::{point, Point, Rasterizer};
use hayro_interpret::kurbo::{BezPath, PathEl, Point as Spot, Shape as _};
use rayon::prelude::*;
use rustc_hash::FxHashMap;

pub const SIZE: f32 = 96.0;
pub const SIDE: usize = 28;
pub const TRAITS: usize = 7;
const EDGE: f32 = 0.05;
const WEIGHTS: [f32; TRAITS] = [0.16, 0.22, 0.0, 0.05, 0.05, 0.25, 0.25];
const NEAREST: usize = 400;

pub struct Ink {
    pub data: Vec<u8>,
    pub wide: usize,
    pub tall: usize,
    pub left: i32,
    pub top: i32,
}

#[derive(Clone)]
pub struct Form {
    pub soft: Vec<f32>,
    pub traits: [f32; TRAITS],
    pub full: f32,
}

pub fn draw(outline: &BezPath) -> Option<Ink> {
    let bounds = outline.bounding_box();
    let scale = f64::from(SIZE) / 1000.0;
    let (left, right) = ((bounds.x0 * scale).floor(), (bounds.x1 * scale).ceil());
    let (low, top) = ((bounds.y0 * scale).floor(), (bounds.y1 * scale).ceil());
    let (wide, tall) = (right - left, top - low);
    if !(1.0..4000.0).contains(&wide) || !(1.0..4000.0).contains(&tall) {
        return None;
    }
    let (wide, tall) = (wide as usize, tall as usize);
    let at = |p: Spot| point((p.x * scale - left) as f32, (top - p.y * scale) as f32);
    let mut sheet = Rasterizer::new(wide, tall);
    let (mut start, mut last): (Point, Point) = (point(0.0, 0.0), point(0.0, 0.0));
    for element in outline.elements() {
        match *element {
            PathEl::MoveTo(p) => {
                if last != start {
                    sheet.draw_line(last, start);
                }
                (start, last) = (at(p), at(p));
            }
            PathEl::LineTo(p) => {
                sheet.draw_line(last, at(p));
                last = at(p);
            }
            PathEl::QuadTo(a, p) => {
                sheet.draw_quad(last, at(a), at(p));
                last = at(p);
            }
            PathEl::CurveTo(a, b, p) => {
                sheet.draw_cubic(last, at(a), at(b), at(p));
                last = at(p);
            }
            PathEl::ClosePath => {
                if last != start {
                    sheet.draw_line(last, start);
                }
                last = start;
            }
        }
    }
    if last != start {
        sheet.draw_line(last, start);
    }
    let mut data = vec![0; wide * tall];
    sheet.for_each_pixel(|n, much| data[n] = (much * 256.0).min(255.0) as u8);
    Some(Ink { data, wide, tall, left: left as i32, top: top as i32 })
}

pub fn joined(parts: &[(&Ink, i32, i32)]) -> Ink {
    let left = parts.iter().map(|(ink, right, _)| ink.left + right).min().unwrap();
    let end = parts.iter().map(|(ink, right, _)| ink.left + right + ink.wide as i32).max().unwrap();
    let top = parts.iter().map(|(ink, _, up)| ink.top + up).max().unwrap();
    let low = parts.iter().map(|(ink, _, up)| ink.top + up - ink.tall as i32).min().unwrap();
    let (wide, tall) = ((end - left) as usize, (top - low) as usize);
    let mut data = vec![0u8; wide * tall];
    for (ink, right, up) in parts {
        let (row, col) = ((top - ink.top - up) as usize, (ink.left + right - left) as usize);
        for y in 0..ink.tall {
            for x in 0..ink.wide {
                let place = &mut data[(row + y) * wide + col + x];
                *place = (*place).max(ink.data[y * ink.wide + x]);
            }
        }
    }
    Ink { data, wide, tall, left, top }
}

pub fn picture(ink: &Ink, advance: f32) -> Option<Form> {
    let (mut rows, mut cols) = ((usize::MAX, 0), (usize::MAX, 0));
    for (n, _) in ink.data.iter().enumerate().filter(|(_, v)| **v > 90) {
        let (y, x) = (n / ink.wide, n % ink.wide);
        rows = (rows.0.min(y), rows.1.max(y + 1));
        cols = (cols.0.min(x), cols.1.max(x + 1));
    }
    if rows.1 == 0 {
        return None;
    }
    let (height, width) = (rows.1 - rows.0, cols.1 - cols.0);
    let part: Vec<f32> =
        (0..height * width).map(|n| f32::from(ink.data[(rows.0 + n / width) * ink.wide + cols.0 + n % width]) / 255.0).collect();
    let scale = (SIDE - 4) as f64 / height.max(width) as f64;
    let fit = |n: usize| ((n as f64 * scale).round_ties_even() as usize).max(1);
    let (tall, wide) = (fit(height), fit(width));
    let small = shrink(&part, height, width, tall, wide);
    let mut sheet = vec![0f32; (SIDE + 2) * (SIDE + 2)];
    let (down, over) = ((SIDE - tall) / 2 + 1, (SIDE - wide) / 2 + 1);
    for y in 0..tall {
        for x in 0..wide {
            sheet[(down + y) * (SIDE + 2) + over + x] = small[y * wide + x] as f32;
        }
    }
    let mut soft = vec![0f32; SIDE * SIDE];
    let along = |y: usize, x: usize| {
        let at = |y: usize| sheet[y * (SIDE + 2) + x];
        (at(y) + 2.0 * at(y + 1) + at(y + 2)) / 4.0
    };
    for y in 0..SIDE {
        for x in 0..SIDE {
            soft[y * SIDE + x] = (along(y, x) + 2.0 * along(y, x + 1) + along(y, x + 2)) / 4.0;
        }
    }
    let norm = soft.iter().map(|v| v * v).sum::<f32>().sqrt() + 1e-6;
    soft.iter_mut().for_each(|v| *v /= norm);
    let below = rows.1 as i32 - ink.top;
    let (start, end) = (ink.left + cols.0 as i32, ink.left + cols.1 as i32);
    let dark: Vec<bool> = part.iter().map(|v| *v > 0.4).collect();
    let (over, under) = dots(&dark, width);
    let near = |far: f32| f32::from(u8::from(far < EDGE * SIZE * 0.6));
    let traits = [
        (width as f64 / height as f64).ln() as f32,
        below as f32 / height as f32,
        height as f32 / SIZE,
        near(start as f32),
        near(advance * SIZE - end as f32),
        over,
        under,
    ];
    let full = dark.iter().filter(|v| **v).count() as f32 / dark.len() as f32;
    Some(Form { soft, traits, full })
}

fn shrink(part: &[f32], height: usize, width: usize, tall: usize, wide: usize) -> Vec<f64> {
    let row = width + 1;
    let mut total = vec![0f64; (height + 1) * row];
    for y in 0..height {
        let mut sum = 0.0;
        for x in 0..width {
            sum += f64::from(part[y * width + x]);
            total[(y + 1) * row + x + 1] = total[y * row + x + 1] + sum;
        }
    }
    let cuts = |most: usize, steps: usize| -> Vec<(usize, f64)> {
        (0..=steps)
            .map(|n| {
                let at = most as f64 * n as f64 / steps as f64;
                let whole = (at as usize).min(most - 1);
                (whole, at - whole as f64)
            })
            .collect()
    };
    let (ys, xs) = (cuts(height, tall), cuts(width, wide));
    let at = |(y, fy): (usize, f64), (x, fx): (usize, f64)| {
        let get = |y: usize, x: usize| total[y * row + x];
        get(y, x) * (1.0 - fy) * (1.0 - fx)
            + get(y + 1, x) * fy * (1.0 - fx)
            + get(y, x + 1) * (1.0 - fy) * fx
            + get(y + 1, x + 1) * fy * fx
    };
    let share = (tall * wide) as f64 / (height * width) as f64;
    let mut out = Vec::with_capacity(tall * wide);
    for y in 0..tall {
        for x in 0..wide {
            out.push((at(ys[y + 1], xs[x + 1]) - at(ys[y], xs[x + 1]) - at(ys[y + 1], xs[x]) + at(ys[y], xs[x])) * share);
        }
    }
    out
}

fn blobs(dark: &[bool], width: usize) -> Vec<Vec<(usize, usize)>> {
    let height = dark.len() / width;
    let (mut seen, mut found) = (vec![false; dark.len()], Vec::new());
    for n in 0..dark.len() {
        if !dark[n] || seen[n] {
            continue;
        }
        let (mut stack, mut place) = (vec![(n / width, n % width)], Vec::new());
        seen[n] = true;
        while let Some((y, x)) = stack.pop() {
            place.push((y, x));
            let around = [(y + 1, x), (y.wrapping_sub(1), x), (y, x + 1), (y, x.wrapping_sub(1))];
            for (r, c) in around {
                if r < height && c < width && dark[r * width + c] && !seen[r * width + c] {
                    seen[r * width + c] = true;
                    stack.push((r, c));
                }
            }
        }
        found.push(place);
    }
    found
}

fn dots(dark: &[bool], width: usize) -> (f32, f32) {
    let mut pieces: Vec<(usize, f64)> =
        blobs(dark, width).iter().map(|p| (p.len(), p.iter().map(|(y, _)| *y as f64).sum::<f64>() / p.len() as f64)).collect();
    pieces.sort_by(|a, b| b.partial_cmp(a).unwrap());
    let Some(&(area, body)) = pieces.first() else { return (0.0, 0.0) };
    let small = pieces[1..].iter().filter(|p| p.0 as f64 > 0.004 * dark.len() as f64);
    let (mut over, mut under) = (0, 0);
    small.for_each(|p| *(if p.1 < body { &mut over } else { &mut under }) += p.0);
    ((over as f64 / area as f64) as f32, (under as f64 / area as f64) as f32)
}

pub fn dotted(ink: &Ink) -> bool {
    if ink.data.len() > 3600 {
        return false;
    }
    let dark: Vec<bool> = ink.data.iter().map(|v| *v > 90).collect();
    let found: Vec<_> = blobs(&dark, ink.wide).into_iter().filter(|p| p.len() > 6).collect();
    let round = |place: &Vec<(usize, usize)>| {
        let ends = |pick: fn(&(usize, usize)) -> usize| (place.iter().map(pick).min().unwrap(), place.iter().map(pick).max().unwrap());
        let (rows, cols) = (ends(|p| p.0), ends(|p| p.1));
        let (tall, wide) = ((rows.1 - rows.0 + 1) as f64, (cols.1 - cols.0 + 1) as f64);
        let centre = ((rows.0 + rows.1) / 2, (cols.0 + cols.1) / 2);
        0.6 < wide / tall && wide / tall < 1.7 && place.len() as f64 >= 0.45 * tall * wide && place.contains(&centre)
    };
    (1..4).contains(&found.len()) && found.iter().all(round)
}

pub fn floating(form: &Form) -> bool {
    form.traits[2] < 0.35 && (form.traits[1] < -1.1 || form.traits[1] > 1.3)
}

pub fn stretch(form: &Form) -> bool {
    let t = &form.traits;
    form.full > 0.9 && t[2] < 0.16 && t[0] > -0.6 && t[3] > 0.0 && t[4] > 0.0 && t[5] == 0.0 && t[6] == 0.0
}

pub fn full_stop(form: &Form) -> bool {
    let t = &form.traits;
    form.full > 0.7 && t[0].abs() < 0.35 && t[1].abs() < 0.3 && t[2] < 0.2 && t[5] == 0.0 && t[6] == 0.0
}

pub const PARTS: usize = 256;
pub const STEP: f32 = 0.01;
const FINE: f32 = 8192.0;
const FEW: usize = 64;
const SLACK: f32 = 1e-4;

pub struct Library {
    pub texts: Vec<String>,
    pub basis: Vec<f32>,
    pub pictures: Vec<i8>,
    pub traits: Vec<[f32; TRAITS]>,
    pub labels: Vec<u8>,
    pub rests: Vec<f32>,
    pub heads: Vec<i8>,
    pub met: Mutex<FxHashMap<Vec<i32>, Arc<Vec<f32>>>>,
    pub digits: Vec<i8>,
    pub digit_traits: Vec<[f32; TRAITS]>,
    pub digit_places: Vec<u8>,
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0f32; 16];
    for (x, y) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
        for n in 0..16 {
            sums[n] += x[n] * y[n];
        }
    }
    sums.iter().sum()
}

fn alike<const N: usize>(picture: &[i8], parts: &[i16]) -> f32 {
    let (picture, parts): (&[i8; N], &[i16; N]) = (picture.try_into().unwrap(), parts.try_into().unwrap());
    let sum: i32 = (0..N).map(|n| i32::from(i16::from(picture[n])) * i32::from(parts[n])).sum();
    sum as f32 * (STEP / FINE)
}

pub fn rests(pictures: &[i8]) -> Vec<f32> {
    let rest = |picture: &[i8]| (picture[FEW..].iter().map(|v| i32::from(*v) * i32::from(*v)).sum::<i32>() as f32).sqrt() * STEP;
    pictures.par_chunks_exact(PARTS).map(rest).collect()
}

pub fn heads(pictures: &[i8]) -> Vec<i8> {
    pictures.chunks_exact(PARTS).flat_map(|picture| &picture[..FEW]).copied().collect()
}

fn apart(a: &[f32; TRAITS], b: &[f32; TRAITS]) -> f32 {
    (0..TRAITS).map(|n| (a[n] - b[n]).abs().min(1.0) * WEIGHTS[n]).sum()
}

impl Library {
    pub fn label(&self, text: &str) -> Option<usize> {
        self.texts.iter().position(|t| t == text)
    }

    fn parts_of(&self, form: &Form) -> [i16; PARTS] {
        std::array::from_fn(|n| (dot(&self.basis[n * SIDE * SIDE..][..SIDE * SIDE], &form.soft) * FINE).round() as i16)
    }

    pub fn likeness(&self, form: &Form) -> Arc<Vec<f32>> {
        let soft = self.parts_of(form);
        let key: Vec<i32> = soft.iter().map(|v| i32::from(*v)).chain(form.traits.iter().map(|t| t.to_bits() as i32)).collect();
        if let Some(found) = self.met.lock().unwrap().get(&key) {
            return found.clone();
        }
        let found = Arc::new(self.compare(form, &soft));
        self.met.lock().unwrap().insert(key, found.clone());
        found
    }

    fn compare(&self, form: &Form, soft: &[i16; PARTS]) -> Vec<f32> {
        let own = (soft[FEW..].iter().map(|v| (f32::from(*v) / FINE).powi(2)).sum::<f32>()).sqrt();
        let rough: Vec<f32> =
            self.heads.chunks_exact(FEW).zip(&self.traits).map(|(p, t)| alike::<FEW>(p, &soft[..FEW]) - apart(t, &form.traits)).collect();
        let most = NEAREST.min(rough.len());
        let mut least: Vec<f32> = rough.iter().zip(&self.rests).map(|(rough, rest)| rough - rest * own).collect();
        let bar = *least.select_nth_unstable_by(most - 1, |a, b| b.total_cmp(a)).1 - SLACK;
        let mut near: Vec<(f32, u8)> = (0..rough.len())
            .filter(|n| rough[*n] + self.rests[*n] * own >= bar)
            .map(|n| (alike::<PARTS>(&self.pictures[n * PARTS..][..PARTS], soft) - apart(&self.traits[n], &form.traits), self.labels[n]))
            .collect();
        near.select_nth_unstable_by(most - 1, |a, b| b.0.total_cmp(&a.0));
        let mut best = vec![(f32::NEG_INFINITY, f32::NEG_INFINITY); self.texts.len()];
        for (value, label) in &near[..most] {
            let place = &mut best[*label as usize];
            if *value > place.0 {
                *place = (*value, place.0);
            } else if *value > place.1 {
                place.1 = *value;
            }
        }
        best.iter()
            .map(|(first, second)| match (first.is_finite(), second.is_finite()) {
                (false, _) => -1.0,
                (_, true) => 0.7 * first + 0.3 * second,
                _ => 0.7 * first + 0.3 * (first - 0.1),
            })
            .collect()
    }

    pub fn digit(&self, form: &Form) -> [[f32; 10]; 2] {
        let soft = self.parts_of(form);
        let mut best = [[-1f32; 10]; 2];
        for ((p, t), place) in self.digits.chunks_exact(PARTS).zip(&self.digit_traits).zip(&self.digit_places) {
            let place = &mut best[*place as usize / 10][*place as usize % 10];
            *place = place.max(alike::<PARTS>(p, &soft) - apart(t, &form.traits));
        }
        best
    }
}
