use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang;
use crate::registry::RuleDef;
use crate::rules::provenance::image_prompt;
use crate::rules::provenance::image_source_type;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP048",
    name: "Image metadata names a generator",
    tier: Tier::B,
    langs: lang::IMAGE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

// ordinary words like Imagen or Flux false-positive
static GENERATORS: &[&str] = &[
    "Midjourney",
    "DALL-E",
    "DALL·E",
    "Stable Diffusion",
    "AUTOMATIC1111",
    "ComfyUI",
    "NovelAI",
    "InvokeAI",
    "Adobe Firefly",
    "Ideogram AI",
    "Leonardo.Ai",
    "NightCafe",
    "Bing Image Creator",
    "Playground AI",
    "GPT-4o",
    "gpt-image",
    "FLUX.1",
];

static GENERATORS_LOWER: LazyLock<Vec<String>> =
    LazyLock::new(|| GENERATORS.iter().map(|g| g.to_ascii_lowercase()).collect());

// bare contains matches medalled; regex boundaries slow
fn contains_word_bounded(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    haystack.match_indices(needle).any(|(start, matched)| {
        let before_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let end = start + matched.len();
        let after_ok = end >= bytes.len() || !bytes[end].is_ascii_alphanumeric();
        before_ok && after_ok
    })
}

// prompt and source-type rules own shared fields
fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.image else { return };
    for field in &doc.fields {
        if image_prompt::owns_field(doc, &field.key) {
            continue;
        }
        let lower = field.value.to_ascii_lowercase();
        if image_source_type::declares_source_type(&lower) {
            continue;
        }
        let Some(hit) = GENERATORS_LOWER
            .iter()
            .position(|g| contains_word_bounded(&lower, g))
        else {
            continue;
        };
        let generator = GENERATORS[hit];
        let container = image_prompt::container_label(doc.format);
        let message = format!(
            "{container} `{}` (offset {}) names the generator `{}`",
            field.key, field.offset, generator
        );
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
        return;
    }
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
    fn flags_generator_name_in_software_tag() {
        let bytes = png(&[
            ("tEXt", &text_chunk("Software", "Made with ComfyUI 0.3")),
            ("IEND", &[]),
        ]);
        let diags = diagnostics_for(&bytes);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("ComfyUI"));
    }

    #[test]
    fn matches_case_insensitively() {
        let bytes = png(&[
            ("tEXt", &text_chunk("Software", "rendered with midjourney")),
            ("IEND", &[]),
        ]);
        assert_eq!(diagnostics_for(&bytes).len(), 1);
    }

    #[test]
    fn skips_slop046_owned_keys_even_when_they_name_a_generator() {
        let json = r#"{"generator": "ComfyUI", "nodes": []}"#;
        let bytes = png(&[
            ("tEXt", &text_chunk("prompt", json)),
            ("tEXt", &text_chunk("workflow", json)),
            ("IEND", &[]),
        ]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn flags_generator_named_in_a_lone_prompt_field() {
        let json = r#"{"filename_prefix": "ComfyUI"}"#;
        let bytes = png(&[("tEXt", &text_chunk("prompt", json)), ("IEND", &[])]);
        assert_eq!(diagnostics_for(&bytes).len(), 1);
    }

    #[test]
    fn clean_on_bare_adobe_photoshop_camera_exif() {
        let bytes = png(&[
            (
                "tEXt",
                &text_chunk("Software", "Adobe Photoshop CS2 Windows"),
            ),
            ("tEXt", &text_chunk("Make", "Canon")),
            ("IEND", &[]),
        ]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn clean_on_bare_ordinary_words_that_are_not_generator_names() {
        let bytes = png(&[
            (
                "tEXt",
                &text_chunk(
                    "Description",
                    "a imagen do por do sol na Flux Capacitor exhibit",
                ),
            ),
            ("IEND", &[]),
        ]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn clean_on_medalled_athlete_word_containing_dalle() {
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
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn clean_on_recraft_used_as_an_ordinary_verb() {
        let bytes = png(&[
            (
                "tEXt",
                &text_chunk("Description", "we recraft your brand image every quarter"),
            ),
            ("IEND", &[]),
        ]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn skips_field_that_declares_source_type_even_when_it_also_names_a_generator() {
        let bytes = png(&[
            (
                "caBX",
                b"digitalSourceType trainedAlgorithmicMedia claim_generator Adobe Firefly",
            ),
            ("IEND", &[]),
        ]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn compressed_generator_name_is_a_known_blind_spot() {
        let bytes = png(&[("zTXt", &ztxt_chunk("Software")), ("IEND", &[])]);
        assert!(diagnostics_for(&bytes).is_empty());
    }
}
