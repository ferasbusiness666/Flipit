//! What Flipit can convert to, and the batch runner.
//! Codecs live in `image.rs`; a video backend would sit next to it and be picked in `encode_file`.

mod image;

use rayon::prelude::*;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")] // same strings as `id()`
pub enum Format {
    Png,
    Jpg,
    Webp,
    WebpLossless,
    Bmp,
    Gif,
    Ico,
    Tiff,
}

impl Format {
    pub const ALL: [Format; 8] = [
        Format::Png,
        Format::Jpg,
        Format::Webp,
        Format::WebpLossless,
        Format::Bmp,
        Format::Gif,
        Format::Ico,
        Format::Tiff,
    ];

    /// Stable id used on the command line, in config.toml and in registry key names.
    pub fn id(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpg => "jpg",
            Format::Webp => "webp",
            Format::WebpLossless => "webp-lossless",
            Format::Bmp => "bmp",
            Format::Gif => "gif",
            Format::Ico => "ico",
            Format::Tiff => "tiff",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Png => "PNG",
            Format::Jpg => "JPG",
            Format::Webp => "WebP",
            Format::WebpLossless => "WebP (lossless)",
            Format::Bmp => "BMP",
            Format::Gif => "GIF",
            Format::Ico => "ICO",
            Format::Tiff => "TIFF",
        }
    }

    /// Extension of the output file.
    pub fn ext(self) -> &'static str {
        match self {
            Format::WebpLossless => "webp",
            f => f.id(),
        }
    }

    /// File extensions that already are this format; the menu hides this entry on them.
    pub fn input_exts(self) -> &'static [&'static str] {
        match self {
            Format::Png => &["png"],
            Format::Jpg => &["jpg", "jpeg", "jfif"],
            Format::Webp | Format::WebpLossless => &["webp"],
            Format::Bmp => &["bmp"],
            Format::Gif => &["gif"],
            Format::Ico => &["ico"],
            Format::Tiff => &["tif", "tiff"],
        }
    }

    /// Whether the file's extension says it already is this format.
    pub fn matches(self, path: &Path) -> bool {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        self.input_exts().contains(&ext.as_str())
    }

    pub fn from_id(id: &str) -> Option<Format> {
        Format::ALL.into_iter().find(|f| f.id() == id)
    }

    /// Whether the quality setting applies.
    pub fn lossy(self) -> bool {
        matches!(self, Format::Jpg | Format::Webp)
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub format: Format,
    /// 1–100, used by JPG and lossy WebP.
    pub quality: u8,
    /// Fit within this many pixels (downscale only). 0 = keep size.
    pub resize_max: u32,
    /// None = next to the source file.
    pub out_dir: Option<PathBuf>,
    pub delete_original: bool,
}

pub struct Report {
    pub format: Format,
    pub total: usize,
    /// Sources that converted fine (these are the ones to recycle when deleting originals).
    pub converted: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
}

/// Converts all files in parallel. `done` counts finished files, for a progress bar.
/// Deleting originals is left to the caller (it's a Windows shell call).
pub fn run_batch(paths: &[PathBuf], opts: &Options, done: &AtomicUsize) -> Report {
    if let Some(dir) = &opts.out_dir {
        let _ = fs::create_dir_all(dir); // a failure shows up as a per-file write error
    }
    let results: Vec<_> = paths
        .par_iter()
        .map(|src| {
            let result = convert_file(src, opts);
            done.fetch_add(1, Ordering::Relaxed);
            (src.clone(), result)
        })
        .collect();

    let mut report = Report { format: opts.format, total: paths.len(), converted: vec![], failed: vec![] };
    for (src, result) in results {
        match result {
            Ok(_) => report.converted.push(src),
            Err(e) => report.failed.push((src, e)),
        }
    }
    report
}

/// A batch running on a worker thread, so a window can show its progress.
pub struct Job {
    pub total: usize,
    pub done: Arc<AtomicUsize>,
    pub opts: Options,
    report: mpsc::Receiver<Report>,
}

impl Job {
    pub fn start(paths: Vec<PathBuf>, opts: Options) -> Job {
        let (tx, report) = mpsc::channel();
        let total = paths.len();
        let done = Arc::new(AtomicUsize::new(0));
        let (worker_done, worker_opts) = (done.clone(), opts.clone());
        std::thread::spawn(move || tx.send(run_batch(&paths, &worker_opts, &worker_done)));
        Job { total, done, opts, report }
    }

    /// The report, if the job finishes within `timeout`.
    pub fn wait(&self, timeout: std::time::Duration) -> Option<Report> {
        self.report.recv_timeout(timeout).ok()
    }

    pub fn finish(self) -> Report {
        self.report.recv().expect("conversion worker died")
    }
}

fn convert_file(src: &Path, opts: &Options) -> Result<PathBuf, String> {
    let bytes = image::convert(src, opts)?;
    let dir = opts.out_dir.as_deref().or(src.parent()).unwrap_or(Path::new("."));
    let stem = src.file_stem().unwrap_or(OsStr::new("image"));
    write_new(dir, stem, opts.format.ext(), &bytes).map_err(|e| e.to_string())
}

/// Writes `stem.ext`, or `stem (1).ext`, `stem (2).ext`, … Never overwrites, even when
/// parallel jobs race for the same name (`create_new` is atomic).
fn write_new(dir: &Path, stem: &OsStr, ext: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let mut n = 0;
    loop {
        let mut name = stem.to_os_string();
        if n > 0 {
            name.push(format!(" ({n})"));
        }
        name.push(".");
        name.push(ext);
        let path = dir.join(name);
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes) {
                    drop(file);
                    let _ = fs::remove_file(&path); // don't leave a truncated image behind
                    return Err(e);
                }
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    }
}

impl Report {
    /// Toast title and body, e.g. "Converted 20 files to PNG".
    pub fn summary(&self) -> (String, String) {
        let files = if self.total == 1 { "file" } else { "files" };
        let label = self.format.label();
        if self.failed.is_empty() {
            return (format!("Converted {} {files} to {label}", self.total), String::new());
        }
        let title = format!("Converted {} of {} {files} to {label}", self.converted.len(), self.total);
        let mut lines: Vec<String> = self
            .failed
            .iter()
            .take(3)
            .map(|(p, e)| format!("{}: {e}", p.file_name().unwrap_or(p.as_os_str()).to_string_lossy()))
            .collect();
        if self.failed.len() > 3 {
            lines.push(format!("+{} more failed", self.failed.len() - 3));
        }
        (title, lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::image::{DynamicImage, ImageReader, Rgba, RgbaImage};

    fn tmp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flipit-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 300x200 image, left half transparent.
    fn sample(dir: &Path) -> PathBuf {
        let img = RgbaImage::from_fn(300, 200, |x, _| if x < 150 { Rgba([0, 0, 0, 0]) } else { Rgba([200, 30, 30, 255]) });
        let path = dir.join("sample.png");
        img.save(&path).unwrap();
        path
    }

    fn opts(format: Format) -> Options {
        Options { format, quality: 85, resize_max: 0, out_dir: None, delete_original: false }
    }

    fn open(path: &Path) -> DynamicImage {
        ImageReader::open(path).unwrap().with_guessed_format().unwrap().decode().unwrap()
    }

    #[test]
    fn every_format_round_trips() {
        let dir = tmp_dir("all");
        let src = sample(&dir);
        for format in Format::ALL {
            let out = convert_file(&src, &opts(format)).unwrap_or_else(|e| panic!("{format:?}: {e}"));
            assert_eq!(out.extension().unwrap(), format.ext());
            let img = open(&out);
            let expected = if format == Format::Ico { (256, 171) } else { (300, 200) };
            assert_eq!((img.width(), img.height()), expected, "{format:?}");
        }
    }

    #[test]
    fn jpg_puts_transparency_on_white() {
        let dir = tmp_dir("jpg");
        let out = convert_file(&sample(&dir), &opts(Format::Jpg)).unwrap();
        let px = open(&out).to_rgb8().get_pixel(10, 10).0;
        assert!(px.iter().all(|&c| c > 240), "expected white, got {px:?}");
    }

    #[test]
    fn resize_fits_and_never_upscales() {
        let dir = tmp_dir("resize");
        let src = sample(&dir);
        let out = convert_file(&src, &Options { resize_max: 150, ..opts(Format::Png) }).unwrap();
        assert_eq!((open(&out).width(), open(&out).height()), (150, 100));
        let out = convert_file(&src, &Options { resize_max: 1000, ..opts(Format::Png) }).unwrap();
        assert_eq!(open(&out).width(), 300);
    }

    #[test]
    fn matches_own_extensions_case_insensitively() {
        assert!(Format::Jpg.matches(Path::new(r"C:\a\PHOTO.JPEG")));
        assert!(Format::WebpLossless.matches(Path::new("x.webp")));
        assert!(!Format::Png.matches(Path::new("x.jpg")));
        assert!(!Format::Png.matches(Path::new("png")));
    }

    #[test]
    fn never_overwrites() {
        let dir = tmp_dir("names");
        let src = sample(&dir);
        let paths = vec![src.clone(), src.clone(), src];
        let report = run_batch(&paths, &opts(Format::Webp), &AtomicUsize::new(0));
        assert_eq!(report.converted.len(), 3);
        for name in ["sample.webp", "sample (1).webp", "sample (2).webp"] {
            assert!(dir.join(name).exists(), "{name}");
        }
    }

    #[test]
    fn reports_failures() {
        let dir = tmp_dir("fail");
        let bad = dir.join("notes.png");
        fs::write(&bad, b"not an image").unwrap();
        let report = run_batch(&[sample(&dir), bad], &opts(Format::Jpg), &AtomicUsize::new(0));
        let (title, body) = report.summary();
        assert_eq!(title, "Converted 1 of 2 files to JPG");
        assert!(body.starts_with("notes.png: "), "{body}");
        assert!(!dir.join("notes.jpg").exists());
    }
}
