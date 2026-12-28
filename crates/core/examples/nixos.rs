//! Developer driver until the CLI exists:
//! `cargo run -p sprue-core --example nixos -- images/embedded.toml [--test]`
use sprue_core::backend::{Backend, BuildDirs};
use sprue_core::config::Config;
use sprue_core::events::{JobContext, JobEvent};
use sprue_core::nixos::NixosBackend;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.first().ok_or("usage: nixos <config.toml> [--test]")?;
    let test = args.iter().any(|a| a == "--test");
    let cfg = Config::load(Path::new(path))?;
    let backend = NixosBackend;

    let missing: Vec<_> = backend
        .check_requirements()
        .into_iter()
        .filter(|t| !t.found)
        .collect();
    if !missing.is_empty() {
        return Err(format!("missing tools: {missing:#?}").into());
    }

    let dirs = BuildDirs::for_config(&cfg)?;
    println!("work: {}", dirs.work.display());
    let (ctx, events) = JobContext::new();
    let job = std::thread::spawn(move || {
        let result = (|| {
            backend.prepare(&cfg, &dirs, &ctx)?;
            let record = backend.build(&cfg, &dirs, &ctx)?;
            println!("{record:#?}");
            if test {
                backend.test(&cfg, Path::new(&record.iso_path), &dirs, &ctx)?;
            }
            Ok::<_, sprue_core::Error>(())
        })();
        ctx.finish(&result);
        result
    });
    for event in events {
        match event {
            JobEvent::Stage { name } => println!("=== {name}"),
            JobEvent::Log { line } => println!("{line}"),
            JobEvent::Error { step, message } => eprintln!("error in {step}: {message}"),
            JobEvent::Finished { success } => println!("finished, success: {success}"),
        }
    }
    job.join().map_err(|_| "job panicked")??;
    Ok(())
}
