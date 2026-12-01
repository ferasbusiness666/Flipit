//! Still images: decode once, orient, resize, encode in memory.

use super::{Format, Options};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage};
use std::io::Cursor;
use std::path::Path;

/// ICO can't hold anything bigger.
const ICO_MAX: u32 = 256;

pub fn convert(src: &Path, opts: &Options) -> Result<Vec<u8>, String> {
    decode(src)
        .and_then(|img| encode(resize(img, opts), opts))
        .map_err(|e| e.to_string())
}

fn decode(src: &Path) -> image::ImageResult<DynamicImage> {
    // Sniff the content, so a mislabeled extension still works.
    let mut decoder = ImageReader::open(src)?.with_guessed_format()?.into_decoder()?;
    let orientation = decoder.orientation()?; // phone photos store rotation in EXIF
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok(img)
}

fn resize(img: DynamicImage, opts: &Options) -> DynamicImage {
    let max = match (opts.format, opts.resize_max) {
        (Format::Ico, 0) => ICO_MAX,
        (Format::Ico, n) => n.min(ICO_MAX),
        (_, n) => n,
    };
    if max == 0 || (img.width() <= max && img.height() <= max) {
        return img;
    }
    img.resize(max, max, FilterType::Lanczos3) // keeps aspect ratio
}

fn encode(img: DynamicImage, opts: &Options) -> image::ImageResult<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    let format = match opts.format {
        Format::Webp | Format::WebpLossless => return webp(&img, opts),
        Format::Jpg => {
            let encoder = JpegEncoder::new_with_quality(&mut out, opts.quality);
            DynamicImage::ImageRgb8(flatten_on_white(&img)).write_with_encoder(encoder)?;
            return Ok(out.into_inner());
        }
        Format::Png => ImageFormat::Png,
        Format::Bmp => ImageFormat::Bmp,
        Format::Gif => ImageFormat::Gif,
        Format::Ico => ImageFormat::Ico,
        Format::Tiff => ImageFormat::Tiff,
    };
    // `write_to` converts pixel types the target can't store (e.g. 16-bit → 8-bit for BMP).
    img.write_to(&mut out, format)?;
    Ok(out.into_inner())
}

/// JPG has no alpha; transparent areas would turn black, so blend them onto white.
fn flatten_on_white(img: &DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let blend = |c: u8| ((c as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8;
        image::Rgb([blend(r), blend(g), blend(b)])
    })
}

/// libwebp, because the `image` crate only writes lossless WebP.
fn webp(img: &DynamicImage, opts: &Options) -> image::ImageResult<Vec<u8>> {
    let (w, h) = (img.width(), img.height());
    let lossless = opts.format == Format::WebpLossless;
    let pixels;
    let encoder = if img.color().has_alpha() {
        pixels = img.to_rgba8().into_raw();
        webp::Encoder::from_rgba(&pixels, w, h)
    } else {
        pixels = img.to_rgb8().into_raw();
        webp::Encoder::from_rgb(&pixels, w, h)
    };
    // encode_simple returns an error instead of panicking (WebP is limited to 16383 px).
    let mem = encoder
        .encode_simple(lossless, opts.quality as f32)
        .map_err(|e| image::ImageError::IoError(std::io::Error::other(format!("WebP encoding failed: {e:?}"))))?;
    Ok(mem.to_vec())
}
