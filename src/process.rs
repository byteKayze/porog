use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub fn run(program: &Path, args: &[&std::ffi::OsStr], timeout: Duration) -> Result<String, &'static str> {
    let mut child = Command::new(program).args(args).stdin(Stdio::null())
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| "launch")?;
    let out = child.stdout.take().ok_or("pipe")?;
    let err = child.stderr.take().ok_or("pipe")?;
    let (tx, rx) = mpsc::channel();
    let tx2 = tx.clone();
    fn read_bounded<R: Read>(mut pipe: R, max: usize) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut chunk = [0; 8192];
        loop {
            let count = pipe.read(&mut chunk)?;
            if count == 0 { return Ok(bytes); }
            if bytes.len() + count > max { return Err(io::Error::other("limit")); }
            bytes.extend_from_slice(&chunk[..count]);
        }
    }
    thread::spawn(move || { let _ = tx.send((0, read_bounded(out, 256 * 1024))); });
    thread::spawn(move || { let _ = tx2.send((1, read_bounded(err, 64 * 1024))); });
    let started = Instant::now();
    let (mut output, mut stderr_done, mut status) = (None, false, None);
    let result = loop {
        while let Ok((id, data)) = rx.try_recv() {
            match data { Ok(v) if id == 0 => output = Some(v), Ok(_) => stderr_done = true,
                Err(_) => { let _ = child.kill(); let _ = child.wait(); return Err("output-limit-or-io"); } }
        }
        if status.is_none() {
            match child.try_wait() { Ok(s) => status = s, Err(_) => break Err("wait") }
        }
        if let Some(s) = status {
            if !s.success() { break Err("nonzero"); }
            if stderr_done {
                if let Some(v) = output.take() { break String::from_utf8(v).map_err(|_| "non-utf8"); }
            }
        }
        if started.elapsed() >= timeout { break Err("timeout"); }
        thread::sleep(Duration::from_millis(5));
    };
    if result.is_err() { let _ = child.kill(); let _ = child.wait(); }
    result
}
