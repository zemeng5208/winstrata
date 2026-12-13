use std::io::{self, Read, Write};

fn main() {
    let pid = std::process::id();
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{pid}");
    let _ = out.flush();
    let mut buf = [0u8; 1];
    let _ = io::stdin().read(&mut buf);
}
