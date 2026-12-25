// SPDX-License-Identifier: Apache-2.0

//! A `conpty.dll` in the current directory is not what opens the terminal
//! (terminal-en-el-panel 2.1; measured in
//! docs/research/terminal-en-el-panel-medida.md, finding 2).
//!
//! `portable-pty` loads an optional `conpty.dll` by name, and the desktop's
//! current directory can be a cloned repository. This file holds a single test
//! because it changes the process's current directory, which no other test in
//! the same process should have to share.

#![cfg(windows)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use meltemi_desktop::terminal::{Output, Shell, Sink, Size, Terminal, harden_library_search};
use windows_sys::Win32::Foundation::FreeLibrary;
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, LoadLibraryW};

/// Where `LoadLibraryW("conpty.dll")` finds it right now, if anywhere.
fn where_conpty_loads_from() -> Option<PathBuf> {
    let name: Vec<u16> = "conpty.dll".encode_utf16().chain(Some(0)).collect();
    // SAFETY: a NUL-terminated wide string that outlives the call.
    let module = unsafe { LoadLibraryW(name.as_ptr()) };
    if module.is_null() {
        return None;
    }
    let mut buffer = vec![0u16; 1024];
    // SAFETY: the module is loaded and the buffer's length is the one given.
    let length = unsafe {
        GetModuleFileNameW(
            module,
            buffer.as_mut_ptr(),
            u32::try_from(buffer.len()).expect("small"),
        )
    };
    // SAFETY: releasing the reference this function took.
    unsafe {
        FreeLibrary(module);
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buffer[..length as usize],
    )))
}

#[test]
fn a_conpty_dll_in_the_current_directory_is_never_loaded() {
    let planted = tempfile::tempdir().expect("a folder standing for a cloned repository");
    let system =
        PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot")).join("System32");
    // A genuine Microsoft library under the planted name: it shows which
    // directory the loader searches, and runs nothing of ours.
    std::fs::copy(
        system.join("version.dll"),
        planted.path().join("conpty.dll"),
    )
    .expect("planting the library");
    std::env::set_current_dir(planted.path()).expect("entering the folder");

    // The defect, reproduced: without the hardening, the loader takes it.
    let found = where_conpty_loads_from().expect("the planted library is found");
    // Both canonical: a temporary folder can be named by its short 8.3 form,
    // and the loader answers with the long one.
    let canonical = |path: &std::path::Path| path.canonicalize().expect("a canonical path");
    assert!(
        canonical(&found).starts_with(canonical(planted.path())),
        "the loader found {found:?}; this test only means something if the \
         default order reaches the current directory"
    );

    // And prevented.
    assert!(harden_library_search(), "the search order is made safe");
    assert_eq!(
        where_conpty_loads_from(),
        None,
        "after the hardening, a conpty.dll in the current directory is still loaded"
    );

    // The terminal still opens, from the system's own ConPTY.
    let printed = Arc::new(Mutex::new(Vec::<u8>::new()));
    let into = Arc::clone(&printed);
    let sink: Sink = Arc::new(move |output| {
        if let Output::Bytes(bytes) = output {
            into.lock().expect("lock").extend_from_slice(&bytes);
        }
    });
    let cmd = system.join("cmd.exe");
    let terminal = Terminal::open(
        &Shell {
            program: cmd,
            args: vec!["/d".into()],
        },
        &planted.path().display().to_string(),
        Size {
            cols: 120,
            rows: 30,
        },
        sink,
    )
    .expect("the terminal opens");
    let deadline = Instant::now() + Duration::from_secs(10);
    while printed.lock().expect("lock").is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        !printed.lock().expect("lock").is_empty(),
        "the pseudoconsole produced nothing"
    );
    drop(terminal);
    std::env::set_current_dir(std::env::temp_dir()).expect("leaving the folder");
}
