mod containers;
mod spectrum;

use containers::{itxt_chunk, jpeg, png, text_chunk, webp, ztxt_chunk};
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
