//! A small reader for ELF files, the format of Linux programs and libraries:
//! just enough to find a function's or a variable's address by its name,
//! and a name for an address.
use std::fs;
use std::io;

/// A function or a variable: its name, where it starts (counted from the
/// start of the file's first piece in memory), and how many bytes it has.
#[derive(Clone)]
pub struct Symbol {
    pub name: String,
    pub value: u64,
    pub size: u64,
    pub function: bool,
}

/// One section of the file: a named piece, such as .symtab or .text.
pub struct Section {
    pub name: String,
    pub kind: u32,
    pub offset: usize,
    pub size: usize,
    pub link: usize,
}

pub struct Elf {
    pub bytes: Vec<u8>,
    pub sections: Vec<Section>,
    /// Can it be loaded anywhere? A library, or a program built as PIE (as
    /// Ubuntu builds them), is type 3 (ET_DYN); a fixed program is type 2.
    pub moves: bool,
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

pub fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// The C string (ended by a zero byte) at `at`.
fn string_at(b: &[u8], at: usize) -> String {
    let end = b[at..].iter().position(|&c| c == 0).map_or(b.len(), |n| at + n);
    String::from_utf8_lossy(&b[at..end]).into_owned()
}

// Kinds of section (sh_type): a symbol table, and the smaller one the
// dynamic loader uses, which is all a stripped library keeps.
pub const SYMTAB: u32 = 2;
pub const DYNSYM: u32 = 11;

impl Elf {
    /// Read a whole ELF file, and its table of sections.
    pub fn read(path: &str) -> io::Result<Elf> {
        let bytes = fs::read(path)?;
        if bytes.len() < 64 || &bytes[..4] != b"\x7fELF" || bytes[4] != 2 {
            return Err(io::Error::other(format!("{path} is not a 64-bit ELF file")));
        }
        // The ELF header: where the section table is, its entries' size and
        // count, and which section holds the sections' names.
        let table = u64_at(&bytes, 40) as usize;
        let (entry, count) = (u16_at(&bytes, 58) as usize, u16_at(&bytes, 60) as usize);
        let names = table + entry * u16_at(&bytes, 62) as usize;
        let names = u64_at(&bytes, names + 24) as usize;
        let mut sections = Vec::new();
        for i in 0..count {
            let at = table + i * entry;
            sections.push(Section {
                name: string_at(&bytes, names + u32_at(&bytes, at) as usize),
                kind: u32_at(&bytes, at + 4),
                offset: u64_at(&bytes, at + 24) as usize,
                size: u64_at(&bytes, at + 32) as usize,
                link: u32_at(&bytes, at + 40) as usize,
            });
        }
        let moves = u16_at(&bytes, 16) == 3;
        Ok(Elf { bytes, sections, moves })
    }

    /// Every entry of the symbol tables of one kind, in order: each is 24
    /// bytes (Elf64_Sym), and its name is in the string section it links to.
    pub fn table(&self, kind: u32) -> Vec<Symbol> {
        let mut symbols = Vec::new();
        for section in self.sections.iter().filter(|s| s.kind == kind) {
            let names = self.sections[section.link].offset;
            for at in (section.offset..section.offset + section.size).step_by(24) {
                symbols.push(Symbol {
                    name: string_at(&self.bytes, names + u32_at(&self.bytes, at) as usize),
                    function: self.bytes[at + 4] & 0xf == 2, // STT_FUNC
                    value: u64_at(&self.bytes, at + 8),
                    size: u64_at(&self.bytes, at + 16),
                });
            }
        }
        symbols
    }

    /// The functions and variables the file has, sorted by address: from
    /// .symtab, or from .dynsym if the file is stripped (as libc.so.6 is).
    pub fn symbols(&self) -> Vec<Symbol> {
        let mut symbols = self.table(SYMTAB);
        if symbols.is_empty() {
            symbols = self.table(DYNSYM);
        }
        symbols.retain(|s| s.value != 0 && !s.name.is_empty());
        symbols.sort_by_key(|s| s.value);
        symbols
    }
}

/// The symbol called `name`.
pub fn find<'a>(symbols: &'a [Symbol], name: &str) -> Option<&'a Symbol> {
    symbols.iter().find(|s| s.name == name)
}

/// The function that holds `value`, and how far into it it is: "main+0x1c".
pub fn name_of(symbols: &[Symbol], value: u64) -> Option<String> {
    let function = symbols.iter().filter(|s| s.function).rfind(|s| s.value <= value)?;
    let offset = value - function.value;
    if offset >= function.size.max(1) {
        return None; // past its end
    }
    Some(if offset == 0 { function.name.clone() } else { format!("{}+{offset:#x}", function.name) })
}

/// Where a file starts in a program's memory: the first line of
/// /proc/PID/maps that maps the file from its start (offset 0). The
/// file's own numbers count from there (Ubuntu builds programs as PIE,
/// so they can be loaded anywhere).
pub fn base(pid: i32, path: &str) -> Option<u64> {
    let maps = fs::read_to_string(format!("/proc/{pid}/maps")).ok()?;
    for line in maps.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() == 6 && fields[5] == path && fields[2] == "00000000" {
            let start = fields[0].split('-').next()?;
            return u64::from_str_radix(start, 16).ok();
        }
    }
    None
}

impl Elf {
    /// Where the code at `value` is in the file itself, counted in bytes
    /// from its start: a uprobe needs this. The program headers say which
    /// part of the file goes where in memory: 56 bytes each, with its
    /// kind (1, PT_LOAD: a part to load), place in the file, and in memory.
    pub fn file_offset(&self, value: u64) -> Option<u64> {
        let table = u64_at(&self.bytes, 32) as usize;
        let (size, count) = (u16_at(&self.bytes, 54) as usize, u16_at(&self.bytes, 56) as usize);
        for at in (table..table + size * count).step_by(size) {
            let (offset, start) = (u64_at(&self.bytes, at + 8), u64_at(&self.bytes, at + 16));
            let length = u64_at(&self.bytes, at + 32);
            if u32_at(&self.bytes, at) == 1 && (start..start + length).contains(&value) {
                return Some(value - start + offset);
            }
        }
        None
    }
}
