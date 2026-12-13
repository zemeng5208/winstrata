use std::io::{self, Read};
use std::process::ExitCode;

#[cfg(windows)]
mod scm;

use winstrata_service::{Endpoint, Service};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("winstrata-service: {error}");
            ExitCode::from(1)
        }
    }
}

fn run() -> io::Result<()> {
    #[cfg(windows)]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--service")) {
        return scm::dispatch();
    }
    let endpoint = Endpoint::user_default()?;
    let mut service = Service::listen_catalog(endpoint)?;
    eprintln!("listening {}", service.address());
    let mut byte = [0];
    let _ = io::stdin().read(&mut byte);
    service.shutdown();
    Ok(())
}
