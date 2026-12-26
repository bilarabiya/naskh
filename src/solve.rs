use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use rayon::prelude::*;
use rustc_hash::FxHashSet;

use crate::document::{Glyph, Shape};
use crate::pages::{Step, Tell};
use crate::shapes::{floating, full_stop, stretch, Form, Library, TRAITS};
use crate::text::{
    arabic, backwards, compose, digit, digits_only, is_mark, letter, letters_of, plain, value, HAMZAS, LETTERS, POINTS, STOPS,
};
use crate::words::Words;

const SHAPE: f64 = 60.0;
const RECORDED: f64 = 6.0;
const FAMILIAR: f64 = 0.8;
const COMMON: f64 = 0.25;
const TRUSTED: f64 = 0.8;
const FIRM: f64 = 40.0;
pub const CLOSE: f64 = 6.0;
const JOINED: f64 = 4.0;
const HONEST: f64 = 80.0;
const PLAIN: f64 = 6.0;
const UNLIKE: f32 = 0.12;
const CHOICES: usize = 14;
const MOST: usize = 400;

#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub text: String,
    pub second: String,
    pub margin: f64,
    pub changed: bool,
    pub weak: bool,
}

pub fn worth(word: &str, known: &Words) -> f64 {
    let bare = word.trim_matches(|c| POINTS.contains(c));
    let count = bare.chars().count();
    if count == 1 && bare.chars().all(letter) && word.contains(['(', ')', '[', ']']) {
        return -9.0;
    }
    if count == 0 {
        return -14.0;
    }
    if bare.chars().any(digit) && !bare.chars().any(letter) {
        return -9.0;
    }
    match known.get(bare) {
        Some(much) => COMMON * much.max(-13.0) - 13.0 * (1.0 - COMMON) + 1.2 * count.min(6) as f64,
        None => -14.0 - 0.9 * count as f64,
    }
}

type Trust = (f64, Option<bool>);

type Counts = HashMap<Vec<usize>, [usize; 3]>;

fn count(words: &[Vec<&Glyph>], shapes: &[Shape], parts: &HashMap<&str, String>, known: &Words) -> Counts {
    let one = |mut counts: Counts, word: &Vec<&Glyph>| {
        if word.iter().any(|g| g.text.contains('\u{fffd}')) {
            return counts;
        }
        let first: String = word.iter().flat_map(|g| parts[&*g.text].chars()).filter(|c| letter(*c)).collect();
        if first.chars().nth(1).is_some() {
            let second: String = word.iter().flat_map(|g| parts[&*g.text].chars().rev()).filter(|c| letter(*c)).collect();
            let mut fonts: Vec<usize> = word.iter().map(|g| shapes[g.key].font).collect();
            fonts.sort_unstable();
            fonts.dedup();
            let place = counts.entry(fonts).or_default();
            place[0] += usize::from(known.has(&first));
            place[1] += usize::from(known.has(&second));
            place[2] += 1;
        }
        counts
    };
    let both = |mut counts: Counts, more: Counts| {
        for (fonts, found) in more {
            let place = counts.entry(fonts).or_default();
            (0..3).for_each(|n| place[n] += found[n]);
        }
        counts
    };
    words.par_iter().fold(Counts::new, one).reduce(Counts::new, both)
}

fn judge(group: &HashSet<usize>, counts: &Counts) -> Option<Trust> {
    let own = counts.iter().filter(|(fonts, _)| fonts.iter().all(|font| group.contains(font)));
    let [straight, turned, total] = own.fold([0; 3], |sum, (_, found)| std::array::from_fn(|n| sum[n] + found[n]));
    (total >= 10).then(|| (straight.max(turned) as f64 / total as f64, (turned != straight).then_some(turned > straight)))
}

#[derive(Default, Clone)]
struct Seen {
    text: Option<String>,
    uses: usize,
    inside: usize,
    beside: usize,
    amid: usize,
    broad: usize,
    following: usize,
    after: usize,
    together: bool,
}

fn look(words: &[Vec<&Glyph>], parts: &HashMap<&str, String>, many: usize) -> (Vec<Seen>, Vec<usize>) {
    let (mut seen, mut order) = (vec![Seen::default(); many], Vec::new());
    for word in words {
        let mut earlier: Option<&Glyph> = None;
        for (at, glyph) in word.iter().enumerate() {
            let one = &mut seen[glyph.key];
            if one.text.is_none() {
                one.text = Some(glyph.text.to_string());
                order.push(glyph.key);
            }
            let (before, after) = (at.checked_sub(1).map(|n| word[n]), word.get(at + 1));
            one.uses += 1;
            one.broad += usize::from(glyph.width > 0.2 * glyph.size);
            one.together |= word.len() > 1;
            one.beside += usize::from(before.is_some_and(|g| arabic(&g.text)) || after.is_some_and(|g| arabic(&g.text)));
            if let (Some(before), Some(after)) = (before, after) {
                one.inside += 1;
                one.amid += usize::from(digits_only(&before.text) && digits_only(&after.text));
            }
            one.following += usize::from(before.is_some_and(|g| matches!(parts[&*g.text].as_str(), "س" | "ش" | "ص" | "ض")));
            one.after += usize::from(earlier.is_some_and(|g| g.text.contains('\u{fffd}')));
            if glyph.width != 0.0 {
                earlier = Some(glyph);
            }
        }
    }
    (seen, order)
}

enum Found {
    Fixed(String, String),
    Open { options: Vec<(String, f64)>, drawn: Arc<Vec<f32>>, wide: bool },
}

fn put(options: &mut Vec<(String, f64)>, form: &str, value: f64) {
    match options.iter_mut().find(|(f, _)| f == form) {
        Some(place) => place.1 = value,
        None => options.push((form.to_string(), value)),
    }
}

fn mark_of(clean: &str) -> &'static str {
    match clean {
        "أ" | "ؤ" | "ئ" => "\u{654}",
        "إ" => "\u{655}",
        "آ" => "\u{653}",
        _ => "",
    }
}

fn consider(shape: &Shape, seen: &Seen, trust: Trust, library: &Library) -> Found {
    let text = seen.text.as_deref().unwrap_or_default();
    let clean = plain(text);
    let fixed = |text: &str| Found::Fixed(text.to_string(), String::new());
    let letters = !clean.is_empty() && clean.chars().all(letter);
    let share = |count: usize, part: f64| count as f64 > part * seen.uses as f64;
    let (level, turned) = trust;
    if !shape.named.is_empty() {
        let named: String = shape.named.chars().filter(|c| *c != '\u{640}').collect();
        let second = shape.form.as_ref().filter(|_| named.chars().count() == 2).map(|form| twin(library, form, &named));
        return Found::Fixed(named, second.unwrap_or_default());
    }
    let dash = matches!(text, "-" | "\u{2013}" | "\u{2014}");
    let tatweel = !text.is_empty() && text.chars().all(|c| c == '\u{640}');
    if clean == "." && shape.form.as_ref().is_some_and(full_stop) {
        return fixed(".");
    }
    if tatweel || shape.form.as_ref().is_some_and(stretch) && !(dash && !share(seen.beside, 0.5)) {
        return fixed("");
    }
    if seen.uses > 2 && share(seen.after, 0.8) && !clean.is_empty() && clean.chars().all(|c| "سشصض".contains(c)) {
        return fixed("");
    }
    let stop = clean.is_empty() || STOPS.contains(clean.as_str());
    let misplaced = stop && seen.inside as f64 - seen.amid as f64 > 0.5 * seen.uses as f64 || stray(text) && share(seen.beside, 0.5);
    let open = letters || misplaced || clean.trim().is_empty() || clean.contains('\u{fffd}');
    let Some(form) = shape.form.as_ref().filter(|_| open) else { return fixed(if letters { &clean } else { text }) };
    let raised = letters && share(seen.broad, 0.5) && level > TRUSTED;
    if is_mark(text) || floating(form) && !raised {
        return fixed(if is_mark(text) {
            text
        } else if level > TRUSTED {
            mark_of(&clean)
        } else {
            ""
        });
    }
    let drawn = library.likeness(form);
    let score: Vec<f64> = drawn.iter().map(|s| f64::from(s * SHAPE as f32)).collect();
    let mut order: Vec<usize> = (0..score.len()).collect();
    order.sort_by(|a, b| score[*b].total_cmp(&score[*a]).then(b.cmp(a)));
    if !letters && !seen.together && !POINTS.contains(library.texts[order[0]].as_str()) {
        return fixed("•");
    }
    let score: Vec<f64> = score.iter().zip(&library.texts).map(|(s, t)| s - JOINED * (t.chars().count() as f64 - 1.0)).collect();
    let near = |at: &usize| drawn[*at] > drawn[order[0]] - UNLIKE || !POINTS.contains(library.texts[*at].as_str());
    let order: Vec<usize> = order.iter().copied().filter(near).collect();
    let mut found: Vec<(String, f64)> = order[..CHOICES].iter().map(|at| (library.texts[*at].clone(), score[*at])).collect();
    let most = |found: &[(String, f64)]| found.iter().map(|f| f.1).fold(f64::NEG_INFINITY, f64::max);
    if !letters && share(seen.following, 0.8) {
        let top = most(&found);
        put(&mut found, "", top);
    }
    let top = most(&found);
    let wide = top < FAMILIAR * SHAPE;
    let mut met: FxHashSet<String> = found.iter().map(|f| f.0.clone()).collect();
    let mut offer = |found: &mut Vec<(String, f64)>, form: &str, value: f64| {
        if !met.contains(form) {
            met.insert(form.to_string());
            found.push((form.to_string(), value));
        }
    };
    if wide {
        for at in &order {
            offer(&mut found, &library.texts[*at], score[*at].max(0.0));
        }
        pairs().for_each(|pair| offer(&mut found, &pair, top - 12.0));
        for (text, value) in &mut found {
            *value = 0.3 * *value - misfit(text, &form.traits);
        }
    }
    if letters {
        let mut held: FxHashSet<&str> = FxHashSet::default();
        for (form, score) in library.texts.iter().zip(&score) {
            if form.chars().count() > clean.chars().count() && form.contains(&clean) {
                offer(&mut found, form, score.max(top - 20.0));
                held.insert(form);
            }
        }
        let score_of = |form: &str| library.label(form).map(|at| score[at]);
        let honest = HONEST * (50.0 * (level - 0.9)).clamp(0.0, 1.0);
        let told = RECORDED * (4.0 * level - 2.0).clamp(0.0, 1.0) + 30.0 * (level - 0.7).max(0.0);
        let reversed = backwards(&clean);
        let trusted = |form: &str| match turned {
            None => true,
            Some(true) => form == reversed,
            Some(false) => form == clean,
        };
        for form in [clean.as_str(), reversed.as_str()].iter().take(if clean == reversed { 1 } else { 2 }) {
            let bonus = if trusted(form) { told + honest } else { 0.0 };
            put(&mut found, form, score_of(form).unwrap_or(top - 8.0).max(top - 14.0) + bonus);
        }
        let pair = held.iter().filter_map(|form| score_of(form)).reduce(f64::max).unwrap_or(-99.0);
        let plainly = score_of(&clean).unwrap_or(pair);
        for (form, value) in &mut found {
            if *form == clean && pair - plainly > PLAIN && pair > 0.75 * SHAPE - JOINED {
                *value -= pair - plainly;
            }
            if held.contains(&form.as_str()) && *form != clean && *form != reversed {
                *value += 0.6 * told + honest;
            }
        }
    }
    Found::Open { options: found, drawn, wide }
}

fn best(options: &[(String, f64)]) -> usize {
    (0..options.len()).rev().max_by(|a, b| options[*a].1.total_cmp(&options[*b].1)).unwrap_or(0)
}

pub fn solve(words: &[Vec<&Glyph>], shapes: &[Shape], names: &[String], library: &Library, known: &Words, tell: Tell) -> Vec<Reading> {
    let mut parts: HashMap<&str, String> = HashMap::new();
    words.iter().flatten().for_each(|g| {
        parts.entry(&*g.text).or_insert_with(|| plain(&g.text));
    });
    let (seen, order) = look(words, &parts, shapes.len());
    let counts = count(words, shapes, &parts, known);
    let judge = |group: HashSet<usize>| judge(&group, &counts);
    let own: Vec<Option<Trust>> = (0..names.len()).into_par_iter().map(|font| judge(HashSet::from([font]))).collect();
    let trust: Vec<Trust> = (0..names.len())
        .into_par_iter()
        .map(|font| own[font].or_else(|| judge((0..names.len()).filter(|n| names[*n] == names[font]).collect())).unwrap_or((0.7, None)))
        .collect();
    let consider = |key: &usize| {
        tell(Step::Shape(order.len()));
        consider(&shapes[*key], &seen[*key], trust[shapes[*key].font], library)
    };
    let considered: Vec<Found> = order.par_iter().map(consider).collect();
    let mut result = vec![Reading::default(); shapes.len()];
    let recorded = |key: usize| seen[key].text.as_deref().unwrap_or_default();
    let changed = |key: usize, text: &str| *text != plain(recorded(key));
    let mut texts: Vec<String> = vec![String::new(); shapes.len()];
    let mut open: HashMap<usize, (Vec<(String, f64)>, Arc<Vec<f32>>, bool)> = HashMap::new();
    for (key, found) in order.iter().copied().zip(considered) {
        match found {
            Found::Fixed(text, second) => {
                let margin = if second.is_empty() { 99.0 } else { CLOSE };
                result[key] = Reading { second, margin, changed: changed(key, &text), weak: false, text: text.clone() };
                texts[key] = text;
            }
            Found::Open { options, drawn, wide } => {
                texts[key] = options[best(&options)].0.clone();
                open.insert(key, (options, drawn, wide));
            }
        }
    }
    let kinds = kinds(words, &texts, &open);
    let mut places: HashMap<usize, Vec<usize>> = HashMap::new();
    for (n, (kind, _)) in kinds.iter().enumerate() {
        let keys: HashSet<usize> = kind.iter().copied().filter(|key| open.contains_key(key)).collect();
        keys.into_iter().for_each(|key| places.entry(key).or_default().push(n));
    }
    let rate = |texts: &[String], key: usize, options: &[(String, f64)], most: usize| -> Vec<f64> {
        let around: Vec<(Vec<String>, f64)> = places
            .get(&key)
            .into_iter()
            .flatten()
            .take(most)
            .map(|place| {
                let (kind, weight) = &kinds[*place];
                let parts = kind.split(|k| *k == key).map(|part| part.iter().map(|k| texts[*k].as_str()).collect());
                (parts.collect(), *weight)
            })
            .collect();
        let score = |(form, base): &(String, f64)| {
            let mut line = String::new();
            let mut total = *base;
            for (parts, weight) in &around {
                line.clear();
                line.push_str(&parts[0]);
                parts[1..].iter().for_each(|part| line.extend([form.as_str(), part]));
                total += weight * if line.contains(HAMZAS) { worth(&compose(&line), known) } else { worth(&line, known) };
            }
            total
        };
        options.par_iter().map(score).collect()
    };
    let mut sorted: Vec<usize> = order.iter().copied().filter(|key| open.contains_key(key)).collect();
    sorted.sort_by_key(|key| std::cmp::Reverse(seen[*key].uses));
    let mut margins: HashMap<usize, (f64, String)> = HashMap::new();
    for _ in 0..8 {
        let mut moved = false;
        for key in &sorted {
            let (options, _, wide) = open.get_mut(key).unwrap();
            if *wide && options.len() > 60 {
                let scores = rate(&texts, *key, options, 40);
                let mut ranked: Vec<usize> = (0..options.len()).collect();
                ranked.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
                *options = ranked[..CHOICES].iter().map(|n| options[*n].clone()).collect();
            }
            let mut scored: Vec<(f64, &str)> =
                rate(&texts, *key, options, MOST).into_iter().zip(options.iter().map(|o| o.0.as_str())).collect();
            scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(a.1)));
            margins.insert(*key, scored.get(1).map_or((99.0, String::new()), |next| (scored[0].0 - next.0, next.1.to_string())));
            if scored[0].1 != texts[*key] {
                texts[*key] = scored[0].1.to_string();
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    for key in &sorted {
        let text = std::mem::take(&mut texts[*key]);
        let (margin, second) = margins.remove(key).unwrap();
        let drawn = &open[key].1;
        let shown = library.label(&text).map_or(-9.0, |at| drawn[at]);
        let most = drawn.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let changed = changed(*key, &text);
        let weak = (changed || trust[shapes[*key].font].0 < 0.9) && shown < (most - UNLIKE).max(0.7) && margin < FIRM;
        result[*key] = Reading { text, second, margin, changed, weak };
    }
    numerals(shapes, &order, recorded, library, &mut result);
    result
}

fn kinds<T>(words: &[Vec<&Glyph>], texts: &[String], open: &HashMap<usize, T>) -> Vec<(Vec<usize>, f64)> {
    let (mut at, mut found): (HashMap<Vec<usize>, usize>, Vec<(Vec<usize>, usize)>) = Default::default();
    let bare = |key: &usize| !open.contains_key(key) && !arabic(&texts[*key]);
    for word in words {
        let keys: Vec<usize> = word.iter().filter(|g| !is_mark(&g.text)).map(|g| g.key).collect();
        if !keys.iter().any(|key| open.contains_key(key)) {
            continue;
        }
        let first = keys.iter().position(|key| !bare(key)).unwrap_or(keys.len());
        let last = keys.iter().rposition(|key| !bare(key)).map_or(first, |n| n + 1);
        let kind = keys[first..last].to_vec();
        if kind.is_empty() {
            continue;
        }
        let place = *at.entry(kind.clone()).or_insert_with(|| {
            found.push((kind, 0));
            found.len() - 1
        });
        found[place].1 += 1;
    }
    found.into_iter().map(|(kind, count)| (kind, 1.0 + (count as f64).ln())).collect()
}

pub fn numerals<'a>(shapes: &[Shape], order: &[usize], recorded: impl Fn(usize) -> &'a str, library: &Library, result: &mut [Reading]) {
    let mut fonts: HashMap<usize, Vec<(usize, char, [[f32; 10]; 2])>> = HashMap::new();
    for key in order {
        let mut text = recorded(*key).chars();
        if let (Some(c), None, Some(form)) = (text.next(), text.next(), &shapes[*key].form) {
            if value(c).is_some() {
                fonts.entry(shapes[*key].font).or_default().push((*key, c, library.digit(form)));
            }
        }
    }
    let top = |row: &[f32; 10]| row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    for found in fonts.values() {
        let sum = |kind: usize| found.iter().map(|f| f64::from(top(&f.2[kind]))).sum::<f64>();
        let kind = usize::from(sum(1) > sum(0));
        for (key, c, score) in found {
            let old = value(*c).unwrap();
            let new = (0..10).rev().max_by(|a, b| score[kind][*a].total_cmp(&score[kind][*b])).unwrap();
            let most = score[0][old as usize].max(score[1][old as usize]);
            if new as u32 != old && score[kind][new] > 0.8 && score[kind][new] - most > 0.1 {
                let text = char::from_u32(*c as u32 - old + new as u32).unwrap().to_string();
                result[*key] = Reading { text, second: c.to_string(), margin: 0.0, changed: true, weak: true };
            }
        }
    }
}

pub fn stray(text: &str) -> bool {
    let odd = |c: char| c == '\u{2014}' || c.is_ascii_alphabetic() || ('\u{a1}'..='\u{ff}').contains(&c) && !"«»°±·×÷".contains(c);
    !text.is_empty() && text.chars().all(odd)
}

fn twin(library: &Library, form: &Form, text: &str) -> String {
    let score = library.likeness(form);
    let own = library.label(text).map_or(1.0, |at| score[at]);
    let near = score.iter().zip(&library.texts).filter(|(v, t)| t.chars().count() == 2 && *t != text && **v > own - 0.06);
    near.max_by(|a, b| a.0.total_cmp(b.0).then(a.1.cmp(b.1))).map(|f| f.1.clone()).unwrap_or_default()
}

fn pairs() -> impl Iterator<Item = String> {
    let firsts = LETTERS.chars().filter(|c| !"اأإآدذرزوؤةىء".contains(*c));
    firsts.flat_map(|a| LETTERS.chars().filter(|c| *c != 'ء').map(move |b| String::from_iter([a, b])))
}

pub fn misfit(form: &str, traits: &[f32; TRAITS]) -> f64 {
    let above = form.contains(|c| "أآؤئتثخذزشضظغفقنة".contains(c));
    let below = form.contains(|c| "إبجي".contains(c));
    7.0 * f64::from(u8::from((traits[5] > 0.025) != above)) + 7.0 * f64::from(u8::from((traits[6] > 0.025) != below))
}

pub fn letters(text: &str) -> String {
    letters_of(&compose(text))
}
