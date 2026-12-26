use std::io::Write;
use std::process::ExitCode;

use hayro_interpret::hayro_syntax::{LoadPdfError, Pdf};
use naskh::messages::{arabic, reason};
use naskh::output::{convert, DOUBT};
use naskh::words;

#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

static DATA: &[u8] = include_bytes!("../data/naskh.bin");

const HELP: &str = "usage: naskh [-o OUTPUT] [-p PAGES] [--plain] file

Arabic text from PDF files, with doubtful words marked

  -o, --output OUTPUT  write to this file instead of the screen
  -p, --pages PAGES    such as 3 or 10-20 or 1,4-6
      --plain          leave out the mark [؟] after doubtful words
  -h, --help           show this help
  -V, --version        show the version
";

const ARABIC_HELP: &str = "الاستعمال: naskh [-o OUTPUT] [-p PAGES] [--plain] file

يستخرج النص العربي من ملفات PDF، ويضع علامة بعد الكلمات المشكوك فيها

  -o, --output OUTPUT  اكتب في هذا الملف لا على الشاشة
  -p, --pages PAGES    مثل 3 أو 10-20 أو 1,4-6
      --plain          احذف العلامة [؟] بعد الكلمات المشكوك فيها
  -h, --help           اعرض هذه المساعدة
  -V, --version        اعرض الإصدار
";

#[derive(Default)]
struct Given {
    file: Option<String>,
    output: Option<String>,
    pages: Option<Vec<usize>>,
    plain: bool,
}

fn pages(text: &str) -> Option<Vec<usize>> {
    let mut chosen = Vec::new();
    for part in text.split(',') {
        let (first, last) = part.split_once('-').unwrap_or((part, part));
        let (first, last): (usize, usize) = (first.trim().parse().ok()?, last.trim().parse().ok()?);
        if first == 0 || last < first {
            return None;
        }
        chosen.extend(first - 1..last.min(1_000_000));
    }
    Some(chosen)
}

fn given() -> Result<Option<Given>, String> {
    let (mut given, mut rest, mut only) = (Given::default(), std::env::args_os().skip(1), false);
    while let Some(word) = rest.next() {
        let word = word.into_string().map_err(|word| {
            let word = word.to_string_lossy();
            words!("لا يمكن قراءة هذا نصا: {word}", "{word} cannot be read as text")
        })?;
        if only || word == "-" || !word.starts_with('-') {
            if given.file.replace(word).is_some() {
                return Err(words!("ملف واحد في كل مرة", "one file at a time"));
            }
            continue;
        }
        let (name, joined) = match word.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name.to_string(), Some(value.to_string())),
            _ if word.starts_with("--") => (word, None),
            _ => {
                let cut = word.char_indices().nth(2).map_or(word.len(), |c| c.0);
                (word[..cut].to_string(), Some(word[cut..].to_string()).filter(|v| !v.is_empty()))
            }
        };
        let mut value = || {
            let next = || rest.next().and_then(|w| w.into_string().ok());
            joined.clone().or_else(next).ok_or(words!("ينقص ما بعد {name}", "{name} needs a value"))
        };
        match name.as_str() {
            "-o" | "--output" => given.output = Some(value()?),
            "-p" | "--pages" => {
                let text = value()?;
                given.pages = Some(pages(&text).ok_or(words!(
                    "لا أفهم اختيار الصفحات {text}، اكتبه مثل 3 أو 10-20 أو 1,4-6",
                    "{text} is not a choice of pages, write 3 or 10-20 or 1,4-6"
                ))?);
            }
            "--plain" => given.plain = true,
            "-h" | "--help" => {
                print!("{}", if arabic() { ARABIC_HELP } else { HELP });
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("naskh {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--" => only = true,
            _ => return Err(words!("لا يوجد خيار اسمه {name}، انظر naskh --help", "unknown option {name}, see naskh --help")),
        }
    }
    Ok(Some(given))
}

fn blank(lines: &[String]) -> bool {
    lines.iter().all(|line| line.trim().is_empty())
}

fn run() -> Result<(), String> {
    let Some(given) = given()? else { return Ok(()) };
    let file = given.file.ok_or(words!("أي ملف؟ انظر naskh --help", "which file? see naskh --help"))?;
    let bytes = std::fs::read(&file).map_err(|error| format!("{file}: {}", reason(&error)))?;
    if !bytes[bytes.len().saturating_sub(4096)..].windows(5).any(|end| end == b"%%EOF") && bytes.starts_with(b"%PDF") {
        let text =
            words!("آخر الملف {file} ناقص، فقد ينقص بعض نصه", "the end of {file} is missing, so some of its text may be missing too");
        eprintln!("naskh: {text}");
    }
    let pdf = Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(_) => words!("الملف {file} مقفل بكلمة سر", "{file} is locked with a password"),
        LoadPdfError::Invalid => words!("الملف {file} ليس ملف PDF سليما", "{file} is not a whole PDF file"),
    })?;
    let (library, known) = rayon::join(|| naskh::data::library(DATA), || naskh::data::words(DATA));
    let found = convert(&pdf, given.pages.as_deref(), !given.plain, &library, &known);
    if found.is_empty() {
        return Err(words!("ليس في {file} هذه الصفحات", "{file} has no such pages"));
    }
    let written: Vec<String> = found.iter().filter(|(_, lines)| !blank(lines)).map(|(_, lines)| lines.join("\n")).collect();
    let text = written.join("\n\n") + "\n";
    let done = match &given.output {
        Some(path) => std::fs::write(path, &text).map_err(|error| format!("{path}: {}", reason(&error))),
        None => match std::io::stdout().lock().write_all(text.as_bytes()) {
            Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => Err(reason(&error)),
            _ => Ok(()),
        },
    };
    done?;
    let bare: Vec<String> = found.iter().filter(|(_, lines)| blank(lines)).map(|(number, _)| (number + 1).to_string()).collect();
    if !bare.is_empty() {
        let bare = bare.join(", ");
        let text = words!(
            "لا نص في الصفحات {bare}، ولعلها صور، وبرنامج كشف (kashf) يقرؤها",
            "no text on pages {bare}, probably pictures, which kashf reads"
        );
        eprintln!("naskh: {text}");
    }
    let doubts = text.matches(DOUBT).count();
    if doubts > 0 {
        let text = words!("كلمات مشكوك فيها: {doubts}، وبعد كل منها {DOUBT}", "{doubts} doubtful words, each marked {DOUBT}");
        eprintln!("naskh: {text}");
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("naskh: {message}");
            ExitCode::FAILURE
        }
    }
}
