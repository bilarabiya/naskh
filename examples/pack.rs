use naskh::shapes::{Library, PARTS, STEP};

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&given[0]).unwrap();
    let long = |n: usize| u32::from_le_bytes(bytes[4 * n..4 * n + 4].try_into().unwrap()) as usize;
    let mut at = 20;
    let mut take = |many: usize| {
        at += many;
        &bytes[at - many..at]
    };
    let floats = |b: &[u8]| -> Vec<f32> { b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() };
    let small = |b: &[u8]| -> Vec<i8> { floats(b).iter().map(|v| (v / STEP).round() as i8).collect() };
    let sevens = |b: &[u8]| -> Vec<[f32; 7]> { floats(b).chunks_exact(7).map(|c| c.try_into().unwrap()).collect() };
    assert_eq!(long(1), PARTS);
    let (many, few) = (long(3), long(4));
    let texts = String::from_utf8(take(long(0)).to_vec()).unwrap().split('\n').map(String::from).collect();
    let basis = floats(take(PARTS * 784 * 4));
    let mut library = Library {
        texts,
        basis: Vec::new(),
        pictures: small(take(many * PARTS * 4)),
        traits: sevens(take(many * 28)),
        labels: take(many).to_vec(),
        rests: Vec::new(),
        heads: Vec::new(),
        met: std::sync::Mutex::default(),
        digits: small(take(few * PARTS * 4)),
        digit_traits: sevens(take(few * 28)),
        digit_places: take(few).to_vec(),
    };
    let mut order: Vec<usize> = (0..many).collect();
    order.sort_by_key(|n| library.labels[*n]);
    library.pictures = order.iter().flat_map(|n| library.pictures[n * PARTS..][..PARTS].to_vec()).collect();
    library.traits = order.iter().map(|n| library.traits[*n]).collect();
    library.labels = order.iter().map(|n| library.labels[*n]).collect();
    let text = std::fs::read_to_string(&given[1]).unwrap();
    let words: Vec<(String, u32)> =
        text.lines().map(|l| l.split_once('\t').unwrap()).map(|(w, c)| (w.to_string(), c.parse().unwrap())).collect();
    let packed = naskh::data::pack(&library, &basis, &words);
    let clock = std::time::Instant::now();
    let again = naskh::data::library(&packed);
    let shapes = clock.elapsed();
    let known = naskh::data::words(&packed);
    println!("{} bytes, shapes open in {shapes:?}, words in {:?}", packed.len(), clock.elapsed() - shapes);
    assert!(again.pictures == library.pictures && again.labels == library.labels && again.digits == library.digits);
    let (total, worst) = (words.iter().map(|w| f64::from(w.1)).sum::<f64>().ln(), 1e-9);
    assert!(words.iter().all(|(w, c)| (known.get(w).unwrap() - f64::from(*c).ln() + total).abs() < worst));
    let parts = naskh::coder::split(&packed);
    let size = |from: usize, to: usize| parts[from..to].iter().map(|p| p.len()).sum::<usize>();
    println!("basis {} traits {} pictures {} words {}", size(2, 51), parts[52].len(), size(53, 69), size(parts.len() - 16, parts.len()));
    std::fs::write(&given[2], packed).unwrap();
}
