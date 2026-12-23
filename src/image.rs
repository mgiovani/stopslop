// format comes from magic bytes, never the extension

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    WebP,
}

#[derive(Debug, Clone)]
pub struct MetaField {
    pub key: String,
    // UTF-16 EXIF UserComment evades the printable extract
    pub value: String,
    pub offset: usize,
    pub compressed: bool,
}

#[derive(Debug)]
pub struct ImageDoc {
    pub format: ImageFormat,
    pub fields: Vec<MetaField>,
    pub bytes: Vec<u8>,
}

// hostile PNGs can carry millions of empty chunks
const MAX_FIELDS: usize = 256;

const MAX_FIELD_BYTES: usize = 64 * 1024;

const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

impl ImageDoc {
    pub fn parse(bytes: &[u8]) -> Option<ImageDoc> {
        if bytes.starts_with(&PNG_SIGNATURE) {
            Some(ImageDoc {
                format: ImageFormat::Png,
                fields: parse_png(bytes),
                bytes: bytes.to_vec(),
            })
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            Some(ImageDoc {
                format: ImageFormat::Jpeg,
                fields: parse_jpeg(bytes),
                bytes: bytes.to_vec(),
            })
        } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(ImageDoc {
                format: ImageFormat::WebP,
                fields: parse_webp(bytes),
                bytes: bytes.to_vec(),
            })
        } else {
            None
        }
    }
}

fn push_field(
    fields: &mut Vec<MetaField>,
    key: String,
    value: String,
    offset: usize,
    compressed: bool,
) {
    fields.push(MetaField {
        key: truncate_value(key),
        value: truncate_value(value),
        offset,
        compressed,
    });
}

fn truncate_value(mut s: String) -> String {
    if s.len() > MAX_FIELD_BYTES {
        let mut end = MAX_FIELD_BYTES;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
    }
    s
}

// cap input first: Latin-1 bytes double in UTF-8
fn latin1_lossy(bytes: &[u8]) -> String {
    let cap = bytes.len().min(MAX_FIELD_BYTES / 2);
    bytes[..cap].iter().map(|&b| b as char).collect()
}

// cap input first: lossy UTF-8 can triple size
fn utf8_lossy_bounded(bytes: &[u8]) -> String {
    let cap = bytes.len().min(MAX_FIELD_BYTES / 3);
    String::from_utf8_lossy(&bytes[..cap]).into_owned()
}

fn split_null(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let pos = data.iter().position(|&b| b == 0)?;
    Some((&data[..pos], &data[pos + 1..]))
}

// skip bogus chunk types, or they hide others
fn parse_png(bytes: &[u8]) -> Vec<MetaField> {
    let mut fields = Vec::new();
    let mut pos = PNG_SIGNATURE.len();
    while fields.len() < MAX_FIELDS {
        let chunk_start = pos;
        let Some(len_bytes) = bytes.get(pos..pos + 4) else {
            break;
        };
        let len = u32::from_be_bytes(len_bytes.try_into().unwrap()) as usize;
        let type_start = pos + 4;
        let Some(type_bytes) = bytes.get(type_start..type_start + 4) else {
            break;
        };
        let data_start = type_start + 4;
        let Some(data_end) = data_start.checked_add(len) else {
            break;
        };
        let Some(data) = bytes.get(data_start..data_end) else {
            break;
        };
        let Some(crc_end) = data_end.checked_add(4) else {
            break;
        };
        if bytes.get(data_end..crc_end).is_none() {
            break;
        }
        if type_bytes.iter().all(u8::is_ascii_alphabetic) {
            let chunk_type = std::str::from_utf8(type_bytes).unwrap();
            if chunk_type == "IEND" {
                break;
            }
            match chunk_type {
                "tEXt" => {
                    if let Some((keyword, value)) = split_null(data) {
                        push_field(
                            &mut fields,
                            latin1_lossy(keyword),
                            latin1_lossy(value),
                            chunk_start,
                            false,
                        );
                    }
                }
                "zTXt" => {
                    if let Some((keyword, _rest)) = split_null(data) {
                        push_field(
                            &mut fields,
                            latin1_lossy(keyword),
                            String::new(),
                            chunk_start,
                            true,
                        );
                    }
                }
                "iTXt" => {
                    if let Some(field) = parse_itxt(data, chunk_start) {
                        fields.push(field);
                    }
                }
                "caBX" | "eXIf" => {
                    push_field(
                        &mut fields,
                        chunk_type.to_string(),
                        printable(data),
                        chunk_start,
                        false,
                    );
                }
                _ => {}
            }
        }
        pos = crc_end;
    }
    fields
}

fn parse_itxt(data: &[u8], offset: usize) -> Option<MetaField> {
    let (keyword, rest) = split_null(data)?;
    let &compression_flag = rest.first()?;
    let after_flags = rest.get(2..)?;
    let (_lang_tag, rest) = split_null(after_flags)?;
    let (_translated_keyword, text) = split_null(rest)?;
    let (value, compressed) = if compression_flag == 1 {
        (String::new(), true)
    } else {
        (utf8_lossy_bounded(text), false)
    };
    Some(MetaField {
        key: truncate_value(latin1_lossy(keyword)),
        value: truncate_value(value),
        offset,
        compressed,
    })
}

const JPEG_EXIF_PREFIX: &[u8] = b"Exif\0\0";
const JPEG_XMP_PREFIX: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const JPEG_C2PA_PREFIX: &[u8] = b"JP";
const JPEG_IPTC_PREFIX: &[u8] = b"Photoshop 3.0\0";

// past SOS is scan data, not segments
fn parse_jpeg(bytes: &[u8]) -> Vec<MetaField> {
    let mut fields = Vec::new();
    let mut pos = 2usize;
    while fields.len() < MAX_FIELDS {
        if bytes.get(pos) != Some(&0xFF) {
            break;
        }
        pos += 1;
        while bytes.get(pos) == Some(&0xFF) {
            pos += 1;
        }
        let Some(&marker) = bytes.get(pos) else {
            break;
        };
        pos += 1;
        if marker == 0xDA {
            break;
        }
        if matches!(marker, 0xD0..=0xD9) || marker == 0x01 {
            continue;
        }
        let seg_start = pos;
        let Some(len_bytes) = bytes.get(pos..pos + 2) else {
            break;
        };
        let seg_len = u16::from_be_bytes(len_bytes.try_into().unwrap()) as usize;
        if seg_len < 2 {
            break;
        }
        let payload_start = pos + 2;
        let Some(payload_end) = seg_start.checked_add(seg_len) else {
            break;
        };
        let Some(payload) = bytes.get(payload_start..payload_end) else {
            break;
        };
        match marker {
            0xE1 if payload.starts_with(JPEG_EXIF_PREFIX) => {
                push_field(
                    &mut fields,
                    "Exif".to_string(),
                    printable(&payload[JPEG_EXIF_PREFIX.len()..]),
                    seg_start,
                    false,
                );
            }
            0xE1 if payload.starts_with(JPEG_XMP_PREFIX) => {
                // u16 segment length already bounds the payload
                push_field(
                    &mut fields,
                    "XMP".to_string(),
                    String::from_utf8_lossy(&payload[JPEG_XMP_PREFIX.len()..]).into_owned(),
                    seg_start,
                    false,
                );
            }
            0xEB if payload.starts_with(JPEG_C2PA_PREFIX) => {
                push_field(
                    &mut fields,
                    "c2pa".to_string(),
                    printable(&payload[JPEG_C2PA_PREFIX.len()..]),
                    seg_start,
                    false,
                );
            }
            0xED if payload.starts_with(JPEG_IPTC_PREFIX) => {
                push_field(
                    &mut fields,
                    "IPTC".to_string(),
                    printable(&payload[JPEG_IPTC_PREFIX.len()..]),
                    seg_start,
                    false,
                );
            }
            _ => {}
        }
        pos = payload_end;
    }
    fields
}

// little-endian; even padding is not counted in size
fn parse_webp(bytes: &[u8]) -> Vec<MetaField> {
    let mut fields = Vec::new();
    let mut pos = 12usize;
    while fields.len() < MAX_FIELDS {
        let chunk_start = pos;
        let Some(fourcc) = bytes.get(pos..pos + 4) else {
            break;
        };
        let fourcc: [u8; 4] = fourcc.try_into().unwrap();
        pos += 4;
        let Some(size_bytes) = bytes.get(pos..pos + 4) else {
            break;
        };
        let size = u32::from_le_bytes(size_bytes.try_into().unwrap()) as usize;
        pos += 4;
        let Some(payload_end) = pos.checked_add(size) else {
            break;
        };
        let Some(payload) = bytes.get(pos..payload_end) else {
            break;
        };
        match &fourcc {
            b"EXIF" => push_field(
                &mut fields,
                "Exif".to_string(),
                utf8_lossy_bounded(payload),
                chunk_start,
                false,
            ),
            b"XMP " => push_field(
                &mut fields,
                "XMP".to_string(),
                utf8_lossy_bounded(payload),
                chunk_start,
                false,
            ),
            _ => {}
        }
        pos = payload_end + (size % 2);
    }
    fields
}

// shortcut: cannot tell which EXIF tag a string
fn printable(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut run_start = None;
    for (i, &b) in bytes.iter().enumerate() {
        let is_printable = (0x20..=0x7E).contains(&b);
        match (is_printable, run_start) {
            (true, None) => run_start = Some(i),
            (false, Some(start)) => {
                push_printable_run(&mut out, &bytes[start..i]);
                run_start = None;
                if out.len() >= MAX_FIELD_BYTES {
                    break;
                }
            }
            _ => {}
        }
        if let Some(start) = run_start {
            let remaining = MAX_FIELD_BYTES.saturating_sub(out.len());
            if i + 1 - start >= remaining {
                push_printable_run(&mut out, &bytes[start..start + remaining]);
                break;
            }
        }
    }
    if let Some(start) = run_start {
        push_printable_run(&mut out, &bytes[start..]);
    }
    truncate_value(out)
}

fn push_printable_run(out: &mut String, run: &[u8]) {
    if run.len() < 4 {
        return;
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(std::str::from_utf8(run).unwrap());
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &b in bytes {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        crc ^ 0xFFFF_FFFF
    }

    fn png(chunks: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = PNG_SIGNATURE.to_vec();
        for (chunk_type, data) in chunks {
            let type_bytes = chunk_type.as_bytes();
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(type_bytes);
            out.extend_from_slice(data);
            let mut crc_input = type_bytes.to_vec();
            crc_input.extend_from_slice(data);
            out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
        }
        out
    }

    fn text_chunk(keyword: &str, value: &str) -> Vec<u8> {
        let mut data = keyword.as_bytes().to_vec();
        data.push(0);
        data.extend_from_slice(value.as_bytes());
        data
    }

    fn ztxt_chunk(keyword: &str) -> Vec<u8> {
        let mut data = keyword.as_bytes().to_vec();
        data.push(0);
        data.push(0); // compression method
        data.extend_from_slice(b"not-real-zlib-data");
        data
    }

    fn itxt_chunk(keyword: &str, compressed: bool, text: &str) -> Vec<u8> {
        let mut data = keyword.as_bytes().to_vec();
        data.push(0);
        data.push(u8::from(compressed));
        data.push(0); // compression method
        data.push(0); // empty language tag
        data.push(0); // empty translated keyword
        data.extend_from_slice(text.as_bytes());
        data
    }

    #[test]
    fn png_collects_text_ztxt_and_itxt() {
        let bytes = png(&[
            ("IHDR", &[0; 13]),
            ("tEXt", &text_chunk("Comment", "hello")),
            ("zTXt", &ztxt_chunk("prompt")),
            ("iTXt", &itxt_chunk("workflow", false, "graph")),
            ("IEND", &[]),
        ]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.format, ImageFormat::Png);
        let field = |key: &str| doc.fields.iter().find(|f| f.key == key).unwrap();

        let comment = field("Comment");
        assert_eq!(comment.value, "hello");
        assert!(!comment.compressed);

        let prompt = field("prompt");
        assert!(prompt.compressed);
        assert_eq!(prompt.value, "");

        let workflow = field("workflow");
        assert_eq!(workflow.value, "graph");
        assert!(!workflow.compressed);
    }

    #[test]
    fn png_itxt_compressed_flag_leaves_value_empty() {
        let bytes = png(&[
            ("iTXt", &itxt_chunk("workflow", true, "graph")),
            ("IEND", &[]),
        ]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert!(doc.fields[0].compressed);
        assert_eq!(doc.fields[0].value, "");
    }

    #[test]
    fn png_with_no_text_chunks_has_empty_fields() {
        let bytes = png(&[("IHDR", &[0; 13]), ("IDAT", &[1, 2, 3]), ("IEND", &[])]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert!(doc.fields.is_empty());
    }

    #[test]
    fn png_truncated_chunk_header_stops_without_panic() {
        let mut bytes = png(&[("tEXt", &text_chunk("k", "v"))]);
        bytes.truncate(bytes.len() - 3); // cut into the CRC
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert!(doc.fields.is_empty(), "the one chunk was truncated");
    }

    #[test]
    fn png_declared_length_past_end_stops_without_panic() {
        let mut bytes = png(&[("tEXt", &text_chunk("before", "ok"))]);
        bytes.extend_from_slice(&500_000u32.to_be_bytes());
        bytes.extend_from_slice(b"tEXt");
        bytes.extend_from_slice(b"short");
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert_eq!(doc.fields[0].key, "before");
    }

    #[test]
    fn png_zero_length_chunk_does_not_loop_and_parsing_continues() {
        let bytes = png(&[
            ("tEXt", &text_chunk("first", "a")),
            ("unKn", &[]), // zero-length, unrecognized chunk type
            ("tEXt", &text_chunk("second", "b")),
            ("IEND", &[]),
        ]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        let keys: Vec<&str> = doc.fields.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, vec!["first", "second"]);
    }

    #[test]
    fn png_exif_chunk_uses_printable_extract() {
        let mut data = vec![0, 0]; // non-printable TIFF framing bytes
        data.extend_from_slice(b"Software: Firefly");
        data.extend_from_slice(&[0, 0]);
        let bytes = png(&[("eXIf", &data), ("IEND", &[])]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert_eq!(doc.fields[0].key, "eXIf");
        assert_eq!(doc.fields[0].value, "Software: Firefly");
    }

    #[test]
    fn png_bogus_chunk_type_is_skipped_not_fatal() {
        let bytes = png(&[
            ("tEXt", &text_chunk("before", "a")),
            ("12ab", b"whatever"), // digits aren't ascii-alphabetic
            ("tEXt", &text_chunk("after", "b")),
            ("IEND", &[]),
        ]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        let keys: Vec<&str> = doc.fields.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, vec!["before", "after"]);
    }

    #[test]
    fn max_fields_cap_stops_a_walk_of_many_chunks() {
        let chunks: Vec<Vec<u8>> = (0..300)
            .map(|i| text_chunk(&format!("k{i}"), "v"))
            .collect();
        let spec: Vec<(&str, &[u8])> = chunks.iter().map(|d| ("tEXt", d.as_slice())).collect();
        let bytes = png(&spec);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), MAX_FIELDS);
    }

    #[test]
    fn parse_reports_format_from_magic_bytes_alone() {
        let jpeg_bytes = jpeg(&[]);
        let doc = ImageDoc::parse(&jpeg_bytes).unwrap();
        assert_eq!(doc.format, ImageFormat::Jpeg);
    }

    #[test]
    fn parse_returns_none_for_unrecognized_bytes() {
        assert!(ImageDoc::parse(b"not an image, just text").is_none());
    }

    fn jpeg(segments: &[(u8, &[u8])]) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        for (marker, payload) in segments {
            out.push(0xFF);
            out.push(*marker);
            out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
            out.extend_from_slice(payload);
        }
        out.extend_from_slice(&[0xFF, 0xDA, 0, 0]); // SOS: entropy data begins
        out.push(0xAB);
        out
    }

    #[test]
    fn jpeg_collects_exif_and_xmp_app1_segments_and_stops_at_sos() {
        let mut exif_payload = JPEG_EXIF_PREFIX.to_vec();
        exif_payload.extend_from_slice(b"Software: Midjourney v6");
        let mut xmp_payload = JPEG_XMP_PREFIX.to_vec();
        xmp_payload.extend_from_slice(b"<x:xmpmeta>ok</x:xmpmeta>");

        let bytes = jpeg(&[(0xE1, &exif_payload), (0xE1, &xmp_payload)]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.format, ImageFormat::Jpeg);
        let field = |key: &str| doc.fields.iter().find(|f| f.key == key).unwrap();
        assert!(field("Exif").value.contains("Software: Midjourney v6"));
        assert_eq!(field("XMP").value, "<x:xmpmeta>ok</x:xmpmeta>");
    }

    #[test]
    fn jpeg_standalone_marker_mid_stream_does_not_break_parsing() {
        let mut exif_payload = JPEG_EXIF_PREFIX.to_vec();
        exif_payload.extend_from_slice(b"after-restart-marker");
        let mut bytes = vec![0xFF, 0xD8];
        bytes.extend_from_slice(&[0xFF, 0xD0]); // standalone RST0, no length
        bytes.push(0xFF);
        bytes.push(0xE1);
        bytes.extend_from_slice(&((exif_payload.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(&exif_payload);
        bytes.extend_from_slice(&[0xFF, 0xDA, 0, 0]);

        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert!(doc.fields[0].value.contains("after-restart-marker"));
    }

    #[test]
    fn jpeg_tem_standalone_marker_does_not_break_parsing() {
        let mut exif_payload = JPEG_EXIF_PREFIX.to_vec();
        exif_payload.extend_from_slice(b"after-tem-marker");
        let mut bytes = vec![0xFF, 0xD8];
        bytes.extend_from_slice(&[0xFF, 0x01]); // standalone TEM, no length
        bytes.push(0xFF);
        bytes.push(0xE1);
        bytes.extend_from_slice(&((exif_payload.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(&exif_payload);
        bytes.extend_from_slice(&[0xFF, 0xDA, 0, 0]);

        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert!(doc.fields[0].value.contains("after-tem-marker"));
    }

    #[test]
    fn jpeg_fill_bytes_before_marker_are_skipped() {
        let mut exif_payload = JPEG_EXIF_PREFIX.to_vec();
        exif_payload.extend_from_slice(b"after-fill-bytes");
        let mut bytes = vec![0xFF, 0xD8];
        bytes.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xE1]); // fill bytes before the real marker
        bytes.extend_from_slice(&((exif_payload.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(&exif_payload);
        bytes.extend_from_slice(&[0xFF, 0xDA, 0, 0]);

        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert!(doc.fields[0].value.contains("after-fill-bytes"));
    }

    #[test]
    fn jpeg_app11_c2pa_segment() {
        let mut payload = JPEG_C2PA_PREFIX.to_vec();
        payload.extend_from_slice(b"trainedAlgorithmicMedia");
        let bytes = jpeg(&[(0xEB, &payload)]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert_eq!(doc.fields[0].key, "c2pa");
        assert!(doc.fields[0].value.contains("trainedAlgorithmicMedia"));
    }

    #[test]
    fn jpeg_app13_iptc_segment() {
        let mut payload = JPEG_IPTC_PREFIX.to_vec();
        payload.extend_from_slice(b"digitalSourceType");
        let bytes = jpeg(&[(0xED, &payload)]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert_eq!(doc.fields[0].key, "IPTC");
        assert!(doc.fields[0].value.contains("digitalSourceType"));
    }

    #[test]
    fn jpeg_malformed_segment_missing_length_bytes_stops_without_panic() {
        let bytes = vec![0xFF, 0xD8, 0xFF, 0xE1, 0x00];
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert!(doc.fields.is_empty());
    }

    #[test]
    fn jpeg_malformed_segment_length_below_two_stops_without_panic() {
        let bytes = vec![0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x01];
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert!(doc.fields.is_empty());
    }

    #[test]
    fn jpeg_malformed_segment_length_past_end_stops_without_panic() {
        let bytes = vec![0xFF, 0xD8, 0xFF, 0xE1, 0xFF, 0xFF, 0x00];
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert!(doc.fields.is_empty());
    }

    fn webp(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut payload = Vec::new();
        for (fourcc, data) in chunks {
            payload.extend_from_slice(*fourcc);
            payload.extend_from_slice(&(data.len() as u32).to_le_bytes());
            payload.extend_from_slice(data);
            if data.len() % 2 == 1 {
                payload.push(0);
            }
        }
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&((payload.len() + 4) as u32).to_le_bytes());
        out.extend_from_slice(b"WEBP");
        out.extend_from_slice(&payload);
        out
    }

    #[test]
    fn webp_odd_size_payload_is_padded_and_next_chunk_still_parses() {
        let bytes = webp(&[
            (b"VP8 ", b"x"), // odd-length payload -> one pad byte follows
            (b"EXIF", b"Software=Firefly"),
        ]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.format, ImageFormat::WebP);
        assert_eq!(doc.fields.len(), 1);
        assert_eq!(doc.fields[0].key, "Exif");
        assert_eq!(doc.fields[0].value, "Software=Firefly");
    }

    #[test]
    fn webp_too_short_for_header_is_not_recognized() {
        assert!(ImageDoc::parse(b"RIFF").is_none());
    }

    #[test]
    fn webp_chunk_size_past_end_stops_without_panic() {
        let mut bytes = b"RIFF".to_vec();
        bytes.extend_from_slice(&12u32.to_le_bytes());
        bytes.extend_from_slice(b"WEBP");
        bytes.extend_from_slice(b"EXIF");
        bytes.extend_from_slice(&500_000u32.to_le_bytes()); // far more than actually follows
        bytes.extend_from_slice(b"short");
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.format, ImageFormat::WebP);
        assert!(doc.fields.is_empty());
    }

    #[test]
    fn printable_drops_short_runs_and_keeps_long_ones() {
        let bytes = [b'a', b'b', 0, b'c', b'd', b'e', b'f', 0, b'g'];
        assert_eq!(printable(&bytes), "cdef");
    }

    #[test]
    fn printable_joins_multiple_long_runs_with_newline() {
        let bytes = [b'a', b'b', b'c', b'd', 0, b'e', b'f', b'g', b'h'];
        assert_eq!(printable(&bytes), "abcd\nefgh");
    }

    #[test]
    fn max_field_bytes_truncates_an_oversized_ascii_value() {
        let huge = "a".repeat(MAX_FIELD_BYTES + 1000);
        let bytes = png(&[("tEXt", &text_chunk("k", &huge)), ("IEND", &[])]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert_eq!(doc.fields[0].value.len(), MAX_FIELD_BYTES / 2);
    }

    #[test]
    fn printable_caps_a_single_unbroken_run() {
        let huge = vec![b'a'; MAX_FIELD_BYTES * 4];
        assert_eq!(printable(&huge).len(), MAX_FIELD_BYTES);
    }

    #[test]
    fn latin1_lossy_caps_input_before_worst_case_expansion() {
        let huge = vec![0x80u8; MAX_FIELD_BYTES * 4]; // every byte doubles to 2 UTF-8 bytes
        let out = latin1_lossy(&huge);
        assert_eq!(out.len(), MAX_FIELD_BYTES);
        assert!(out.is_char_boundary(out.len()));
    }

    #[test]
    fn utf8_lossy_bounded_caps_input_before_worst_case_expansion() {
        let huge = vec![0x80u8; MAX_FIELD_BYTES * 4]; // a lone continuation byte -> 3-byte U+FFFD
        let out = utf8_lossy_bounded(&huge);
        assert!(out.len() <= MAX_FIELD_BYTES);
        assert!(out.is_char_boundary(out.len()));
    }

    #[test]
    fn truncate_value_backs_off_to_a_char_boundary_with_multi_byte_chars() {
        let s: String = std::iter::repeat_n('\u{80}', MAX_FIELD_BYTES).collect();
        assert!(s.len() > MAX_FIELD_BYTES); // 2 bytes/char, so this exceeds the cap
        let truncated = truncate_value(s);
        assert!(truncated.len() <= MAX_FIELD_BYTES);
        assert!(truncated.is_char_boundary(truncated.len()));
    }

    fn text_chunk_bytes(keyword: &[u8], value: &[u8]) -> Vec<u8> {
        let mut data = keyword.to_vec();
        data.push(0);
        data.extend_from_slice(value);
        data
    }

    #[test]
    fn text_chunk_key_is_truncated_when_null_separator_is_far_into_the_chunk() {
        let keyword = vec![b'k'; MAX_FIELD_BYTES * 4];
        let bytes = png(&[("tEXt", &text_chunk_bytes(&keyword, b"v")), ("IEND", &[])]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert!(doc.fields[0].key.len() <= MAX_FIELD_BYTES);
    }

    #[test]
    fn itxt_key_is_truncated_when_null_separator_is_far_into_the_chunk() {
        let mut data = vec![b'k'; MAX_FIELD_BYTES * 4];
        data.push(0); // end of the long keyword
        data.push(0); // compression flag: not compressed
        data.push(0); // compression method
        data.push(0); // empty language tag
        data.push(0); // empty translated keyword
        data.extend_from_slice(b"v");
        let bytes = png(&[("iTXt", &data), ("IEND", &[])]);
        let doc = ImageDoc::parse(&bytes).unwrap();
        assert_eq!(doc.fields.len(), 1);
        assert!(doc.fields[0].key.len() <= MAX_FIELD_BYTES);
    }
}
