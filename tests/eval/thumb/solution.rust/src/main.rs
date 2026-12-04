//! thumb IN OUT MAXSIDE: a thumbnail of a JPEG or PNG, written as JPEG
//! (quality 85) or PNG by OUT's extension.

use std::io::Cursor;
use std::process::ExitCode;
use std::{env, fs};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("thumb: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let [_, input, output, max_side] = args else {
        return Err("usage: thumb IN OUT MAXSIDE".into());
    };
    let max_side: u32 = match max_side.parse() {
        Ok(n) if (1..=16384).contains(&n) => n,
        _ => return Err("MAXSIDE must be a number from 1 to 16384".into()),
    };
    let ext = output.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    let to_png = match ext.as_deref() {
        Some("png") => true,
        Some("jpg" | "jpeg") => false,
        _ => return Err("OUT must end in .jpg, .jpeg or .png".into()),
    };

    let data = fs::read(input).map_err(|_| format!("cannot read {input}"))?;
    let reader = ImageReader::new(Cursor::new(&data[..]))
        .with_guessed_format()
        .map_err(|e| format!("cannot read {input}: {e}"))?;
    let format = reader.format();
    if !matches!(format, Some(ImageFormat::Jpeg | ImageFormat::Png)) {
        return Err(format!("{input} is not a JPEG or PNG"));
    }
    // A truncated JPEG decodes without an error (the missing rows come out
    // gray), so the end of image marker is checked here.
    if format == Some(ImageFormat::Jpeg) && !jpeg_is_complete(&data) {
        return Err(format!("cannot decode {input}: the JPEG is truncated"));
    }
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("cannot decode {input}: {e}"))?;
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let img = DynamicImage::from_decoder(decoder).map_err(|e| format!("cannot decode {input}: {e}"))?;

    let gray = matches!(img.color().channel_count(), 1 | 2);
    let img = if to_png {
        img
    } else {
        if img.color().has_alpha() && !is_opaque(&img) {
            return Err(format!("{input} has transparency, which JPEG cannot hold"));
        }
        if gray {
            DynamicImage::ImageLuma8(img.to_luma8())
        } else {
            DynamicImage::ImageRgb8(img.to_rgb8())
        }
    };

    // The size as shown, then scaled in the stored orientation and turned.
    let turned = matches!(
        orientation,
        image::metadata::Orientation::Rotate90
            | image::metadata::Orientation::Rotate270
            | image::metadata::Orientation::Rotate90FlipH
            | image::metadata::Orientation::Rotate270FlipH
    );
    let (w, h) = if turned { (img.height(), img.width()) } else { (img.width(), img.height()) };
    let (tw, th) = fit(w, h, max_side);
    let (tw, th) = if turned { (th, tw) } else { (tw, th) };
    let mut thumb = img.resize_exact(tw, th, FilterType::Lanczos3);
    thumb.apply_orientation(orientation);

    let mut buf = Vec::new();
    let encoded = if to_png {
        thumb.write_with_encoder(PngEncoder::new(&mut buf))
    } else {
        thumb.write_with_encoder(JpegEncoder::new_with_quality(&mut buf, 85))
    };
    encoded.map_err(|e| format!("cannot encode: {e}"))?;
    if fs::write(output, &buf).is_err() {
        let _ = fs::remove_file(output);
        return Err(format!("cannot write {output}"));
    }
    Ok(())
}

/// The size whose longer side is `max`, the other side rounded half up
/// and at least 1.
fn fit(w: u32, h: u32, max: u32) -> (u32, u32) {
    let scale = |other: u32, longer: u32| {
        let v = (2 * u64::from(other) * u64::from(max) + u64::from(longer)) / (2 * u64::from(longer));
        v.max(1) as u32
    };
    if w >= h { (max, scale(h, w)) } else { (scale(w, h), max) }
}

fn is_opaque(img: &DynamicImage) -> bool {
    match img {
        DynamicImage::ImageLumaA8(i) => i.pixels().all(|p| p[1] == u8::MAX),
        DynamicImage::ImageRgba8(i) => i.pixels().all(|p| p[3] == u8::MAX),
        DynamicImage::ImageLumaA16(i) => i.pixels().all(|p| p[1] == u16::MAX),
        DynamicImage::ImageRgba16(i) => i.pixels().all(|p| p[3] == u16::MAX),
        _ => img.to_rgba8().pixels().all(|p| p[3] == u8::MAX),
    }
}

/// Whether the JPEG ends with its end of image marker (FF D9), allowing
/// trailing zero padding.
fn jpeg_is_complete(data: &[u8]) -> bool {
    let end = data.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    end >= 2 && data[end - 2..end] == [0xFF, 0xD9]
}
