#![cfg(target_family = "wasm")]
#![allow(clippy::missing_safety_doc)]

use hayro_interpret::hayro_syntax::{LoadPdfError, Pdf};
use naskh::output::convert_telling;
use naskh::pages::Step;

static DATA: &[u8] = include_bytes!("../../data/naskh.bin");

#[link(wasm_import_module = "page")]
extern "C" {
    fn step(stage: u32, all: u32);
}

#[no_mangle]
pub extern "C" fn room(size: usize) -> *mut u8 {
    Box::leak(vec![0u8; size].into_boxed_slice()).as_mut_ptr()
}

fn text(bytes: Vec<u8>) -> (u32, String) {
    let pdf = match Pdf::new(bytes) {
        Err(LoadPdfError::Decryption(_)) => return (1, String::new()),
        Err(LoadPdfError::Invalid) => return (2, String::new()),
        Ok(pdf) => pdf,
    };
    let tell = |at| match at {
        Step::Page(all) => unsafe { step(0, all as u32) },
        Step::Shape(all) => unsafe { step(1, all as u32) },
    };
    let (library, words) = (naskh::data::library(DATA), naskh::data::words(DATA));
    let found = convert_telling(&pdf, None, true, &library, &words, &tell);
    let pages: Vec<String> = found.iter().map(|(_, lines)| lines.join("\n")).collect();
    (0, pages.join("\u{c}"))
}

#[no_mangle]
pub unsafe extern "C" fn read(start: *mut u8, size: usize) -> *const u32 {
    let (state, text) = text(Vec::from_raw_parts(start, size, size));
    let text = Box::leak(text.into_bytes().into_boxed_slice());
    Box::leak(Box::new([state, text.len() as u32, text.as_ptr() as u32])).as_ptr()
}
