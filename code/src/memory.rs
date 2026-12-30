//! Reading the target's memory. Its registers hold numbers; when a number is
//! an address (where some bytes are in the target's memory), khoji copies
//! the bytes from there with process_vm_readv: one system call for many bytes.
use crate::sys::{self, IoVec};
use std::io;

/// Copy bytes of the program's memory, from `address` on, into `buf`.
/// Returns how many bytes came.
pub fn read(pid: i32, address: u64, buf: &mut [u8]) -> io::Result<usize> {
    let here = IoVec { base: buf.as_mut_ptr(), len: buf.len() };
    let there = IoVec { base: address as *mut u8, len: buf.len() };
    let n = unsafe { sys::process_vm_readv(pid, &here, 1, &there, 1, 0) };
    sys::check(n as i64).map(|n| n as usize)
}

/// A C string: the bytes from `address` up to the zero byte that ends it
/// (at most 4096). It is read one page at a time, because a read that runs
/// on into memory that is not there fails as a whole.
pub fn read_string(pid: i32, address: u64) -> io::Result<Vec<u8>> {
    let mut text = Vec::new();
    let mut at = address;
    while text.len() < 4096 {
        let to_page_end = 4096 - (at % 4096) as usize;
        let mut buf = vec![0u8; to_page_end];
        let n = read(pid, at, &mut buf)?;
        if let Some(zero) = buf[..n].iter().position(|&b| b == 0) {
            text.extend_from_slice(&buf[..zero]);
            return Ok(text);
        }
        text.extend_from_slice(&buf[..n]);
        at += n as u64;
    }
    Ok(text)
}

/// `len` bytes from `address`.
pub fn read_bytes(pid: i32, address: u64, len: usize) -> io::Result<Vec<u8>> {
    let mut buf = vec![0u8; len];
    let n = read(pid, address, &mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

/// A list of strings, such as the arguments of execve: 8-byte addresses one
/// after another, each of a C string, and 0 after the last one.
pub fn read_strings(pid: i32, address: u64) -> io::Result<Vec<Vec<u8>>> {
    let mut strings = Vec::new();
    for i in 0..256 {
        let mut word = [0u8; 8];
        read(pid, address + 8 * i, &mut word)?;
        let at = u64::from_ne_bytes(word);
        if at == 0 {
            break;
        }
        strings.push(read_string(pid, at)?);
    }
    Ok(strings)
}
