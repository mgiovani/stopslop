use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang;
use crate::registry::RuleDef;
use crate::rules::provenance::image_prompt;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP047",
    name: "Declared AI source type",
    tier: Tier::A,
    langs: lang::IMAGE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

// cameras sign C2PA too, match values only
const NEEDLE: &str = "trainedalgorithmicmedia";
const COMPOSITE_NEEDLE: &str = "compositewithtrainedalgorithmicmedia";

// composite term contains NEEDLE, one check suffices
pub(crate) fn declares_source_type(value_lower: &str) -> bool {
    value_lower.contains(NEEDLE)
}

// prompt-rule keys skipped to avoid double reports
fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.image else { return };
    let Some((field, lower)) = doc.fields.iter().find_map(|f| {
        if image_prompt::owns_field(doc, &f.key) {
            return None;
        }
        let lower = f.value.to_ascii_lowercase();
        lower.contains(NEEDLE).then_some((f, lower))
    }) else {
        return;
    };
    let container = image_prompt::container_label(doc.format);
    let message = if lower.contains(COMPOSITE_NEEDLE) {
        format!(
            "{container} `{}` (offset {}) declares digitalSourceType \
             compositeWithTrainedAlgorithmicMedia: an AI-assisted edit of a real photograph",
            field.key, field.offset
        )
    } else {
        format!(
            "{container} `{}` (offset {}) declares digitalSourceType \
             trainedAlgorithmicMedia: the image is fully AI-generated",
            field.key, field.offset
        )
    };
    out.push(Diagnostic::at_fix(
        rule,
        ctx,
        1,
        1,
        message,
        format!(
            "strip the `{}` metadata field before shipping the image",
            field.key
        ),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::ImageDoc;
    use crate::lang::Lang;

    const PNG_SIG: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

    fn png(chunks: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = PNG_SIG.to_vec();
        for (chunk_type, data) in chunks {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(chunk_type.as_bytes());
            out.extend_from_slice(data);
            out.extend_from_slice(&[0, 0, 0, 0]);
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

    fn diagnostics_for(bytes: &[u8]) -> Vec<Diagnostic> {
        let doc = ImageDoc::parse(bytes).unwrap();
        let ctx = LintContext {
            display_path: "test.png".to_string(),
            source: "",
            index: None,
            lang: Lang::Image,
            comments: &[],
            strings: &[],
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose: None,
            image: Some(&doc),
            style: None,
            natlangs: crate::lang::ALL_NATLANGS,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    #[test]
    fn flags_plain_trained_algorithmic_media_as_fully_generated() {
        let xmp = "iptcExt:DigitalSourceType=\"http://cv.iptc.org/newscodes/\
                   digitalsourcetype/trainedAlgorithmicMedia\"";
        let bytes = png(&[
            ("tEXt", &text_chunk("XML:com.adobe.xmp", xmp)),
            ("IEND", &[]),
        ]);
        let diags = diagnostics_for(&bytes);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("fully AI-generated"));
        assert!(!diags[0].message.contains("edit"));
    }

    #[test]
    fn flags_composite_variant_as_ai_assisted_edit() {
        let xmp = "iptcExt:DigitalSourceType=\"http://cv.iptc.org/newscodes/\
                   digitalsourcetype/compositeWithTrainedAlgorithmicMedia\"";
        let bytes = png(&[
            ("tEXt", &text_chunk("XML:com.adobe.xmp", xmp)),
            ("IEND", &[]),
        ]);
        let diags = diagnostics_for(&bytes);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("AI-assisted edit"));
    }

    #[test]
    fn matches_case_insensitively() {
        let bytes = png(&[
            (
                "tEXt",
                &text_chunk("XML:com.adobe.xmp", "TRAINEDALGORITHMICMEDIA"),
            ),
            ("IEND", &[]),
        ]);
        assert_eq!(diagnostics_for(&bytes).len(), 1);
    }

    #[test]
    fn clean_on_c2pa_camera_provenance_with_no_ai_vocabulary() {
        let bytes = png(&[
            (
                "caBX",
                b"c2pa.actions claim_generator: Leica M11-P firmware 1.2",
            ),
            ("IEND", &[]),
        ]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn clean_on_bare_png_with_no_text_chunks() {
        let bytes = png(&[("IHDR", &[0; 13]), ("IEND", &[])]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn skips_slop046_owned_key_even_when_its_value_declares_source_type() {
        let bytes = png(&[
            (
                "tEXt",
                &text_chunk(
                    "invokeai_metadata",
                    r#"{"digitalSourceType":"trainedAlgorithmicMedia"}"#,
                ),
            ),
            ("IEND", &[]),
        ]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn compressed_source_type_declaration_is_a_known_blind_spot() {
        let bytes = png(&[("zTXt", &ztxt_chunk("XML:com.adobe.xmp")), ("IEND", &[])]);
        assert!(diagnostics_for(&bytes).is_empty());
    }
}
