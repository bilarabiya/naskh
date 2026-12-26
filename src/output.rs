use std::collections::{HashMap, HashSet};

use hayro_interpret::hayro_syntax::Pdf;
use rayon::prelude::*;

use crate::document::{read, Glyph};
use crate::lines::{lines, Line, Word};
use crate::pages::Tell;
use crate::shapes::Library;
use crate::solve::{letters, solve, Reading, CLOSE};
use crate::text::{arabic, compose, digit, latin, letter, plain, value};
use crate::words::Words;

pub const DOUBT: &str = "[؟]";
const ENOUGH: usize = 12;
const RARE: f64 = 3.0;
const RAREST: f64 = -13.0;
const LONGEST: usize = 13;
const LEAN: f64 = 5.0;
const FAR: f64 = 7.0;
const NONE: f64 = -99.0;

pub struct Page<'a> {
    pub glyphs: &'a [Glyph],
    pub readings: &'a [Reading],
    pub known: &'a Words,
}

impl Page<'_> {
    fn reading(&self, at: usize) -> &Reading {
        &self.readings[self.glyphs[at].key]
    }

    pub fn order(&self, line: &Line, mark: bool) -> String {
        let words = self.choose(line);
        let repaired: Vec<Vec<&str>> = words.iter().map(|word| self.repair(word)).collect();
        if line.left {
            return settle_left(&repaired).join(" ");
        }
        let texts: Vec<String> = repaired.iter().map(|parts| compose(&turn(parts).concat())).collect();
        let mut foreign: HashMap<String, String> = HashMap::new();
        for (parts, text) in repaired.iter().zip(&texts) {
            if !arabic(&parts.concat()) {
                foreign.insert(text.clone(), parts.iter().rev().copied().collect());
            }
        }
        let (mut result, mut run): (Vec<String>, Vec<String>) = Default::default();
        for (text, word) in self.mend(&words, texts) {
            let mut shown = digits(&text);
            if mark && self.doubtful(&text, &word) {
                shown += DOUBT;
            }
            if foreign.contains_key(&shown) {
                run.push(shown);
                continue;
            }
            result.extend(settle(std::mem::take(&mut run), &foreign));
            result.push(shown);
        }
        result.extend(settle(run, &foreign));
        brackets(&result.join(" "))
    }

    fn choose<'l>(&self, line: &'l Line) -> Vec<&'l Word> {
        let Some(other) = &line.other else { return line.words.iter().collect() };
        let ends = |words: &[Word]| -> Vec<usize> {
            let sum = |at: &mut usize, word: &Word| {
                *at += word.len();
                Some(*at)
            };
            words.iter().scan(0, sum).collect()
        };
        let sides = [ends(&line.words), ends(other)];
        let shared: HashSet<usize> = sides[0].iter().copied().filter(|end| sides[1].contains(end)).collect();
        let spans = |words: &'l [Word], ends: &[usize]| {
            let (mut spans, mut run) = (Vec::new(), Vec::new());
            for (word, end) in words.iter().zip(ends) {
                run.push(word);
                if shared.contains(end) {
                    spans.push(std::mem::take(&mut run));
                }
            }
            spans
        };
        let lean = if line.squeezed { 0.0 } else { LEAN };
        let rate = |run: &[&Word]| run.iter().map(|word| self.chance(&self.repair(word))).sum::<f64>();
        let both = spans(&line.words, &sides[0]).into_iter().zip(spans(other, &sides[1]));
        both.flat_map(|(first, second)| if first.len() == second.len() || rate(&first) + lean >= rate(&second) { first } else { second })
            .collect()
    }

    fn chance(&self, parts: &[&str]) -> f64 {
        let text = parts.concat();
        let bare = letters(&text);
        if bare.is_empty() {
            return 0.0;
        }
        self.known.get(&bare).unwrap_or_else(|| -13.0 - 2.0 * bare.chars().count() as f64 - 20.0 * f64::from(u8::from(joined(&text))))
    }

    fn repair(&self, word: &Word) -> Vec<&str> {
        let parts: Vec<&str> = word.iter().map(|g| self.reading(*g).text.as_str()).collect();
        let now = self.known.get(&letters(&parts.concat()));
        let mut found: Vec<(f64, Vec<&str>)> = Vec::new();
        for (at, glyph) in word.iter().enumerate() {
            let reading = self.reading(*glyph);
            if reading.second.is_empty() || reading.margin > CLOSE {
                continue;
            }
            let mut other = parts.clone();
            other[at] = &reading.second;
            let bare = letters(&other.concat());
            let count = bare.chars().count();
            if let Some(much) = self.known.get(&bare) {
                if now.map_or(count > 2 && much > RAREST, |now| count > 1 && much > now + FAR) {
                    found.push((much, other));
                }
            }
        }
        found.into_iter().max_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1))).map_or(parts, |f| f.1)
    }

    fn mend(&self, words: &[&Word], texts: Vec<String>) -> Vec<(String, Word)> {
        let mut result: Vec<(String, Word)> = Vec::new();
        let mut edge = 0.0;
        for (word, text) in words.iter().zip(texts) {
            let glyphs = || word.iter().map(|g| &self.glyphs[*g]);
            let start = glyphs().map(|g| g.x + g.width).fold(f64::NEG_INFINITY, f64::max);
            let end = glyphs().map(|g| g.x).fold(f64::INFINITY, f64::min);
            let close = edge - start < 0.2 * self.glyphs[word[0]].size;
            edge = end;
            if let Some(last) = result.last_mut().filter(|_| close) {
                let (before, after) = (plain(&last.0), plain(&text));
                let whole = before.clone() + &after;
                let much = |word: &str| self.known.get(word).unwrap_or(-20.0);
                if whole.chars().all(char::is_alphabetic) && self.known.get(&whole).is_some_and(|m| m > much(&before) + much(&after)) {
                    last.0 += &text;
                    last.1.extend_from_slice(word);
                    continue;
                }
            }
            result.push((text, word.to_vec()));
        }
        result
    }

    fn doubtful(&self, text: &str, word: &Word) -> bool {
        let private = |c: char| ('\u{e000}'..='\u{f8ff}').contains(&c);
        if text.contains('\u{fffd}') || text.contains(private) && arabic(text) {
            return true;
        }
        let bare: String = plain(text).chars().filter(|c| letter(*c)).collect();
        let found: Vec<&Reading> = word.iter().map(|g| self.reading(*g)).collect();
        if found.iter().any(|r| r.changed && !r.text.is_empty() && r.text.chars().all(|c| value(c).is_some())) {
            return true;
        }
        let count = bare.chars().count();
        if count == 0 {
            return false;
        }
        if count == 1 {
            let alone = plain(text).trim_matches(|c| ".,:؛،()".contains(c)).chars().count() == 1;
            return alone && !"وأ".contains(&bare) && found.iter().any(|r| r.weak || r.margin < CLOSE);
        }
        if found.iter().any(|r| r.weak) {
            return true;
        }
        let Some(much) = self.known.get(&bare) else {
            return found.iter().any(|r| r.margin < CLOSE) || count > LONGEST || joined(text);
        };
        (0..found.len()).filter(|at| found[*at].margin < CLOSE).any(|at| {
            let other: String = found.iter().enumerate().map(|(n, r)| if n == at { r.second.as_str() } else { r.text.as_str() }).collect();
            self.known.get(&letters(&other)).unwrap_or(NONE) > much - RARE
        })
    }
}

fn settle_left(words: &[Vec<&str>]) -> Vec<String> {
    let (mut result, mut run): (Vec<String>, Vec<String>) = Default::default();
    for parts in words {
        if arabic(&parts.concat()) {
            let reversed: Vec<&str> = parts.iter().rev().copied().collect();
            run.push(compose(&turn(&reversed).concat()));
            continue;
        }
        result.extend(run.drain(..).rev());
        result.push(parts.concat());
    }
    result.extend(run.into_iter().rev());
    result
}

fn settle(run: Vec<String>, foreign: &HashMap<String, String>) -> Vec<String> {
    let Some(mut first) = run.iter().position(|text| latin(text)) else { return run };
    let end = run.iter().rposition(|text| latin(text)).unwrap() + 1;
    let numbered = |text: &String| text.contains(digit);
    while first > 0 && numbered(&run[first - 1]) {
        first -= 1;
    }
    let mut last = run.len();
    while last > end && !numbered(&run[last - 1]) {
        last -= 1;
    }
    let middle = run[first..last].iter().rev().map(|text| foreign[text].as_str()).collect::<Vec<_>>().join(" ");
    let bare = middle.trim_start_matches(['.', ',', ';', ':']);
    let turned = bare.to_string() + &middle[..middle.len() - bare.len()];
    [&run[..first], &[turned], &run[last..]].concat()
}

fn joined(text: &str) -> bool {
    let bare: Vec<char> = plain(text).chars().filter(|c| arabic(c.encode_utf8(&mut [0; 4]))).collect();
    let all: Vec<char> = text.chars().collect();
    let glued =
        all.windows(3).any(|w| matches!((w[0], w[1]), ('ا', '\u{64b}') | ('\u{64b}', 'ا')) && ('\u{621}'..='\u{64a}').contains(&w[2]));
    bare.iter().rev().skip(1).any(|c| matches!(c, 'ة' | 'ى')) || glued || all.first().is_some_and(|c| digit(*c)) && bare.len() > 1
}

pub fn digits(text: &str) -> String {
    if !text.contains(|c| ('٠'..='٩').contains(&c)) {
        return text.to_string();
    }
    text.chars().map(|c| if c.is_ascii_digit() { char::from_u32(c as u32 + 0x630).unwrap() } else { c }).collect()
}

pub fn brackets(text: &str) -> String {
    let mut all: Vec<char> = text.chars().collect();
    let mut waiting: Vec<char> = Vec::new();
    for at in 0..all.len() {
        let pair = match all[at] {
            '(' | ')' => ['(', ')'],
            '[' | ']' => ['[', ']'],
            _ => continue,
        };
        let before = at == 0 || all[at - 1].is_whitespace();
        let after = all.get(at + 1).is_none_or(|c| c.is_whitespace());
        let held = waiting.iter().position(|c| *c == pair[0]);
        let opens = if before == after { held.is_none() } else { before };
        if opens {
            waiting.push(pair[0]);
        } else if let Some(held) = held {
            waiting.remove(held);
        }
        all[at] = pair[usize::from(!opens)];
    }
    all.into_iter().collect()
}

pub fn turn<'a>(parts: &[&'a str]) -> Vec<&'a str> {
    let (mut result, mut run): (Vec<&str>, Vec<&str>) = Default::default();
    for (at, part) in parts.iter().enumerate() {
        let after = parts.get(at + 1).and_then(|p| p.chars().next());
        let western = |c: char| digit(c) || c < '\u{250}' && c.is_alphabetic();
        let starts = part.starts_with(digit) || latin(part);
        if starts || !part.is_empty() && !run.is_empty() && "/.,:-_@%".contains(part) && after.is_some_and(western) {
            run.push(part);
            continue;
        }
        result.extend(run.drain(..).rev());
        result.push(part);
    }
    result.extend(run.into_iter().rev());
    result
}

pub type Text = Vec<(usize, Vec<String>)>;

pub fn convert(pdf: &Pdf, pages: Option<&[usize]>, mark: bool, library: &Library, known: &Words) -> Text {
    convert_telling(pdf, pages, mark, library, known, &|_| ())
}

pub fn convert_telling(pdf: &Pdf, pages: Option<&[usize]>, mark: bool, library: &Library, known: &Words, tell: Tell) -> Text {
    let count = pdf.pages().len();
    let wanted: HashSet<usize> = pages.map_or_else(|| (0..count).collect(), |p| p.iter().copied().filter(|n| *n < count).collect());
    let mut wider: Vec<usize> = wanted.iter().copied().collect();
    if let Some(first) = wanted.iter().min().filter(|_| pages.is_some() && wanted.len() < ENOUGH) {
        wider.extend((first.saturating_sub(ENOUGH / 2)..(first + ENOUGH).min(count)).filter(|n| !wanted.contains(n)));
    }
    wider.sort_unstable();
    let mut document = read(pdf, &wider, tell);
    let shapes = &document.shapes;
    let laid: Vec<Vec<Line>> = document.pages.par_iter_mut().map(|glyphs| lines(glyphs, shapes)).collect();
    let words: Vec<Vec<&Glyph>> = laid
        .iter()
        .zip(&document.pages)
        .flat_map(|(page, glyphs)| page.iter().flat_map(|line| &line.words).map(|word| word.iter().map(|g| &glyphs[*g]).collect()))
        .collect();
    let readings = solve(&words, &document.shapes, &document.names, library, known, tell);
    wider
        .par_iter()
        .zip(&laid)
        .zip(&document.pages)
        .filter(|((number, _), _)| wanted.contains(number))
        .map(|((number, page), glyphs)| {
            let place = Page { glyphs, readings: &readings, known };
            (*number, page.iter().map(|line| place.order(line, mark)).collect())
        })
        .collect()
}
