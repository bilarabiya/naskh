use std::process::Command;
use std::sync::{Arc, OnceLock};

use naskh::document::{Glyph, Shape};
use naskh::lines::split;
use naskh::output::{brackets, digits, turn, Page};
use naskh::shapes::{full_stop, Form, Library, PARTS, SIDE, STEP};
use naskh::solve::{misfit, numerals, stray, worth, Reading};
use naskh::text::{compose, plain};
use naskh::words::Words;

const DATA: &[u8] = include_bytes!("../data/naskh.bin");

fn library() -> &'static Library {
    static HELD: OnceLock<Library> = OnceLock::new();
    HELD.get_or_init(|| naskh::data::library(DATA))
}

fn known() -> &'static Words {
    static HELD: OnceLock<Words> = OnceLock::new();
    HELD.get_or_init(|| naskh::data::words(DATA))
}

fn read(parts: &[&str], gap: f64) -> String {
    let (mut glyphs, mut shapes, mut readings, mut x) = (Vec::new(), Vec::new(), Vec::new(), 500.0);
    for (order, part) in parts.iter().enumerate() {
        let blank = *part == " ";
        let width = if blank { gap } else { 5.0 };
        x -= width;
        glyphs.push(Glyph { key: order, text: Arc::from(*part), x, y: 0.0, width, size: 12.0, order });
        shapes.push(Shape { empty: blank, ..Shape::default() });
        readings.push(Reading { text: part.to_string(), margin: 99.0, ..Reading::default() });
    }
    let line = split((0..glyphs.len()).collect(), &glyphs, &shapes);
    Page { glyphs: &glyphs, readings: &readings, known: known() }.order(&line, false)
}

#[test]
fn words_are_split_at_wide_spaces() {
    assert_eq!(read(&["ك", "ت", "ا", "ب", " ", "ج", "د"], 3.0), "كتاب جد");
}

#[test]
fn spaces_with_no_room_do_not_cut_a_word() {
    assert_eq!(read(&["ك", "ت", " ", "ا", "ب"], 0.0), "كتاب");
}

#[test]
fn a_squeezed_line_keeps_its_spaces() {
    let parts: Vec<String> = "من عن في كل هو".chars().map(String::from).collect();
    assert_eq!(read(&parts.iter().map(String::as_str).collect::<Vec<_>>(), 0.0), "من عن في كل هو");
}

#[test]
fn numbers_and_latin_words_read_from_the_left() {
    assert_eq!(read(&["ع", "ا", "م", " ", "6", "2", "0", "2"], 3.0), "عام 2026");
    assert_eq!(turn(&["c", "b", "a"]), ["a", "b", "c"]);
}

#[test]
fn brackets_face_the_right_way() {
    assert_eq!(brackets(")أ("), "(أ)");
}

#[test]
fn digits_of_one_number_are_one_kind() {
    assert_eq!(digits("٢٠2٦"), "٢٠٢٦");
    assert_eq!(digits("2026"), "2026");
}

#[test]
fn separate_hamza_joins_its_letter() {
    assert_eq!(compose("ا\u{654}"), "أ");
    assert_eq!(plain("كِتَـابٌ"), "كتاب");
}

#[test]
fn stray_symbols() {
    assert!(stray("§") && stray("b"));
    assert!(!stray("«") && !stray("ب") && !stray(""));
}

#[test]
fn dots_must_agree() {
    let traits = [0.0, 0.0, 0.0, 0.0, 0.0, 0.2, 0.0];
    assert_eq!(misfit("ت", &traits), 0.0);
    assert!(misfit("ب", &traits) > 0.0);
}

#[test]
fn a_dot_on_the_line_is_a_full_stop() {
    let dot = |traits, full| full_stop(&Form { soft: Vec::new(), traits, full });
    assert!(dot([0.0, 0.0, 0.12, 0.0, 0.0, 0.0, 0.0], 0.8));
    assert!(!dot([0.0, -2.0, 0.12, 0.0, 0.0, 0.0, 0.0], 0.8));
    assert!(!dot([0.0, 0.0, 0.4, 0.0, 0.0, 0.0, 0.0], 0.8));
    assert!(!dot([0.0, 0.0, 0.12, 0.0, 0.0, 0.0, 0.0], 0.4));
}

#[test]
fn letters_of_a_list() {
    assert!(worth("(ج)", known()) > worth("بج)", known()));
}

#[test]
fn a_digit_is_checked_against_its_drawing() {
    let library = library();
    let drawn = |digit: u8| {
        let at = library.digit_places.iter().position(|p| *p == 10 + digit).unwrap();
        let mut soft = vec![0f32; SIDE * SIDE];
        for (part, row) in library.digits[at * PARTS..][..PARTS].iter().zip(library.basis.chunks_exact(SIDE * SIDE)) {
            soft.iter_mut().zip(row).for_each(|(s, v)| *s += f32::from(*part) * STEP * v);
        }
        Shape { form: Some(Form { soft, traits: library.digit_traits[at], full: 0.5 }), ..Shape::default() }
    };
    let shapes: Vec<Shape> = (0..10).map(drawn).collect();
    let order: Vec<usize> = (0..10).collect();
    let mut told = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    let check = |told: [&'static str; 10]| {
        let mut result = vec![Reading::default(); 10];
        numerals(&shapes, &order, |key| told[key], library, &mut result);
        result.into_iter().enumerate().filter(|(_, r)| r.changed).map(|(at, r)| (at, r.text)).collect::<Vec<_>>()
    };
    assert_eq!(check(told), []);
    told[5] = "2";
    assert_eq!(check(told), [(5, "5".to_string())]);
}

fn naskh(given: &[&str]) -> (bool, String, String) {
    spoken(given, "C")
}

fn spoken(given: &[&str], language: &str) -> (bool, String, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_naskh")).args(given).env("LC_ALL", language).output().unwrap();
    (done.status.success(), String::from_utf8(done.stdout).unwrap(), String::from_utf8(done.stderr).unwrap())
}

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sample.pdf");
const RIGHT: &str = include_str!("sample.txt");

#[test]
fn a_page_whose_dots_are_separate_pieces() {
    let (done, text, _) = naskh(&["--plain", SAMPLE]);
    assert!(done);
    assert_eq!(text.split_whitespace().collect::<Vec<_>>(), RIGHT.split_whitespace().collect::<Vec<_>>());
}

#[test]
fn letters_the_file_states_are_believed() {
    let (done, text, message) = naskh(&[concat!(env!("CARGO_MANIFEST_DIR"), "/tests/stated.pdf")]);
    assert!(done && message.is_empty(), "{message}");
    assert_eq!(text.split_whitespace().collect::<Vec<_>>(), include_str!("stated.txt").split_whitespace().collect::<Vec<_>>());
}

#[test]
fn a_file_that_is_not_a_pdf() {
    let (done, text, message) = naskh(&[concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sample.txt")]);
    assert!(!done && text.is_empty());
    assert!(message.contains("is not a whole PDF file"));
}

#[test]
fn messages_follow_the_language_of_the_system() {
    let arabic = |given: &[&str]| spoken(given, "ar_EG.UTF-8");
    assert!(arabic(&["/nowhere.pdf"]).2.contains("لا يوجد ملف"));
    assert!(arabic(&["--quick", SAMPLE]).2.contains("لا يوجد خيار اسمه --quick"));
    assert!(arabic(&["--help"]).1.starts_with("الاستعمال: naskh") && arabic(&["-V"]).1.starts_with("naskh "));
    assert!(spoken(&["/nowhere.pdf"], "arn_CL").2.contains("No such file"));
    assert_eq!(arabic(&["--plain", SAMPLE]).1, naskh(&["--plain", SAMPLE]).1);
}

#[test]
fn options_are_checked() {
    assert!(naskh(&[SAMPLE, "-p", "7"]).2.contains("has no such pages"));
    assert!(naskh(&[SAMPLE, "-p", "3-1"]).2.contains("is not a choice of pages"));
    assert!(naskh(&[SAMPLE, "-p1"]).0 && naskh(&["--pages=1", "--", SAMPLE]).0);
    assert!(naskh(&["--quick", SAMPLE]).2.contains("unknown option --quick"));
    assert!(naskh(&["/nowhere.pdf"]).2.contains("No such file"));
    assert!(naskh(&["--help"]).1.contains("--plain") && naskh(&["-V"]).1.starts_with("naskh "));
}

#[test]
fn a_damaged_file_never_crashes() {
    let whole = std::fs::read(SAMPLE).unwrap();
    let folder = std::env::temp_dir().join(format!("naskh-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut seed = 7u64;
    let mut next = |most: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % most
    };
    for turn in 0..40 {
        let mut bytes = whole.clone();
        (0..1 + turn).for_each(|_| {
            let at = next(bytes.len());
            bytes[at] = next(256) as u8;
        });
        if turn % 4 == 0 {
            bytes.truncate(next(whole.len()));
        }
        let path = folder.join(format!("{turn}.pdf"));
        std::fs::write(&path, &bytes).unwrap();
        let done = Command::new(env!("CARGO_BIN_EXE_naskh")).arg(&path).output().unwrap();
        assert!(done.status.code().is_some_and(|code| code < 2), "turn {turn}: {}", String::from_utf8_lossy(&done.stderr));
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
