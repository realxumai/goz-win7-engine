//! P0 import audit gate: parses PE import + delay-load import tables and export
//! tables with no external dependencies. P1 will harden this into the CI gate.
//!
//! Usage:
//!   win7-import-gate <exe> [--check <forbidden.txt>] [--quiet]
//!   win7-import-gate <exe> --missing <dll-dir>   verify every named import
//!                                                exists in same-named DLLs
//!   win7-import-gate --exports <dll>             print a DLL's export names

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

fn u16_at(b: &[u8], off: usize) -> Result<u16, String> {
    b.get(off..off + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| format!("read u16 out of range at {off}"))
}

fn u32_at(b: &[u8], off: usize) -> Result<u32, String> {
    b.get(off..off + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| format!("read u32 out of range at {off}"))
}

fn u64_at(b: &[u8], off: usize) -> Result<u64, String> {
    b.get(off..off + 8)
        .map(|s| u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
        .ok_or_else(|| format!("read u64 out of range at {off}"))
}

struct Section {
    va: u32,
    vsize: u32,
    raw_ptr: u32,
    raw_size: u32,
}

struct PeLayout {
    pe64: bool,
    image_base: u64,
    sections: Vec<Section>,
    dir_off: usize,
    num_dirs: usize,
}

fn rva_to_off(sections: &[Section], rva: u32) -> Option<usize> {
    for s in sections {
        let size = s.vsize.max(s.raw_size);
        if rva >= s.va && rva < s.va.saturating_add(size) {
            let delta = rva - s.va;
            if delta < s.raw_size {
                return Some((s.raw_ptr + delta) as usize);
            }
        }
    }
    None
}

fn cstr_at(data: &[u8], off: usize) -> Result<String, String> {
    let rest = data
        .get(off..)
        .ok_or_else(|| format!("string offset {off} out of range"))?;
    let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
    Ok(String::from_utf8_lossy(&rest[..end]).into_owned())
}

fn parse_layout(data: &[u8]) -> Result<PeLayout, String> {
    if data.len() < 0x40 || &data[0..2] != b"MZ" {
        return Err("not a PE file (missing MZ)".into());
    }
    let e_lfanew = u32_at(data, 0x3c)? as usize;
    if data.get(e_lfanew..e_lfanew + 4) != Some(b"PE\0\0".as_slice()) {
        return Err("not a PE file (missing PE signature)".into());
    }
    let coff = e_lfanew + 4;
    let num_sections = u16_at(data, coff + 2)? as usize;
    let size_opt = u16_at(data, coff + 16)? as usize;
    let opt = coff + 20;
    let magic = u16_at(data, opt)?;
    let pe64 = match magic {
        0x10b => false,
        0x20b => true,
        m => return Err(format!("unknown optional header magic {m:#x}")),
    };
    let image_base = if pe64 {
        u64_at(data, opt + 24)?
    } else {
        u32_at(data, opt + 28)? as u64
    };
    let num_dirs_off = if pe64 { opt + 108 } else { opt + 92 };
    let dir_off = if pe64 { opt + 112 } else { opt + 96 };
    let num_dirs = u32_at(data, num_dirs_off)? as usize;

    let mut sections = Vec::with_capacity(num_sections);
    let sec_off = opt + size_opt;
    for i in 0..num_sections {
        let o = sec_off + i * 40;
        sections.push(Section {
            va: u32_at(data, o + 12)?,
            vsize: u32_at(data, o + 8)?,
            raw_ptr: u32_at(data, o + 20)?,
            raw_size: u32_at(data, o + 16)?,
        });
    }

    Ok(PeLayout {
        pe64,
        image_base,
        sections,
        dir_off,
        num_dirs,
    })
}

type Imports = Vec<(String, Vec<String>)>;

fn walk_thunks(
    data: &[u8],
    sections: &[Section],
    thunk_rva: u32,
    pe64: bool,
) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let stride = if pe64 { 8 } else { 4 };
    let flag = if pe64 { 1u64 << 63 } else { 1u64 << 31 };
    let mut off = match rva_to_off(sections, thunk_rva) {
        Some(o) => o,
        None => return Ok(out),
    };
    loop {
        let raw = if pe64 {
            u64_at(data, off)?
        } else {
            u32_at(data, off)? as u64
        };
        if raw == 0 {
            break;
        }
        if raw & flag != 0 {
            out.push(format!("#{}", raw & 0xffff));
        } else {
            // Both normal and delay (already normalized) thunks hold RVAs here.
            let name_rva = raw as u32;
            let name_off = rva_to_off(sections, name_rva)
                .ok_or_else(|| format!("bad thunk name RVA {name_rva:#x}"))?;
            out.push(cstr_at(data, name_off + 2)?);
        }
        off += stride;
    }
    Ok(out)
}

fn parse_imports(data: &[u8]) -> Result<(Imports, Imports), String> {
    let l = parse_layout(data)?;

    let mut normal: Imports = Vec::new();
    if l.num_dirs > 1 {
        let desc_rva = u32_at(data, l.dir_off + 8)?;
        let desc_size = u32_at(data, l.dir_off + 12)?;
        if desc_rva != 0 {
            let mut o = rva_to_off(&l.sections, desc_rva)
                .ok_or_else(|| format!("import dir RVA {desc_rva:#x} not mapped"))?;
            let end = o + desc_size as usize;
            while o + 20 <= end && o + 20 <= data.len() {
                let oft = u32_at(data, o)?;
                let name_rva = u32_at(data, o + 12)?;
                let ft = u32_at(data, o + 16)?;
                if name_rva == 0 && ft == 0 {
                    break;
                }
                let dll = cstr_at(
                    data,
                    rva_to_off(&l.sections, name_rva).ok_or("bad dll name rva")?,
                )?;
                let thunk = if oft != 0 { oft } else { ft };
                let funcs = walk_thunks(data, &l.sections, thunk, l.pe64)?;
                normal.push((dll, funcs));
                o += 20;
            }
        }
    }

    let mut delay: Imports = Vec::new();
    if l.num_dirs > 13 {
        let desc_rva = u32_at(data, l.dir_off + 13 * 8)?;
        let desc_size = u32_at(data, l.dir_off + 13 * 8 + 4)?;
        if desc_rva != 0 {
            let mut o = rva_to_off(&l.sections, desc_rva)
                .ok_or_else(|| format!("delay import dir RVA {desc_rva:#x} not mapped"))?;
            let end = o + desc_size as usize;
            while o + 32 <= end && o + 32 <= data.len() {
                let attrs = u32_at(data, o)?;
                let name_rva = u32_at(data, o + 4)?;
                let int_rva = u32_at(data, o + 16)?;
                if name_rva == 0 && int_rva == 0 {
                    break;
                }
                let to_rva = |v: u32| -> u32 {
                    if attrs & 1 != 0 {
                        v
                    } else {
                        v.saturating_sub((l.image_base & 0xffff_ffff) as u32)
                    }
                };
                let name_rva = to_rva(name_rva);
                let dll = match rva_to_off(&l.sections, name_rva) {
                    Some(off) => cstr_at(data, off)?,
                    None => "<bad-delay-name>".into(),
                };
                let thunk = to_rva(int_rva);
                let funcs = walk_thunks(data, &l.sections, thunk, l.pe64)?;
                delay.push((dll, funcs));
                o += 32;
            }
        }
    }

    Ok((normal, delay))
}

fn parse_exports(data: &[u8]) -> Result<Vec<String>, String> {
    let l = parse_layout(data)?;
    if l.num_dirs < 1 {
        return Ok(Vec::new());
    }
    let rva = u32_at(data, l.dir_off)?;
    if rva == 0 {
        return Ok(Vec::new());
    }
    let off = rva_to_off(&l.sections, rva).ok_or("export dir not mapped")?;
    let num_names = u32_at(data, off + 24)? as usize;
    let names_rva = u32_at(data, off + 32)?;
    let mut out = Vec::with_capacity(num_names);
    if num_names > 0 {
        let noff = rva_to_off(&l.sections, names_rva).ok_or("export names not mapped")?;
        for i in 0..num_names {
            let name_rva = u32_at(data, noff + i * 4)?;
            let soff = rva_to_off(&l.sections, name_rva).ok_or("export name not mapped")?;
            out.push(cstr_at(data, soff)?);
        }
    }
    Ok(out)
}

fn load_forbidden(path: &str) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("read {path}: {e}"))?;
    Ok(text
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

fn matches(rule: &str, dll: &str, func: &str) -> bool {
    if let Some((rdll, rfunc)) = rule.split_once('!') {
        rdll.eq_ignore_ascii_case(dll) && rfunc.eq_ignore_ascii_case(func)
    } else {
        rule.eq_ignore_ascii_case(func)
    }
}

fn find_dll(dir: &str, dll: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case(dll) {
            return Some(e.path());
        }
    }
    None
}

fn cmd_missing(exe: &str, dir: &str) -> i32 {
    let data = match fs::read(exe) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("read {exe}: {e}");
            return 2;
        }
    };
    let (normal, delay) = match parse_imports(&data) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("parse {exe}: {e}");
            return 2;
        }
    };
    let mut cache: HashMap<String, HashSet<String>> = HashMap::new();
    let mut missing = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut checked = 0usize;
    for (dll, funcs) in normal.iter().chain(delay.iter()) {
        let key = dll.to_ascii_lowercase();
        if !cache.contains_key(&key) {
            match find_dll(dir, dll) {
                Some(p) => {
                    let exp = match fs::read(&p)
                        .map_err(|e| e.to_string())
                        .and_then(|d| parse_exports(&d))
                    {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("exports {}: {e}", p.display());
                            return 2;
                        }
                    };
                    cache.insert(
                        key.clone(),
                        exp.into_iter().map(|s| s.to_ascii_lowercase()).collect(),
                    );
                }
                None => {
                    skipped.push(dll.clone());
                    continue;
                }
            }
        }
        let exports = &cache[&key];
        for f in funcs {
            if f.starts_with('#') {
                continue;
            }
            checked += 1;
            if !exports.contains(&f.to_ascii_lowercase()) {
                missing.push(format!("{dll}!{f}"));
            }
        }
    }
    missing.sort();
    missing.dedup();
    skipped.sort();
    skipped.dedup();
    println!(
        "checked {checked} named import(s) against {} DLL(s) in {dir}",
        cache.len()
    );
    if !skipped.is_empty() {
        println!("skipped (DLL not in dir): {}", skipped.join(", "));
    }
    if missing.is_empty() {
        println!("OK: every named import is exported by its Win7 DLL");
        0
    } else {
        println!("MISSING {} import(s):", missing.len());
        for m in &missing {
            println!("  {m}");
        }
        1
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: win7-import-gate <exe> [--check <file>] [--quiet] | <exe> --missing <dir> | --exports <dll>");
        process::exit(2);
    }
    if args[0] == "--exports" {
        let path = match args.get(1) {
            Some(p) => p,
            None => {
                eprintln!("--exports needs a DLL path");
                process::exit(2);
            }
        };
        let data = match fs::read(path) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("read {path}: {e}");
                process::exit(2);
            }
        };
        match parse_exports(&data) {
            Ok(ex) => {
                for n in ex {
                    println!("{n}");
                }
            }
            Err(e) => {
                eprintln!("parse {path}: {e}");
                process::exit(2);
            }
        }
        return;
    }

    let exe = &args[0];
    let mut check: Option<String> = None;
    let mut missing_dir: Option<String> = None;
    let mut quiet = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => {
                i += 1;
                check = args.get(i).cloned();
            }
            "--missing" => {
                i += 1;
                missing_dir = Some(match args.get(i) {
                    Some(p) if !p.trim().is_empty() => p.clone(),
                    _ => "C:\\Windows\\System32".to_string(),
                });
            }
            "--quiet" => quiet = true,
            other => {
                if !other.trim().is_empty() {
                    eprintln!("unknown arg: {other}");
                    process::exit(2);
                }
            }
        }
        i += 1;
    }

    if let Some(dir) = missing_dir {
        process::exit(cmd_missing(exe, &dir));
    }

    let data = match fs::read(exe) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("read {exe}: {e}");
            process::exit(2);
        }
    };
    let (normal, delay) = match parse_imports(&data) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("parse {exe}: {e}");
            process::exit(2);
        }
    };

    if !quiet {
        for (kind, list) in [("import", &normal), ("delay-import", &delay)] {
            for (dll, funcs) in list {
                println!("[{kind}] {dll} ({})", funcs.len());
                for f in funcs {
                    println!("  {f}");
                }
            }
        }
    }

    if let Some(path) = check {
        let rules = match load_forbidden(&path) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{e}");
                process::exit(2);
            }
        };
        let mut hits = Vec::new();
        for (kind, list) in [("import", &normal), ("delay-import", &delay)] {
            for (dll, funcs) in list {
                for f in funcs {
                    for rule in &rules {
                        if matches(rule, dll, f) {
                            hits.push(format!("{kind}: {dll}!{f} (rule {rule})"));
                        }
                    }
                }
            }
        }
        if hits.is_empty() {
            println!("PASS: no forbidden imports in {exe}");
        } else {
            println!("FAIL: {} forbidden import(s) in {exe}", hits.len());
            for h in &hits {
                println!("  {h}");
            }
            process::exit(1);
        }
    }
}
