use super::ImageFormat;

pub const CROP: usize = 256;

// check before decoding: guards against decompression bombs
const MAX_PIXELS: usize = 64 * 1024 * 1024;

pub fn luma_crop(bytes: &[u8], format: ImageFormat) -> Option<Vec<f32>> {
    let (w, h, channels, pixels) = match format {
        ImageFormat::Png => decode_png(bytes)?,
        ImageFormat::Jpeg => decode_jpeg(bytes)?,
        ImageFormat::WebP => return None,
    };
    if w < CROP || h < CROP || pixels.len() < w * h * channels {
        return None;
    }
    let (x0, y0) = ((w - CROP) / 2, (h - CROP) / 2);
    let mut out = Vec::with_capacity(CROP * CROP);
    for y in y0..y0 + CROP {
        for x in x0..x0 + CROP {
            let p = &pixels[(y * w + x) * channels..][..channels];
            out.push(match channels {
                1 | 2 => p[0] as f32,
                _ => 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32,
            });
        }
    }
    Some(out)
}

fn decode_png(bytes: &[u8]) -> Option<(usize, usize, usize, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    if w.checked_mul(h)? > MAX_PIXELS {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    let channels = frame.color_type.samples();
    buf.truncate(frame.buffer_size());
    Some((w, h, channels, buf))
}

fn decode_jpeg(bytes: &[u8]) -> Option<(usize, usize, usize, Vec<u8>)> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    let mut decoder = zune_jpeg::JpegDecoder::new(ZCursor::new(bytes));
    decoder.decode_headers().ok()?;
    let info = decoder.info()?;
    let (w, h) = (info.width as usize, info.height as usize);
    if w * h > MAX_PIXELS {
        return None;
    }
    let channels = decoder.output_colorspace()?.num_components();
    let pixels = decoder.decode().ok()?;
    Some((w, h, channels, pixels))
}
