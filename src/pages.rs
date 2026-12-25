use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

use hayro_interpret::font::{Glyph, GlyphRun, OutlineGlyph};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::page::{Page, Rotation};
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::kurbo::{Affine, BezPath, Rect};
use hayro_interpret::{
    interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache,
    InterpreterSettings, RenderContent, SoftMask,
};
use rayon::prelude::*;
use siphasher::sip128::{Hasher128, SipHasher13};
use skrifa::raw::TableProvider;
use skrifa::FontRef;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Code {
    pub font: u128,
    pub code: u32,
    pub look: u64,
}

#[derive(Clone, Debug)]
pub struct Letter {
    pub code: Code,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub size: f64,
    pub place: (f64, f64),
}

pub struct Drawing {
    pub text: String,
    pub outline: Option<BezPath>,
    pub advance: f64,
    pub named: String,
    pub font: String,
}

#[derive(Default)]
pub struct Found {
    pub pages: Vec<Vec<Letter>>,
    pub drawings: HashMap<Code, Drawing>,
}

fn text_of(found: Option<BfString>) -> String {
    let text = match found {
        Some(BfString::Char(c)) => c.to_string(),
        Some(BfString::String(s)) => s.to_string(),
        None => String::new(),
    };
    if text.contains(|c| matches!(c, '\u{e000}'..='\u{efff}' | '\u{f100}'..='\u{f8ff}')) {
        String::new()
    } else {
        text
    }
}

const GUESSES: [(u32, &str); 5] = [(0xa4, "⁄"), (0xa8, "¤"), (0xb4, "·"), (0xb8, "‚"), (0xb9, "„")];

fn unguessed(text: String, code: u32) -> String {
    if GUESSES.iter().any(|(at, guess)| *at == code && *guess == text) {
        return char::from_u32(code).into_iter().collect();
    }
    text
}

type Borrowed = Arc<Mutex<HashSet<u128>>>;

#[derive(Default)]
struct Shared {
    borrowed: Borrowed,
    names: Mutex<HashMap<u128, Arc<Known>>>,
    drawings: Mutex<HashMap<Code, Drawing>>,
}

fn settings(borrowed: &Borrowed) -> InterpreterSettings {
    let mut settings = InterpreterSettings { render_content: RenderContent::PAGE, ..InterpreterSettings::default() };
    let (ready, borrowed) = (settings.font_resolver.clone(), borrowed.clone());
    settings.font_resolver = Arc::new(move |query| {
        let (data, index) = ready(query)?;
        let mut state = SipHasher13::new();
        (data.as_ref().as_ref(), index).hash(&mut state);
        borrowed.lock().unwrap().insert(state.finish128().as_u128());
        Some((data, index))
    });
    settings
}

#[derive(Default)]
struct Known {
    name: String,
    letters: HashMap<u32, String>,
    outlined: bool,
}

struct Collector<'s> {
    shared: &'s Shared,
    letters: Vec<Letter>,
    names: HashMap<u128, Arc<Known>>,
    drawn: HashSet<Code>,
    last: Vec<(Affine, u32)>,
}

fn own_names(font: &FontRef) -> HashMap<u32, String> {
    let mut found: HashMap<u32, String> = HashMap::new();
    let Ok(cmap) = font.cmap() else { return found };
    for record in cmap.encoding_records() {
        if !matches!((record.platform_id() as u16, record.encoding_id()), (0, _) | (3, 0 | 1 | 10)) {
            continue;
        }
        let Ok(table) = record.subtable(cmap.offset_data()) else { continue };
        for part in [0x0620..=0x06ff, 0xfb50..=0xfdfb, 0xfe80..=0xfefcu32] {
            for code in part {
                let Some(glyph) = table.map_codepoint(code).map(|g| g.to_u32()).filter(|g| *g != 0) else { continue };
                if code > 0xfb00 || !found.contains_key(&glyph) {
                    found.insert(glyph, char::from_u32(code).into_iter().nfkc().filter(|c| *c != ' ').collect());
                }
            }
        }
    }
    found
}

impl Collector<'_> {
    fn known(&mut self, font: u128, glyph: &OutlineGlyph) -> Arc<Known> {
        let make = || {
            let Some(data) = glyph.font_data() else { return Known { name: font.to_string(), ..Known::default() } };
            let name = data.postscript_name.clone().unwrap_or_else(|| font.to_string());
            let name = name.rsplit('+').next().unwrap_or_default().to_string();
            match FontRef::new(data.data.as_ref().as_ref()) {
                Ok(font) if font.glyf().is_ok() => Known { name, letters: own_names(&font), outlined: true },
                _ => Known { name, ..Known::default() },
            }
        };
        let shared = &self.shared.names;
        self.names.entry(font).or_insert_with(|| shared.lock().unwrap().entry(font).or_insert_with(|| Arc::new(make())).clone()).clone()
    }

    fn drawing(&mut self, font: u128, glyph: Option<&OutlineGlyph>, advance: f64) -> Drawing {
        let Some(glyph) = glyph else {
            return Drawing { text: String::new(), outline: None, advance, named: String::new(), font: "3".into() };
        };
        let own = glyph.glyph_id().to_u32() != 0 && !self.shared.borrowed.lock().unwrap().contains(&font);
        let known = self.known(font, glyph);
        let named = known.letters.get(&glyph.glyph_id().to_u32()).cloned().unwrap_or_default();
        Drawing { text: String::new(), outline: own.then(|| glyph.outline()), advance, named, font: known.name.clone() }
    }
}

impl<'a> Device<'a> for Collector<'_> {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        let here: Vec<(Affine, u32)> = run.glyphs().iter().map(|g| (props.transform * g.transform(), g.char_code())).collect();
        if matches!(mode, DrawMode::Stroke(_)) && here == self.last {
            return;
        }
        for (glyph, (transform, code)) in run.glyphs().iter().zip(&here) {
            let mut text = text_of(glyph.as_unicode());
            let (font, glyph, advance) = match &**glyph {
                Glyph::Outline(g) => (g.identifier().font_key(), Some(g), g.advance_width()),
                Glyph::Type3(g) => (3, None, g.advance_width()),
            };
            if (0xa1..0x100).contains(code) && glyph.is_some_and(|glyph| self.known(font, glyph).outlined) {
                text = unguessed(text, *code);
            }
            let advance = f64::from(advance.unwrap_or(0.0)) / 1000.0;
            let mut look = DefaultHasher::new();
            (glyph.map(|g| g.glyph_id().to_u32()), &text, advance.to_bits()).hash(&mut look);
            let code = Code { font, code: *code, look: look.finish() };
            if self.drawn.insert(code) && !self.shared.drawings.lock().unwrap().contains_key(&code) {
                let drawing = Drawing { text, ..self.drawing(font, glyph, advance) };
                self.shared.drawings.lock().unwrap().insert(code, drawing);
            }
            let [a, b, c, d, x, y] = transform.as_coeffs();
            let [a, b, c, d] = [a, b, c, d].map(|n| n * 1000.0);
            let size = c.abs().max(d.abs());
            let (x, y, along) = if b.abs() <= a.abs() {
                (x, y, a)
            } else if b > 0.0 {
                (y, 1e5 - x, b)
            } else {
                (-y, 2e5 + x, -b)
            };
            let far = x + advance * along;
            let (left, right) = (x.min(far), x.max(far));
            self.letters.push(Letter { code, x: left, y, width: right - left, size, place: (x, y) });
        }
        self.last = here;
    }
}

fn upright(page: &Page) -> Affine {
    let sides = page.media_box();
    let (x0, y0, x1, y1) = (sides.x0, sides.y0, sides.x1, sides.y1);
    Affine::new(match page.rotation() {
        Rotation::None => [1.0, 0.0, 0.0, 1.0, -x0, -y0],
        Rotation::Horizontal => [0.0, -1.0, 1.0, 0.0, -y0, x1],
        Rotation::Flipped => [-1.0, 0.0, 0.0, -1.0, x1, y1],
        Rotation::FlippedHorizontal => [0.0, 1.0, -1.0, 0.0, y1, -x0],
    })
}

pub fn read(pdf: &Pdf, chosen: &[usize]) -> Found {
    let (pages, shared) = (pdf.pages(), Shared::default());
    let read = |number: &usize| {
        let page = &pages[*number];
        let cache = InterpreterCache::new();
        let mut collector =
            Collector { shared: &shared, letters: Vec::new(), names: HashMap::new(), drawn: HashSet::new(), last: Vec::new() };
        let all = Rect::new(-1e6, -1e6, 1e6, 1e6);
        let mut context = Context::new(upright(page), all, &cache, page.xref(), settings(&shared.borrowed));
        interpret_page(page, &mut context, &mut collector);
        collector.letters.shrink_to_fit();
        collector.letters
    };
    let pages = chosen.par_iter().map(read).collect();
    Found { pages, drawings: shared.drawings.into_inner().unwrap() }
}
