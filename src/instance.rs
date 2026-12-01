//! One Flipit run per right-click, however many files are selected.
//!
//! Explorer starts one process per selected file. The first one creates a named mutex and becomes
//! the primary: it listens on a named pipe and collects the other processes' files until they stop
//! arriving. The others send their files over the pipe, wait for an ack and exit. A process that
//! can't deliver (no pipe yet, or the primary already stopped listening) retries until it gets
//! through or becomes the next primary, so no file is dropped.

use crate::win::wide;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::FromRawHandle;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
use windows_sys::Win32::System::Pipes::*;
use windows_sys::Win32::System::Threading::CreateMutexW;

/// Per-session name; the pipe name below adds the user name since pipes aren't per-session.
const MUTEX: &str = r"Local\Flipit";
/// How long the primary waits for a first sibling. This is the delay a single-file convert pays.
const FIRST_WAIT: Duration = Duration::from_millis(200);
/// Once siblings arrive, Explorer keeps starting them at process-launch pace.
const NEXT_WAIT: Duration = Duration::from_millis(400);
const POLL: Duration = Duration::from_millis(2);
/// Sanity cap on one message (a path list from one process).
const MAX_MESSAGE: usize = 16 << 20;

/// Requests to run, grouped by action ("png", "more", …). `None` = handed to the primary process.
pub type Jobs = BTreeMap<String, Vec<PathBuf>>;

pub fn collect(action: &str, files: Vec<PathBuf>) -> Option<Jobs> {
    let message = encode(action, &files);
    let mutex = wide(MUTEX);
    loop {
        // The mutex object lives while any handle is open; the primary keeps its handle until exit.
        let handle = unsafe { CreateMutexW(null(), 0, mutex.as_ptr()) };
        if handle.is_null() || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            return Some(serve(action, files)); // null: no mutex possible, just do the work ourselves
        }
        unsafe { CloseHandle(handle) };
        if send(&message) {
            return None;
        }
        sleep(POLL);
    }
}

fn pipe_name() -> String {
    format!(r"\\.\pipe\Flipit-{}", std::env::var("USERNAME").unwrap_or_default())
}

/// Client side: length-prefixed message, then wait for the primary's 1-byte ack.
fn send(message: &[u8]) -> bool {
    let Ok(mut pipe) = OpenOptions::new().read(true).write(true).open(pipe_name()) else {
        return false; // not created yet, busy with another sibling, or closed: retry
    };
    let mut ack = [0u8; 1];
    pipe.write_all(&(message.len() as u32).to_le_bytes()).is_ok()
        && pipe.write_all(message).is_ok()
        && pipe.read_exact(&mut ack).is_ok()
}

/// Primary side: accept siblings one at a time until none shows up for a while, then close the pipe.
fn serve(action: &str, files: Vec<PathBuf>) -> Jobs {
    let mut jobs = Jobs::new();
    jobs.entry(action.to_string()).or_default().extend(files);
    let name = wide(pipe_name());
    let mut wait = FIRST_WAIT;
    loop {
        // Non-blocking mode only so ConnectNamedPipe can be polled with a deadline.
        let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS;
        let pipe = unsafe { CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX, mode, PIPE_UNLIMITED_INSTANCES, 512, 64 << 10, 0, null()) };
        if pipe == INVALID_HANDLE_VALUE {
            return jobs;
        }
        let deadline = Instant::now() + wait;
        let connected = loop {
            // In non-blocking mode a connected client is reported as ERROR_PIPE_CONNECTED.
            if unsafe { ConnectNamedPipe(pipe, null_mut()) } == 0 && unsafe { GetLastError() } == ERROR_PIPE_CONNECTED {
                break true;
            }
            if Instant::now() >= deadline {
                break false;
            }
            sleep(POLL);
        };
        if !connected {
            // A sibling that sneaks in before this close never gets its ack, so it retries later.
            unsafe { CloseHandle(pipe) };
            return jobs;
        }
        if let Some((action, files)) = receive(pipe).as_deref().and_then(decode) {
            jobs.entry(action).or_default().extend(files);
        }
        wait = NEXT_WAIT;
    }
}

/// Reads one message and acks it. Takes ownership of (and closes) the pipe handle.
fn receive(pipe: HANDLE) -> Option<Vec<u8>> {
    let blocking = PIPE_READMODE_BYTE | PIPE_WAIT;
    unsafe { SetNamedPipeHandleState(pipe, &blocking, null(), null()) };
    let mut pipe = unsafe { File::from_raw_handle(pipe) };
    let mut len = [0u8; 4];
    pipe.read_exact(&mut len).ok()?;
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_MESSAGE {
        return None;
    }
    let mut message = vec![0; len];
    pipe.read_exact(&mut message).ok()?;
    pipe.write_all(&[1]).ok()?;
    let _ = pipe.sync_all(); // waits until the sibling has read the ack, so closing can't drop it
    Some(message)
}

/// UTF-16 `action \0 path \0 path \0 …`, lossless for any Windows path.
fn encode(action: &str, files: &[PathBuf]) -> Vec<u8> {
    let mut units: Vec<u16> = action.encode_utf16().chain(Some(0)).collect();
    for file in files {
        units.extend(file.as_os_str().encode_wide().chain(Some(0)));
    }
    units.iter().flat_map(|u| u.to_le_bytes()).collect()
}

fn decode(bytes: &[u8]) -> Option<(String, Vec<PathBuf>)> {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let mut parts = units.split(|&u| u == 0).filter(|p| !p.is_empty());
    let action = String::from_utf16(parts.next()?).ok()?;
    Some((action, parts.map(|p| PathBuf::from(OsString::from_wide(p))).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_round_trip() {
        let files = vec![PathBuf::from(r"C:\photos\a b.jpg"), PathBuf::from(r"D:\ünï\çödé 😀.png")];
        assert_eq!(decode(&encode("webp-lossless", &files)), Some(("webp-lossless".into(), files)));
    }
}
