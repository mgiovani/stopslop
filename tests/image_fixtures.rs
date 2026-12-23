use std::collections::HashSet;
use stopslop::{lint_image, resolve_enabled, Settings, Tier, ALL_NATLANGS};

fn settings() -> Settings {
    Settings {
        enabled: resolve_enabled(&["SLOP".to_string()], &[], &[], &[], &[], false),
        deps: None,
        custom_rules: Vec::new(),
        natlangs: ALL_NATLANGS.to_vec(),
    }
}

fn codes(bytes: &[u8]) -> HashSet<&'static str> {
    lint_image("fixture".to_string(), bytes, &settings())
        .expect("fixture bytes must parse as a known container format")
        .into_iter()
        .map(|d| d.code)
        .collect()
}

const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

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

#[test]
fn crc32_self_check_against_known_iend_constant() {
    assert_eq!(crc32(b"IEND"), 0xAE42_6082);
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

fn ztxt_chunk(keyword: &str, payload: &[u8]) -> Vec<u8> {
    let mut data = keyword.as_bytes().to_vec();
    data.push(0); // null separator
    data.push(0); // compression method
    data.extend_from_slice(payload);
    data
}

fn itxt_chunk(keyword: &str, text: &str) -> Vec<u8> {
    let mut data = keyword.as_bytes().to_vec();
    data.push(0);
    data.push(0); // compression flag: uncompressed
    data.push(0); // compression method
    data.push(0); // empty language tag
    data.push(0); // empty translated keyword
    data.extend_from_slice(text.as_bytes());
    data
}

fn jpeg(segments: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    for (marker, payload) in segments {
        out.push(0xFF);
        out.push(*marker);
        out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(payload);
    }
    out.extend_from_slice(&[0xFF, 0xDA, 0, 0]); // SOS: entropy-coded data begins
    out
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

// --- positive fixtures ---

#[test]
fn a1111_parameters_text_flags_slop046_only() {
    let bytes = png(&[
        (
            "tEXt",
            &text_chunk(
                "parameters",
                "a photo of a cat, steps: 20, sampler: Euler a, cfg scale: 7",
            ),
        ),
        ("IEND", &[]),
    ]);
    assert_eq!(codes(&bytes), HashSet::from(["SLOP046"]));
}

#[test]
fn comfyui_workflow_ztxt_flags_slop046_via_keyword_alone() {
    let bytes = png(&[
        ("zTXt", &ztxt_chunk("workflow", b"not-real-zlib-bytes")),
        ("IEND", &[]),
    ]);
    assert_eq!(codes(&bytes), HashSet::from(["SLOP046"]));
}

#[test]
fn xmp_itxt_trained_algorithmic_media_flags_slop047() {
    let xmp = "<x:xmpmeta><rdf:RDF><rdf:Description \
               iptcExt:DigitalSourceType=\"http://cv.iptc.org/newscodes/digitalsourcetype/\
               trainedAlgorithmicMedia\"/></rdf:RDF></x:xmpmeta>";
    let bytes = png(&[
        ("iTXt", &itxt_chunk("XML:com.adobe.xmp", xmp)),
        ("IEND", &[]),
    ]);
    assert_eq!(codes(&bytes), HashSet::from(["SLOP047"]));
}

#[test]
fn xmp_itxt_composite_with_trained_algorithmic_media_flags_slop047() {
    let xmp = "<x:xmpmeta><rdf:RDF><rdf:Description \
               iptcExt:DigitalSourceType=\"http://cv.iptc.org/newscodes/digitalsourcetype/\
               compositeWithTrainedAlgorithmicMedia\"/></rdf:RDF></x:xmpmeta>";
    let bytes = png(&[
        ("iTXt", &itxt_chunk("XML:com.adobe.xmp", xmp)),
        ("IEND", &[]),
    ]);
    assert_eq!(codes(&bytes), HashSet::from(["SLOP047"]));
}

#[test]
fn cabx_chunk_carries_trained_algorithmic_media_between_binary_framing() {
    let mut data = vec![0xA1, 0x00, 0xDE, 0xAD, 0x02];
    data.extend_from_slice(b"trainedAlgorithmicMedia");
    data.extend_from_slice(&[0x00, 0xBE, 0xEF, 0x01]);
    let bytes = png(&[("caBX", &data), ("IEND", &[])]);
    assert_eq!(codes(&bytes), HashSet::from(["SLOP047"]));
}

#[test]
fn jpeg_app1_exif_names_midjourney_flags_slop048() {
    let mut payload = b"Exif\0\0".to_vec();
    payload.extend_from_slice(b"Software: Midjourney v6.1");
    let bytes = jpeg(&[(0xE1, &payload)]);
    assert_eq!(codes(&bytes), HashSet::from(["SLOP048"]));
}

#[test]
fn webp_xmp_chunk_naming_a_generator_flags_slop048() {
    let bytes = webp(&[(b"XMP ", b"Generated with Stable Diffusion 1.5")]);
    assert_eq!(codes(&bytes), HashSet::from(["SLOP048"]));
}

#[test]
fn bare_png_with_no_text_chunks_is_clean() {
    let bytes = png(&[("IHDR", &[0; 13]), ("IDAT", &[1, 2, 3]), ("IEND", &[])]);
    assert!(codes(&bytes).is_empty());
}

#[test]
fn imagemagick_icc_and_author_ztxt_is_clean() {
    let bytes = png(&[
        (
            "zTXt",
            &ztxt_chunk("Raw profile type icc", b"binary-icc-profile-payload"),
        ),
        ("zTXt", &ztxt_chunk("author", b"not-real-zlib-bytes")),
        ("IEND", &[]),
    ]);
    assert!(codes(&bytes).is_empty());
}

#[test]
fn camera_retouched_jpeg_exif_is_clean() {
    let mut payload = b"Exif\0\0".to_vec();
    payload.extend_from_slice(b"Canon EOS 10D\0Adobe Photoshop CS2 Windows");
    let bytes = jpeg(&[(0xE1, &payload)]);
    assert!(codes(&bytes).is_empty());
}

#[test]
fn c2pa_camera_provenance_with_no_ai_vocabulary_is_clean() {
    let mut data = vec![0x00, 0x01, 0x02, 0x03];
    data.extend_from_slice(b"c2pa.assertions/c2pa.actions");
    data.extend_from_slice(&[0x00, 0x04, 0x05]);
    data.extend_from_slice(b"claim_generator: Leica M11-P firmware 1.2");
    data.extend_from_slice(&[0x00, 0x06]);
    let bytes = png(&[("caBX", &data), ("IEND", &[])]);
    assert!(codes(&bytes).is_empty());
}

#[test]
fn comfyui_named_inside_its_own_prompt_field_is_slop046_only() {
    let json = r#"{"generator": "ComfyUI", "nodes": []}"#;
    let bytes = png(&[
        ("tEXt", &text_chunk("prompt", json)),
        ("tEXt", &text_chunk("workflow", json)),
        ("IEND", &[]),
    ]);
    assert_eq!(codes(&bytes), HashSet::from(["SLOP046"]));
}

#[test]
fn lone_prompt_text_chunk_gets_no_tier_a_finding() {
    let bytes = png(&[
        ("tEXt", &text_chunk("prompt", "write about a rainy day")),
        ("IEND", &[]),
    ]);
    let diags = lint_image("fixture".to_string(), &bytes, &settings()).unwrap();
    assert!(diags.iter().all(|d| d.tier != Tier::A), "{diags:?}");
}

#[test]
fn clean_jpeg_with_no_metadata_segments_is_clean() {
    let bytes = jpeg(&[]);
    assert!(codes(&bytes).is_empty());
}

#[test]
fn clean_webp_with_no_metadata_chunks_is_clean() {
    let bytes = webp(&[]);
    assert!(codes(&bytes).is_empty());
}

#[test]
fn c2pa_field_declaring_source_type_and_naming_its_signer_is_slop047_only() {
    let mut data = vec![0x00, 0x01, 0x02];
    data.extend_from_slice(b"digitalSourceType trainedAlgorithmicMedia");
    data.extend_from_slice(&[0x00, 0x03]);
    data.extend_from_slice(b"claim_generator Adobe Firefly");
    data.extend_from_slice(&[0x00, 0x04]);
    let bytes = png(&[("caBX", &data), ("IEND", &[])]);
    assert_eq!(codes(&bytes), HashSet::from(["SLOP047"]));
}

#[test]
fn medalled_athlete_description_is_clean() {
    let bytes = png(&[
        (
            "tEXt",
            &text_chunk(
                "Description",
                "the gold-medalled athlete waved to the crowd",
            ),
        ),
        ("IEND", &[]),
    ]);
    assert!(codes(&bytes).is_empty());
}

#[test]
fn recraft_used_as_an_ordinary_verb_is_clean() {
    let bytes = png(&[
        (
            "tEXt",
            &text_chunk("Description", "we recraft your brand image every quarter"),
        ),
        ("IEND", &[]),
    ]);
    assert!(codes(&bytes).is_empty());
}

#[test]
fn compressed_source_type_field_is_a_known_blind_spot() {
    let bytes = png(&[
        (
            "zTXt",
            &ztxt_chunk("XML:com.adobe.xmp", b"not-real-zlib-bytes"),
        ),
        ("IEND", &[]),
    ]);
    assert!(codes(&bytes).is_empty());
}

#[test]
fn compressed_generator_name_field_is_a_known_blind_spot() {
    let bytes = png(&[
        ("zTXt", &ztxt_chunk("Software", b"not-real-zlib-bytes")),
        ("IEND", &[]),
    ]);
    assert!(codes(&bytes).is_empty());
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in bytes {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn gray_png_256(pixel: impl Fn(usize, usize) -> u8) -> Vec<u8> {
    let mut raw = Vec::new();
    for y in 0..256 {
        raw.push(0);
        raw.extend((0..256).map(|x| pixel(y, x)));
    }
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65535).peekable();
    while let Some(block) = blocks.next() {
        z.push(u8::from(blocks.peek().is_none()));
        z.extend_from_slice(&(block.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&256u32.to_be_bytes());
    ihdr.extend_from_slice(&256u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
    png(&[("IHDR", &ihdr), ("IDAT", &z), ("IEND", &[])])
}

fn noise(y: usize, x: usize) -> u8 {
    (((y * 73856093) ^ (x * 19349663)).wrapping_mul(2654435761) >> 8) as u8
}

fn spectrum_only() -> Settings {
    Settings {
        enabled: resolve_enabled(&["SLOP049".to_string()], &[], &[], &[], &[], false),
        ..settings()
    }
}

#[test]
fn periodic_grid_png_flags_spectral_ridge() {
    let bytes =
        gray_png_256(|y, x| 40 + noise(y, x) / 8 + if x % 4 == 0 || y % 4 == 0 { 90 } else { 0 });
    let found = lint_image("fixture".to_string(), &bytes, &spectrum_only()).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, "SLOP049");
}

#[test]
fn flat_png_has_no_spectral_ridge() {
    let bytes = gray_png_256(|_, _| 128);
    assert!(lint_image("fixture".to_string(), &bytes, &spectrum_only())
        .unwrap()
        .is_empty());
}
