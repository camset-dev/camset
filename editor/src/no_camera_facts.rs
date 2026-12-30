//! The guard for decision 20 (docs/decisions/0020): the editor knows a camera only through its definition. This test
//! reads the editor's own sources (every `.rs` under `src/`, but the test modules and `test_support.rs`, and the web
//! page's `.js` and `.html`) and fails where code or a string literal names a setting by its key ("global:0x…",
//! "set…:0x…"), a record by a bare four-digit id, a camera model, or a shipped definition's file. Comments may give
//! examples. It catches names and ids only, not behaviour: an editor that quietly treats one camera's records
//! specially without naming them passes it, so the rule still rests on review.

use std::path::{Path, PathBuf};

/// What must stay, each with why: (file name, the text found, the reason). Nothing here names a camera.
const ALLOWED: &[(&str, &str, &str)] = &[
    ("camset.rs", "0x8000", "the bit that marks a field's byte offset in a slot's index, not a record"),
    ("files.rs", "0x0001", "a Windows API flag (SEM_FAILCRITICALERRORS), not a record"),
    ("files.rs", "0x8000", "a Windows API flag (SEM_NOOPENFILEERRORBOX), not a record"),
    ("job.rs", "Server Setting", "substring of camset_probe's stdout line \"FTP server settings accepted.\", not a menu row"),
];

/// Camera models as people and Sony write them: none may stand in the editor's code or texts.
const MODELS: &[&str] = &["ILCE", "ILME", "ZV-E", "DSC-RX", "a1 II", "a7 IV", "a7 V", "a7R", "a7S", "a7C", "a9 III"];

/// Camera-specific strings that belong in definitions (`data/` -> `kit/` -> `editor/definitions/`), not in editor code or UI literals.
const CAMERA_FACTS: &[&str] = &[
    "100MSDCF",
    "DSC00001",
    ".ARW",
    "PRIVATE/SONY",
    "XAVC",
    "S-Log3",
    "S-Cinetone",
    "Recall Custom hold",
    "Switch V/H AF Area",
    "Reg. Custom Shoot Set",
    "Reg. Flash Shooting Set",
    "Cinematic Vlog",
    "Sort Recording",
    "Focus Area Limit",
    "Drive Mode Limit",
    "Recog Trgt",
    "Playback Filter Condition",
    "Time Code Preset",
    "User Bit Preset",
    "Touch Pad Operation Area",
    "Custom Button 6",
    "Shooting Mode Dial",
    "Memory slot filled",
    "Brightness Setup",
    "raiting",
    "CAMSET01–04",
    "card M1–M4",
    "100YMMDD",
    "YYMMDD_0000",
    "640×480",
    "Exposure Std. Adjust",
    "Camera Set. Memory",
    "Recall Camera Setting",
    "PP1..PP11",
    "Zebra Level",
    "Interval Shoot Func.",
    "BULB Timer Settings",
    "Preset Focus/Zoom",
    "Rating Set(Custom Key)",
    "Target Img (Rating)",
    "DISP (Screen",
    "histgram",
    "JPEG/HEIF Switch",
    "Rec. Media Settings",
    "Image Quality Settings",
    "Fn Menu Settings",
    "My Dial Settings",
    "WB fine-tune",
    "270 Degrees",
    "Registration Autofocus Area",
    "Intelligent Auto",
    "Flexible Exp. Mode",
    "Fluorescent Minus 1",
    "Lossless Comp (",
    "Flexible Spot",
    "Expanded Flexible Spot",
    "Center Fix",
    "Exposure mode stored in the memory",
    "Exposure mode last registered",
    "Finder Frame Rate (memory sets)",
    "IS Valid Copy Target Image",
    "Focus Area remembered",
    "Custom area remembered",
    "NTSC/PAL Selector",
    "ntscpalselector",
    "AF Area Registration",
    "ISO AUTO Min",
    "Smartphone Trans",
    "Voice Memo",
    "Shot Mark",
    "No Disp. Info.",
    "Display All Info.",
    "Separate M mode",
    "Shooting Start Time",
    "Shooting Interval",
    "Aperture (F-number)",
    "(HW)",
    "C.Temp./Filter",
    "Color Temp Color Filter",
    "Access Authen.",
    "PC Remote",
    "MR1–MR3",
    "Contrast AF",
    "Custom Key Rating Set",
    "Follow Custom",
    "Mode Iris",
    "Mode Program",
    "Spd Priority",
    "LPF Bracket",
    "Remote Commander",
    "Server Setting",
    "Select on Cam & Send",
    ", movie)",
];

/// Camera-specific fact literals found case-insensitively inside a string literal.
fn camera_facts_in(text: &str) -> Vec<String> {
    let low = text.to_ascii_lowercase();
    CAMERA_FACTS
        .iter()
        .filter(|fact| low.contains(&fact.to_ascii_lowercase()))
        .map(|fact| (*fact).to_string())
        .collect()
}

/// One line of a source: its number, its code with every string literal emptied and comments left out, and the
/// contents of its string literals. The test that every program the editor starts has no console window on Windows
/// (camera/job.rs) reads the sources with it too.
pub(crate) struct Line {
    pub(crate) no: usize,
    pub(crate) code: String,
    pub(crate) strings: Vec<String>,
}

/// A Rust source read into lines (`Line`): comments (`//`, `/* */`, nested) left out, string literals (plain, byte,
/// raw) and char literals told apart from code, lifetimes left in the code.
pub(crate) fn rust_lines(text: &str) -> Vec<Line> {
    let c: Vec<char> = text.chars().collect();
    let mut out = vec![Line { no: 1, code: String::new(), strings: Vec::new() }];
    let newline = |out: &mut Vec<Line>| {
        let no = out.len() + 1;
        out.push(Line { no, code: String::new(), strings: Vec::new() });
    };
    let mut i = 0;
    while i < c.len() {
        let at = |i: usize, k: usize| c.get(i + k).copied().unwrap_or('\0');
        match c[i] {
            '\n' => {
                newline(&mut out);
                i += 1;
            }
            '/' if at(i, 1) == '/' => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if at(i, 1) == '*' => {
                let mut depth = 0;
                while i < c.len() {
                    if c[i] == '/' && at(i, 1) == '*' {
                        depth += 1;
                        i += 2;
                    } else if c[i] == '*' && at(i, 1) == '/' {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        if c[i] == '\n' {
                            newline(&mut out);
                        }
                        i += 1;
                    }
                }
            }
            'r' | 'b' if raw_start(&c, i).is_some() => {
                // a raw string: r"…", r#"…"#, br"…"
                let (mut k, hashes) = raw_start(&c, i).unwrap_or((i, 0));
                let mut s = String::new();
                while k < c.len() && !(c[k] == '"' && (1..=hashes).all(|h| c.get(k + h) == Some(&'#'))) {
                    if c[k] == '\n' {
                        if let Some(last) = out.last_mut() {
                            last.strings.push(std::mem::take(&mut s));
                        }
                        newline(&mut out);
                    } else {
                        s.push(c[k]);
                    }
                    k += 1;
                }
                if let Some(last) = out.last_mut() {
                    last.strings.push(s);
                }
                i = k + 1 + hashes;
            }
            '"' => {
                let mut k = i + 1;
                let mut s = String::new();
                while k < c.len() && c[k] != '"' {
                    if c[k] == '\\' {
                        s.push(c[k]);
                        s.push(c.get(k + 1).copied().unwrap_or(' '));
                        if c.get(k + 1) == Some(&'\n') {
                            if let Some(last) = out.last_mut() {
                                last.strings.push(std::mem::take(&mut s));
                            }
                            newline(&mut out);
                        }
                        k += 2;
                        continue;
                    }
                    if c[k] == '\n' {
                        if let Some(last) = out.last_mut() {
                            last.strings.push(std::mem::take(&mut s));
                        }
                        newline(&mut out);
                    } else {
                        s.push(c[k]);
                    }
                    k += 1;
                }
                if let Some(last) = out.last_mut() {
                    last.strings.push(s);
                    last.code.push_str("\"\"");
                }
                i = k + 1;
            }
            '\'' if at(i, 1) == '\\' => {
                // an escaped char literal: '\n', '\'', '\u{…}'
                let mut k = i + 2;
                while k < c.len() && c[k] != '\'' {
                    k += 1;
                }
                i = k + 1;
            }
            '\'' if at(i, 2) == '\'' => i += 3,
            ch => {
                if let Some(last) = out.last_mut() {
                    last.code.push(ch);
                }
                i += 1;
            }
        }
    }
    out
}

/// Where a raw string literal starting at `i` (r"…", r#"…"#, br"…") has its first character, and how many #s close
/// it; None when none starts there.
fn raw_start(c: &[char], i: usize) -> Option<(usize, usize)> {
    if i.checked_sub(1).is_some_and(|p| c[p].is_alphanumeric() || c[p] == '_') {
        return None;
    }
    let mut k = i + usize::from(c.get(i) == Some(&'b'));
    if c.get(k) != Some(&'r') {
        return None;
    }
    k += 1;
    let hashes = c[k..].iter().take_while(|ch| **ch == '#').count();
    (c.get(k + hashes) == Some(&'"')).then_some((k + hashes + 1, hashes))
}

/// The lines of a Rust source outside its test items: each `#[cfg(test)]` item (a module, a function, a use) left out,
/// to the end of its braces or its `;`.
pub(crate) fn outside_tests(lines: Vec<Line>) -> Vec<Line> {
    let mut out = Vec::new();
    let mut it = lines.into_iter().peekable();
    while let Some(l) = it.next() {
        if !l.code.trim_start().starts_with("#[cfg(test)]") {
            out.push(l);
            continue;
        }
        let (mut depth, mut opened) = (0i64, false);
        let mut line = Some(l);
        while let Some(l) = line {
            let rest = l.code.trim_start().strip_prefix("#[cfg(test)]").unwrap_or(&l.code).to_string();
            for ch in rest.chars() {
                match ch {
                    '{' => {
                        depth += 1;
                        opened = true;
                    }
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            if (opened && depth <= 0) || (!opened && rest.trim_end().ends_with(';')) {
                break;
            }
            line = it.next();
        }
    }
    out
}

/// A web page source (`.js`, `.html`) read into lines (`Line`): `//` and `/* */` comments and `<!-- -->` left out,
/// string literals ('…', "…", `…`) and single-line JS regex literals (`/…/`) told apart from code.
fn web_lines(text: &str) -> Vec<Line> {
    const REGEX_KEYWORDS: &[&str] = &[
        "return", "case", "throw", "typeof", "void", "delete",
        "in", "instanceof", "of", "await", "yield", "else", "do", "new",
    ];
    let c: Vec<char> = text.chars().collect();
    let mut out = vec![Line { no: 1, code: String::new(), strings: Vec::new() }];
    let mut i = 0;
    let mut can_start_regex = true;
    let starts = |i: usize, s: &str| s.chars().enumerate().all(|(k, ch)| c.get(i + k) == Some(&ch));
    while i < c.len() {
        if c[i] == '\n' {
            let no = out.len() + 1;
            out.push(Line { no, code: String::new(), strings: Vec::new() });
            i += 1;
        } else if starts(i, "//") && !i.checked_sub(1).is_some_and(|p| c[p] == ':' || c[p] == '\\') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if starts(i, "/*") || starts(i, "<!--") {
            let end = if c[i] == '/' { "*/" } else { "-->" };
            while i < c.len() && !starts(i, end) {
                if c[i] == '\n' {
                    let no = out.len() + 1;
                    out.push(Line { no, code: String::new(), strings: Vec::new() });
                }
                i += 1;
            }
            i = (i + end.len()).min(c.len());
        } else if c[i] == '/' && can_start_regex {
            let mut k = i + 1;
            let mut in_class = false;
            let mut s = String::new();
            let mut closed = false;
            while k < c.len() && c[k] != '\n' {
                if c[k] == '\\' {
                    s.push(c[k]);
                    if let Some(&next) = c.get(k + 1) {
                        if next == '\n' {
                            break;
                        }
                        s.push(next);
                        k += 2;
                    } else {
                        k += 1;
                    }
                    continue;
                }
                if c[k] == '[' {
                    in_class = true;
                } else if c[k] == ']' {
                    in_class = false;
                } else if c[k] == '/' && !in_class {
                    closed = true;
                    break;
                }
                s.push(c[k]);
                k += 1;
            }
            if closed {
                if let Some(last) = out.last_mut() {
                    last.strings.push(s);
                }
                k += 1;
                while k < c.len() && c[k].is_ascii_alphabetic() {
                    k += 1;
                }
                i = k;
                can_start_regex = false;
            } else {
                if let Some(last) = out.last_mut() {
                    last.code.push(c[i]);
                }
                i += 1;
                can_start_regex = true;
            }
        } else if matches!(c[i], '"' | '\'' | '`') {
            let quote = c[i];
            let mut k = i + 1;
            let mut s = String::new();
            while k < c.len() && c[k] != quote {
                if c[k] == '\\' {
                    k += 1;
                } else if c[k] == '\n' {
                    if quote != '`' {
                        break;
                    }
                    if let Some(last) = out.last_mut() {
                        last.strings.push(std::mem::take(&mut s));
                    }
                    let no = out.len() + 1;
                    out.push(Line { no, code: String::new(), strings: Vec::new() });
                } else {
                    s.push(c[k]);
                }
                k += 1;
            }
            if let Some(last) = out.last_mut() {
                last.strings.push(s);
            }
            i = (k + 1).min(c.len());
            can_start_regex = false;
        } else if c[i].is_ascii_alphanumeric() || c[i] == '_' || c[i] == '$' {
            let mut word = String::new();
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_' || c[i] == '$') {
                word.push(c[i]);
                i += 1;
            }
            if let Some(last) = out.last_mut() {
                last.code.push_str(&word);
            }
            can_start_regex = REGEX_KEYWORDS.contains(&word.as_str());
        } else {
            let ch = c[i];
            if let Some(last) = out.last_mut() {
                last.code.push(ch);
            }
            if !ch.is_whitespace() {
                can_start_regex = !matches!(ch, ')' | ']');
            }
            i += 1;
        }
    }
    out
}

/// Every setting key in `text`: ":0x" after "global" or after a word starting "set".
fn keys_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in text.match_indices(":0x") {
        let word: String = text[..at].chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
        if word == "global" || word.starts_with("set") {
            out.push(format!("{word}{}", &text[at..text.len().min(at + 7)]));
        }
    }
    out
}

/// Every four-digit hex number in `code` ("0x02cf", "0X02cf", or with a Rust integer suffix), as a record id would be written.
fn ids_in(code: &str) -> Vec<String> {
    const SUFFIXES: &[&str] = &["u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize"];
    let b = code.as_bytes();
    let mut out = Vec::new();
    for at in 0..b.len().saturating_sub(2) {
        if b[at] != b'0' || !matches!(b[at + 1], b'x' | b'X') {
            continue;
        }
        let before = at.checked_sub(1).map(|p| b[p]);
        if before.is_some_and(|p| p.is_ascii_alphanumeric() || p == b'_') {
            continue;
        }
        let digits = b[at + 2..].iter().take_while(|d| d.is_ascii_hexdigit()).count();
        if digits != 4 {
            continue;
        }
        let tail = &code[at + 2 + digits..];
        let tail_no_us = tail.strip_prefix('_').unwrap_or(tail);
        let after = SUFFIXES
            .iter()
            .find_map(|s| tail_no_us.strip_prefix(s))
            .unwrap_or(tail)
            .as_bytes()
            .first()
            .copied();
        if !after.is_some_and(|a| a.is_ascii_alphanumeric() || a == b'_') {
            out.push(code[at..at + 6].to_string());
        }
    }
    out
}

/// What `text` names that only a definition may: a model, or a shipped definition's file (`files`, their stems).
fn camera_names_in(text: &str, files: &[String]) -> Vec<String> {
    let mut out: Vec<String> = MODELS.iter().filter(|m| text.contains(**m)).map(|m| m.to_string()).collect();
    out.extend(files.iter().filter(|f| text.contains(f.as_str())).cloned());
    if let Some(at) = text.find("_fw") {
        if text[at + 3..].starts_with(|c: char| c.is_ascii_digit()) {
            out.push(text[at..text.len().min(at + 8)].to_string());
        }
    }
    if let Some((at, _)) = text.char_indices().find(|(k, c)| *c == 'α' && text[k + 'α'.len_utf8()..].starts_with(|d: char| d.is_ascii_digit())) {
        out.push(text[at..].chars().take(3).collect());
    }
    out
}

/// Every `.rs` file under `dir`.
pub(crate) fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The files that are test modules as a whole: those a `#[cfg(test)]` declares (`#[cfg(test)] mod name;`).
pub(crate) fn test_module_files(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(f).unwrap();
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let dir = match f.file_stem().and_then(|s| s.to_str()) {
            Some("main" | "lib" | "mod") => f.parent().unwrap().to_path_buf(),
            Some(stem) => f.parent().unwrap().join(stem),
            None => continue,
        };
        for (k, l) in lines.iter().enumerate() {
            let Some(rest) = l.strip_prefix("#[cfg(test)]") else { continue };
            // the declaration on the attribute's line, or on the next
            let decl = if rest.contains("mod ") { rest } else { lines.get(k + 1).copied().unwrap_or("") };
            let Some(name) = decl.split("mod ").nth(1).filter(|_| decl.contains(';')).and_then(|r| r.split(';').next()).map(str::trim) else { continue };
            out.push(dir.join(format!("{name}.rs")));
            out.push(dir.join(name).join("mod.rs"));
        }
    }
    out
}

#[test]
fn the_editor_names_no_camera() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files: Vec<String> = std::fs::read_dir(root.join("definitions")).unwrap().flatten()
        .filter_map(|e| e.path().file_stem().and_then(|s| s.to_str()).map(str::to_string)).collect();
    let mut sources = Vec::new();
    rust_files(&root.join("src"), &mut sources);
    let tests = test_module_files(&sources);
    let mut found: Vec<String> = Vec::new();
    let mut allowed_seen = vec![false; ALLOWED.len()];
    let mut check = |path: &Path, lines: Vec<Line>| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        for l in lines {
            let mut hits: Vec<String> = keys_in(&l.code).into_iter().chain(ids_in(&l.code)).chain(camera_names_in(&l.code, &files)).collect();
            for s in &l.strings {
                hits.extend(keys_in(s).into_iter().chain(camera_names_in(s, &files)).chain(camera_facts_in(s)));
            }
            for h in hits {
                match ALLOWED.iter().position(|(f, text, _)| *f == name && *text == h) {
                    Some(k) => allowed_seen[k] = true,
                    None => found.push(format!("{}:{}: {h}", path.strip_prefix(root).unwrap_or(path).display(), l.no)),
                }
            }
        }
    };
    for f in sources.iter().filter(|f| f.file_name().is_some_and(|n| n != "test_support.rs") && !tests.contains(f)) {
        check(f, outside_tests(rust_lines(&std::fs::read_to_string(f).unwrap())));
    }
    let mut web_dirs = vec![root.join("web")];
    while let Some(dir) = web_dirs.pop() {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                web_dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "js" || x == "html") {
                check(&p, web_lines(&std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    assert!(found.is_empty(), "the editor's code names a camera's records, models or definition files (decision 20); take them from the definition:\n{}", found.join("\n"));
    // an allowance nothing needs any more goes, so the list stays short and true
    let stale: Vec<&str> = ALLOWED.iter().zip(&allowed_seen).filter(|(_, seen)| !**seen).map(|(a, _)| a.1).collect();
    assert!(stale.is_empty(), "allowed but no longer found, so take them out of ALLOWED: {stale:?}");
}

/// The guard's own reading: what it must catch in code and strings, and what it must leave (comments, test modules).
#[test]
fn the_guard_reads_code_strings_and_comments_apart() {
    let src = "// global:0x0334 in a comment is an example\nlet k = \"global:0x0334\"; /* ILCE-1M2 */\nif r.id == 0x02cf { }\nlet s = r#\"the a1 II\"#;\n#[cfg(test)]\nmod tests {\n    const K: &str = \"set:0x0100\";\n}\nlet t = 'x'; fn f<'a>() {}\n";
    let lines = outside_tests(rust_lines(src));
    let files = vec!["ILCE-1M2_fw4.00".to_string()];
    let keys: Vec<String> = lines.iter().flat_map(|l| l.strings.iter().flat_map(|s| keys_in(s)).chain(keys_in(&l.code))).collect();
    assert_eq!(keys, vec!["global:0x0334"]);
    let ids: Vec<(usize, String)> = lines.iter().flat_map(|l| ids_in(&l.code).into_iter().map(move |i| (l.no, i))).collect();
    assert_eq!(ids, vec![(3, "0x02cf".to_string())]);
    let names: Vec<String> = lines.iter().flat_map(|l| l.strings.iter().flat_map(|s| camera_names_in(s, &files)).chain(camera_names_in(&l.code, &files))).collect();
    assert_eq!(names, vec!["a1 II"], "the comment's model is left, the raw string's caught");
    let web = web_lines("// ILCE in a comment\nconst a = \"global:0x0df4\"; /* α1 */ const u = \"https://x\";\n<!-- ILME -->");
    let keys: Vec<String> = web.iter().flat_map(|l| l.strings.iter().flat_map(|s| keys_in(s))).collect();
    assert_eq!(keys, vec!["global:0x0df4"]);
    assert!(web.iter().all(|l| camera_names_in(&l.code, &files).is_empty() && l.strings.iter().all(|s| camera_names_in(s, &files).is_empty())));

    let regex_js = web_lines("const m = s.match(/filename=\"([^\"]+)\"/i);\nconst k = \"global:0x0df4\";");
    let rkeys: Vec<String> = regex_js.iter().flat_map(|l| l.strings.iter().flat_map(|s| keys_in(s))).collect();
    assert_eq!(rkeys, vec!["global:0x0df4"]);
    assert_eq!(ids_in("a == 0X02cf || b == 0x02cfu16 || c == 0x02cf_u16"), vec!["0X02cf", "0x02cf", "0x02cf"]);
    assert!(ids_in("a == 0x02cf00 || b == 0x02cf_foo").is_empty());

    let facts_src = "// 100MSDCF in a comment is allowed\nlet p = \"100MSDCF\";\nlet c = \"xavc\";\nlet d = \"Shooting Mode Dial\";\n#[cfg(test)]\nmod t {\n    const F: &str = \"100MSDCF\";\n}\n";
    let fact_lines = outside_tests(rust_lines(facts_src));
    let facts: Vec<String> = fact_lines.iter().flat_map(|l| l.strings.iter().flat_map(|s| camera_facts_in(s))).collect();
    assert_eq!(facts, vec!["100MSDCF", "XAVC", "Shooting Mode Dial"]);
    let web_facts = web_lines("// XAVC comment\nconst f = \"100MSDCF\"; const g = \"xavc\";");
    let wf: Vec<String> = web_facts.iter().flat_map(|l| l.strings.iter().flat_map(|s| camera_facts_in(s))).collect();
    assert_eq!(wf, vec!["100MSDCF", "XAVC"]);
}

/// Guard against reentrant `egui::Context` RwLock deadlocks (e.g. calling `pointer_over_floating_window`,
/// `layer_id_at`, or another `ctx.`/`ui.` lock method inside `ui.input(|i| ...)` / `ctx.memory(|m| ...)`).
#[test]
fn no_nested_egui_context_locks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut sources = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.ends_with("_tests.rs") && name != "test_support.rs" && name != "tests.rs" && name != "no_camera_facts.rs" {
                    sources.push(p);
                }
            }
        }
    }
    let lock_methods = ["input", "input_mut", "memory", "memory_mut", "data", "data_mut", "fonts", "output", "output_mut"];
    let mut hits = Vec::new();
    let find_lock_call = |code: &str, from: usize| -> Option<(usize, usize, &'static str)> {
        let mut best: Option<(usize, usize, &'static str)> = None;
        for recv in ["ctx.", "ui."] {
            for meth in lock_methods {
                let needle = format!("{recv}{meth}(");
                if let Some(rel) = code[from..].find(&needle) {
                    let abs = from + rel;
                    let prev_ok = abs == 0 || !code.as_bytes()[abs - 1].is_ascii_alphanumeric() && code.as_bytes()[abs - 1] != b'_';
                    if prev_ok && best.is_none_or(|(b, _, _)| abs < b) {
                        best = Some((abs, abs + needle.len(), meth));
                    }
                }
            }
        }
        best
    };
    for path in sources {
        let text = std::fs::read_to_string(&path).unwrap();
        let code_lines = outside_tests(rust_lines(&text));
        let joined: String = code_lines.iter().map(|l| format!("{}\n", l.code)).collect();
        let mut pos = 0;
        while let Some((start, open_after, outer_meth)) = find_lock_call(&joined, pos) {
            let bytes = joined.as_bytes();
            let mut depth = 1usize;
            let mut i = open_after;
            while i < bytes.len() && depth > 0 {
                match bytes[i] {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                i += 1;
            }
            if depth == 0 {
                let body = &joined[open_after..i - 1];
                let bad_helper = body.contains("pointer_over_floating_window(") || body.contains("layer_id_at(");
                let bad_nested = find_lock_call(body, 0).map(|(_, _, m)| m);
                if bad_helper || bad_nested.is_some() {
                    let line_no = joined[..start].bytes().filter(|&b| b == b'\n').count() + 1;
                    hits.push(format!(
                        "{}:{} outer={outer_meth} inner={}",
                        path.strip_prefix(&root).unwrap_or(&path).display(),
                        line_no,
                        if bad_helper { "pointer_over_floating_window/layer_id_at" } else { bad_nested.unwrap() },
                    ));
                }
            }
            pos = open_after;
        }
    }
    assert!(hits.is_empty(), "Nested egui::Context lock hazard(s) found (drop outer lock first):\n{}", hits.join("\n"));
}
