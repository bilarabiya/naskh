use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use hayro_interpret::hayro_syntax::Pdf;
use rayon::prelude::*;

use crate::pages::{self, Code, Drawing, Tell};
use crate::shapes::{dotted, draw, floating, joined, picture, Form, Ink};
use crate::text::{combining, is_mark, simple, HAMZAS};

#[derive(Clone, Debug)]
pub struct Glyph {
    pub key: usize,
    pub text: Arc<str>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub size: f64,
    pub order: usize,
}

#[derive(Default)]
pub struct Shape {
    pub font: usize,
    pub form: Option<Form>,
    pub empty: bool,
    pub named: String,
    pub middle: f64,
    pub advance: f64,
    pub ink: Option<Ink>,
}

#[derive(Default)]
pub struct Document {
    pub pages: Vec<Vec<Glyph>>,
    pub shapes: Vec<Shape>,
    pub names: Vec<String>,
}

fn shape(drawing: &Drawing) -> Shape {
    let named = if drawing.told { drawing.named.clone() } else { String::new() };
    let plain = Shape { named: drawing.named.clone(), advance: drawing.advance, ..Shape::default() };
    let Some(outline) = &drawing.outline else { return Shape { named, ..plain } };
    let Some(ink) = draw(outline) else { return Shape { empty: !drawing.told, named, ..plain } };
    let middle = (f64::from(ink.left) + ink.wide as f64 / 2.0) / 96.0;
    Shape { form: picture(&ink, drawing.advance as f32), middle, ink: Some(ink), ..plain }
}

fn hamza(text: &str) -> bool {
    let mut all = text.chars();
    all.next().is_some_and(|c| HAMZAS.contains(&c)) && all.next().is_none()
}

fn last(text: &str) -> Option<char> {
    simple(text).chars().last()
}

pub fn read(pdf: &Pdf, chosen: &[usize], tell: Tell) -> Document {
    let found = pages::read(pdf, chosen, tell);
    let (mut ids, mut fonts, mut order): (HashMap<Code, usize>, HashMap<u128, usize>, Vec<&Drawing>) = Default::default();
    let mut document = Document::default();
    let mut owners = Vec::new();
    for page in &found.pages {
        for letter in page {
            ids.entry(letter.code).or_insert_with(|| {
                let drawing = &found.drawings[&letter.code];
                order.push(drawing);
                owners.push(*fonts.entry(letter.code.font).or_insert_with(|| {
                    document.names.push(drawing.font.clone());
                    document.names.len() - 1
                }));
                order.len() - 1
            });
        }
    }
    document.shapes = order.par_iter().map(|drawing| shape(drawing)).collect();
    document.shapes.iter_mut().zip(owners).for_each(|(shape, font)| shape.font = font);
    let mut gatherer = Gatherer { round: HashMap::new(), made: HashMap::new() };
    let mut texts: HashMap<&str, Arc<str>> = HashMap::new();
    for page in found.pages {
        let mut glyphs = Vec::with_capacity(page.len());
        for letter in &page {
            let key = ids[&letter.code];
            let told = order[key].text.as_str();
            let shape = &document.shapes[key];
            let wide = letter.width < 0.02 * letter.size;
            let (x, width) = if wide { (letter.x + shape.middle * letter.size, 0.0) } else { (letter.x, letter.width) };
            let solid = shape.form.as_ref().is_some_and(|form| !floating(form));
            let text = if solid && is_mark(told) && shape.advance > 0.2 { "" } else { told };
            let text = texts.entry(text).or_insert_with(|| Arc::from(text)).clone();
            glyphs.push(Glyph { key, text, x, y: letter.y, width, size: letter.size, order: glyphs.len() });
        }
        let places: Vec<(f64, f64)> = page.iter().map(|l| l.place).collect();
        let glyphs = gatherer.gather(&mut document.shapes, glyphs, &places);
        document.pages.push(glyphs);
    }
    document
}

type Placed = Vec<(usize, i32, i32)>;

struct Gatherer {
    round: HashMap<usize, bool>,
    made: HashMap<(usize, Placed), usize>,
}

impl Gatherer {
    fn gather(&mut self, shapes: &mut Vec<Shape>, mut glyphs: Vec<Glyph>, places: &[(f64, f64)]) -> Vec<Glyph> {
        let mut pieces: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for at in 0..glyphs.len() {
            if self.loose(shapes, &glyphs[at]) {
                if let Some(body) = self.body(shapes, &glyphs, places, at) {
                    pieces.entry(body).or_default().push(at);
                }
            }
        }
        if pieces.is_empty() {
            return glyphs;
        }
        let taken: HashSet<usize> = pieces.values().flatten().copied().collect();
        let broken: HashSet<usize> = pieces.keys().map(|at| shapes[glyphs[*at].key].font).collect();
        for (at, group) in &pieces {
            let (x, y) = places[*at];
            let size = glyphs[*at].size;
            let step = |far: f64| (far / size * 24.0).round_ties_even() as i32;
            let mut placed: Placed = group.iter().map(|p| (glyphs[*p].key, step(places[*p].0 - x), step(places[*p].1 - y))).collect();
            placed.sort();
            let marks: String = group.iter().filter(|p| hamza(&glyphs[**p].text)).map(|p| &*glyphs[*p].text).collect();
            let text = crate::text::compose(&(simple(&glyphs[*at].text) + &marks));
            let dots = group.iter().any(|p| !hamza(&glyphs[*p].text));
            let many = text.chars().count();
            let bodies = |c: char| "احدرسصطعىه".contains(c);
            let bad = many == 0
                || text == "\0"
                || many != 1 && !["لأ", "لإ", "لآ"].contains(&text.as_str())
                || text.chars().last().is_some_and(combining)
                || dots && text.chars().all(bodies);
            let key = glyphs[*at].key;
            let new = *self.made.entry((key, placed)).or_insert_with_key(|(_, placed)| {
                let own = &shapes[key];
                let mut parts = vec![(own.ink.as_ref().unwrap(), 0, 0)];
                parts.extend(placed.iter().map(|(p, right, up)| (shapes[*p].ink.as_ref().unwrap(), right * 4, up * 4)));
                let form = picture(&joined(&parts), own.advance as f32);
                shapes.push(Shape { font: own.font, form, advance: own.advance, ..Shape::default() });
                shapes.len() - 1
            });
            glyphs[*at].key = new;
            glyphs[*at].text = Arc::from(if bad { "" } else { &text });
        }
        for glyph in &mut glyphs {
            if broken.contains(&shapes[glyph.key].font) && glyph.text.chars().count() == 1 {
                let text = simple(&glyph.text);
                if text != *glyph.text {
                    glyph.text = Arc::from(text);
                }
            }
        }
        glyphs.into_iter().enumerate().filter(|(at, _)| !taken.contains(at)).map(|(_, glyph)| glyph).collect()
    }

    fn loose(&mut self, shapes: &[Shape], glyph: &Glyph) -> bool {
        let shape = &shapes[glyph.key];
        let Some(form) = &shape.form else { return false };
        let bare = glyph.text.trim_matches(['\0', ' ']).is_empty();
        if glyph.width != 0.0 || !bare && !hamza(&glyph.text) {
            return false;
        }
        let round = self.round.entry(glyph.key).or_insert_with(|| hamza(&glyph.text) || shape.ink.as_ref().is_some_and(dotted));
        *round || floating(form)
    }

    fn body(&self, shapes: &[Shape], glyphs: &[Glyph], places: &[(f64, f64)], at: usize) -> Option<usize> {
        let piece = &glyphs[at];
        let font = shapes[piece.key].font;
        let slack = |g: &Glyph| 0.05 * g.size;
        let mut fits: Vec<&Glyph> = glyphs[at.saturating_sub(6)..(at + 7).min(glyphs.len())]
            .iter()
            .filter(|g| shapes[g.key].font == font && g.width != 0.0 && shapes[g.key].form.is_some())
            .filter(|g| (places[g.order].1 - places[at].1).abs() < piece.size)
            .filter(|g| g.x - slack(g) <= piece.x && piece.x <= g.x + g.width + slack(g))
            .collect();
        if hamza(&piece.text) {
            let carrying: Vec<&Glyph> = fits.iter().copied().filter(|g| last(&g.text).is_none_or(|c| "اويى".contains(c))).collect();
            if !carrying.is_empty() {
                fits = carrying;
            }
        } else if !self.round[&piece.key] {
            fits.retain(|g| last(&g.text) == Some('ا'));
        }
        let far = |g: &Glyph| (g.x + g.width / 2.0 - piece.x).abs();
        fits.into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).map(|g| g.order)
    }
}
