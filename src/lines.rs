use crate::document::{Glyph, Shape};
use crate::text::{arabic, latin};

const TOUCH: f64 = 0.06;

pub type Word = Vec<usize>;

pub struct Line {
    pub words: Vec<Word>,
    pub left: bool,
    pub other: Option<Vec<Word>>,
    pub squeezed: bool,
}

pub fn lines(glyphs: &mut [Glyph], shapes: &[Shape]) -> Vec<Line> {
    let mut sorted: Vec<usize> = (0..glyphs.len()).filter(|g| glyphs[*g].size > 0.0).collect();
    sorted.sort_by(|a, b| glyphs[*b].y.total_cmp(&glyphs[*a].y));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for at in sorted {
        let glyph = &glyphs[at];
        let from = rows.len().saturating_sub(4);
        let fits = |row: &&mut Vec<usize>| {
            let first = &glyphs[row[0]];
            (first.y - glyph.y).abs() < 0.3 * first.size.max(glyph.size)
        };
        match rows[from..].iter_mut().find(fits) {
            Some(row) => row.push(at),
            None => rows.push(vec![at]),
        }
    }
    let mut parts: Vec<Vec<usize>> = Vec::new();
    for mut row in rows {
        settle(&row, glyphs, shapes);
        let middle = |g: &usize| glyphs[*g].x + glyphs[*g].width / 2.0;
        row.sort_by(|a, b| middle(b).total_cmp(&middle(a)).then(glyphs[*a].order.cmp(&glyphs[*b].order)));
        let (mut part, mut edge) = (Vec::new(), None::<f64>);
        for at in row {
            let glyph = &glyphs[at];
            if edge.is_some_and(|edge| edge - (glyph.x + glyph.width) > 1.8 * glyph.size) {
                parts.push(std::mem::take(&mut part));
                edge = None;
            }
            part.push(at);
            edge = Some(edge.map_or(glyph.x, |edge| edge.min(glyph.x)));
        }
        parts.push(part);
    }
    parts.retain(|part| part.iter().any(|g| !shapes[glyphs[*g].key].empty));
    parts.sort_by_key(|part| part.iter().map(|g| glyphs[*g].order).min());
    parts.into_iter().map(|part| split(part, glyphs, shapes)).collect()
}

fn settle(row: &[usize], glyphs: &mut [Glyph], shapes: &[Shape]) {
    let (blank, inked): (Vec<usize>, Vec<usize>) =
        row.iter().filter(|g| glyphs[**g].width != 0.0).partition(|g| shapes[glyphs[**g].key].empty);
    for at in blank {
        let glyph = &glyphs[at];
        let (x, end) = (glyph.x, glyph.x + glyph.width);
        let covers = |g: &&usize| {
            let other = &glyphs[**g];
            let shared = end.min(other.x + other.width) - x.max(other.x);
            let half = other.x + 0.5 * other.width;
            shared > 0.3 * glyph.width.min(other.width) && end >= half && x < half
        };
        if let Some(edge) = inked.iter().find(covers).map(|g| glyphs[*g].x) {
            let glyph = &mut glyphs[at];
            glyph.width = glyph.width.min(edge - glyph.x).max(0.01);
            glyph.x = edge - glyph.width - 0.01;
        }
    }
}

pub fn split(part: Vec<usize>, glyphs: &[Glyph], shapes: &[Shape]) -> Line {
    let (whole, close, wide) = cut(&part, glyphs, shapes, true);
    if close == 0 || whole.left {
        return whole;
    }
    let apart = cut(&part, glyphs, shapes, false).0;
    if close > 2 && close > 5 * wide {
        return Line { words: apart.words, left: false, other: Some(whole.words), squeezed: true };
    }
    Line { words: whole.words, left: false, other: Some(apart.words), squeezed: false }
}

fn cut(part: &[usize], glyphs: &[Glyph], shapes: &[Shape], merge: bool) -> (Line, usize, usize) {
    let shape = |g: usize| &shapes[glyphs[g].key];
    let bare = |g: usize| glyphs[g].text.trim().is_empty();
    let western = part.iter().filter(|g| latin(&glyphs[**g].text)).count();
    let eastern = part.iter().filter(|g| arabic(&glyphs[**g].text) || bare(**g) && !shape(**g).empty).count();
    let first = part.iter().find(|g| !bare(**g) && !shape(**g).empty);
    let left = western > 2 * eastern && !first.is_some_and(|g| arabic(&glyphs[*g].text));
    let mut part = part.to_vec();
    if left {
        part.sort_by(|a, b| glyphs[*a].x.total_cmp(&glyphs[*b].x).then(glyphs[*a].order.cmp(&glyphs[*b].order)));
    }
    let joining = |g: usize| arabic(&glyphs[g].text) || bare(g) && shape(g).form.is_some();
    let (mut words, mut word): (Vec<Word>, Word) = (Vec::new(), Vec::new());
    let (mut edge, mut waiting, mut close, mut wide) = (None::<f64>, false, 0, 0);
    for at in part {
        let glyph = &glyphs[at];
        if shape(at).empty || shape(at).form.is_none() && bare(at) && !glyph.text.is_empty() {
            waiting = true;
            continue;
        }
        let (start, end) = if left { (glyph.x, glyph.x + glyph.width) } else { (-(glyph.x + glyph.width), -glyph.x) };
        let gap = edge.map(|edge| start - edge);
        let over = |much: f64| gap.is_some_and(|gap| gap > much * glyph.size);
        let touching = gap.is_some_and(|gap| gap < TOUCH * glyph.size);
        let same = touching && word.last().is_some_and(|g| joining(*g)) && joining(at);
        wide += usize::from(waiting && over(0.15));
        close += usize::from(waiting && same);
        if !word.is_empty() && (over(0.17) || waiting && !(merge && same)) {
            words.push(std::mem::take(&mut word));
        }
        waiting = false;
        word.push(at);
        edge = Some(edge.map_or(end, |edge| edge.max(end)));
    }
    if !word.is_empty() {
        words.push(word);
    }
    (Line { words, left, other: None, squeezed: false }, close, wide)
}
