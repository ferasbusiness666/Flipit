#![cfg_attr(not(test), windows_subsystem = "windows")] // no console flash on right-click
#![cfg_attr(not(windows), allow(dead_code))] // only the converter is built off Windows (for tests)

mod config;
mod convert;
#[cfg(windows)]
mod gui;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod win;

#[cfg(not(windows))]
fn main() {
    eprintln!("Flipit runs on Windows only.");
}

#[cfg(windows)]
use {
    config::Config,
    convert::{Format, Job, Options, Report},
    std::path::PathBuf,
    std::time::Duration,
};

/// More files than this always get a progress window…
#[cfg(windows)]
const BIG_BATCH: usize = 10;
/// …and so does any batch still running after this long.
#[cfg(windows)]
const SLOW: Duration = Duration::from_secs(2);

#[cfg(windows)]
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let arg = |i: usize| args.get(i).and_then(|a| a.to_str()).unwrap_or("");
    let (action, files) = match arg(0) {
        "" => return gui::settings(),
        "--register" | "--unregister" => return register(arg(0) == "--register"),
        "--more" => ("more", &args[1..]),
        "--to" if Format::from_id(arg(1)).is_some() => (arg(1), &args[2..]),
        _ => usage(),
    };
    // Absolute: the primary process may have another working directory, and the Recycle Bin needs them.
    let files = files.iter().filter_map(|f| std::path::absolute(f).ok()).collect();
    // Explorer starts one process per selected file; only the first one gets jobs back.
    let config = Config::load();
    for (action, files) in instance::collect(action, files).unwrap_or_default() {
        run(&action, files, &config);
    }
}

#[cfg(windows)]
fn run(action: &str, files: Vec<PathBuf>, config: &Config) {
    if files.is_empty() {
        return;
    }
    let (job, report) = if action == "more" {
        let Some(job) = gui::more_options(files, config) else { return };
        (job, None) // its window already showed the progress
    } else {
        let Some(format) = Format::from_id(action) else { return };
        // A mixed selection runs "to PNG" on the PNGs too; don't make " (1)" copies of them.
        let files: Vec<_> = files.into_iter().filter(|f| !format.matches(f)).collect();
        if files.is_empty() {
            return;
        }
        let job = Job::start(files, config.options(format));
        let report = if job.total > BIG_BATCH { None } else { job.wait(SLOW) };
        if report.is_none() {
            gui::progress(&job); // if no window can open, we just keep waiting below
        }
        (job, report)
    };
    let opts = job.opts.clone();
    finish(report.unwrap_or_else(|| job.finish()), &opts, config.notifications);
}

#[cfg(windows)]
fn finish(report: Report, opts: &Options, notifications: bool) {
    let (title, mut body) = report.summary();
    let recycled = !opts.delete_original || win::recycle(&report.converted);
    if !recycled {
        body = format!("{body}\nOriginals were not moved to the Recycle Bin.").trim().to_string();
    }
    if notifications || !report.failed.is_empty() || !recycled {
        win::toast(&title, &body);
    }
}

#[cfg(windows)]
fn register(on: bool) {
    win::attach_console();
    let result = if on { menu::register(&Config::load()) } else { menu::unregister() };
    match result {
        Ok(()) if on => println!("Flipit: right-click menu registered."),
        Ok(()) => println!("Flipit: right-click menu removed."),
        Err(e) => {
            eprintln!("Flipit: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(windows)]
fn usage() -> ! {
    win::attach_console();
    let formats: Vec<_> = Format::ALL.iter().map(|f| f.id()).collect();
    eprintln!(
        "Usage:\n  flipit                      settings\n  flipit --to <format> FILES  convert ({})\n  flipit --more FILES         pick options for these files\n  flipit --register           add the right-click menu\n  flipit --unregister         remove it",
        formats.join(", ")
    );
    std::process::exit(2);
}
