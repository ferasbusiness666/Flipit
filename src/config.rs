//! Settings saved to %APPDATA%\Flipit\config.toml.

use crate::convert::{Format, Options};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::{fs, io};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    /// Move originals to the Recycle Bin after a successful conversion.
    pub delete_original: bool,
    /// Empty = same folder as the original.
    pub output_dir: String,
    pub notifications: bool,
    /// Formats shown in the right-click menu, in menu order.
    pub menu: Vec<Format>,
    pub jpg_quality: u8,
    pub webp_quality: u8,
    /// Fit within this many pixels. 0 = off.
    pub resize_max: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            delete_original: false,
            output_dir: String::new(),
            notifications: true,
            menu: Format::ALL.to_vec(),
            jpg_quality: 90,
            webp_quality: 85,
            resize_max: 0,
        }
    }
}

impl Config {
    /// %APPDATA%\Flipit
    pub fn dir() -> PathBuf {
        PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Flipit")
    }

    fn path() -> PathBuf {
        Self::dir().join("config.toml")
    }

    /// Missing or unreadable file = defaults.
    pub fn load() -> Config {
        fs::read_to_string(Self::path()).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::path();
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, toml::to_string(self).map_err(io::Error::other)?)
    }

    pub fn options(&self, format: Format) -> Options {
        let quality = if format == Format::Jpg { self.jpg_quality } else { self.webp_quality };
        Options {
            format,
            quality: quality.clamp(1, 100), // the file is hand-editable
            resize_max: self.resize_max,
            out_dir: (!self.output_dir.is_empty()).then(|| PathBuf::from(&self.output_dir)),
            delete_original: self.delete_original,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_round_trip_uses_format_ids() {
        let config = Config::default();
        let text = toml::to_string(&config).unwrap();
        for f in Format::ALL {
            assert!(text.contains(&format!("\"{}\"", f.id())), "{f:?} missing in:\n{text}");
        }
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), config);
        // Older/partial files fill in defaults.
        assert_eq!(toml::from_str::<Config>("jpg_quality = 70").unwrap().webp_quality, 85);
    }
}
