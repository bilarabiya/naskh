use rustc_hash::FxHashMap;

pub struct Words(FxHashMap<Box<str>, f64>);

impl Words {
    pub fn new(counts: impl Iterator<Item = (Box<str>, u32)>) -> Self {
        let mut total = 0u64;
        let mut found: FxHashMap<Box<str>, f64> = counts
            .map(|(word, count)| {
                total += u64::from(count);
                (word, f64::from(count).ln())
            })
            .collect();
        let total = (total as f64).ln();
        found.values_mut().for_each(|v| *v -= total);
        Words(found)
    }

    pub fn get(&self, word: &str) -> Option<f64> {
        self.0.get(word).copied()
    }

    pub fn has(&self, word: &str) -> bool {
        self.0.contains_key(word)
    }
}
