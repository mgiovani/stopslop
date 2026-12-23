use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::image::{ImageDoc, ImageFormat, MetaField};
use crate::lang;
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP046",
    name: "Generation prompt shipped in image",
    tier: Tier::A,
    langs: lang::IMAGE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

// exact match; substrings snag unrelated keys
pub static PROMPT_KEYS: &[&str] = &[
    "parameters",
    "workflow",
    "sd-metadata",
    "invokeai_metadata",
    "invokeai_workflow",
];

// lone prompt key stays with generator rule
pub(crate) fn owns_field(doc: &ImageDoc, key: &str) -> bool {
    PROMPT_KEYS.contains(&key) || (key == "prompt" && first_prompt_field(doc).is_some())
}

fn first_prompt_field(doc: &ImageDoc) -> Option<&MetaField> {
    doc.fields
        .iter()
        .find(|f| PROMPT_KEYS.contains(&f.key.as_str()))
}

pub(crate) fn container_label(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png chunk",
        ImageFormat::Jpeg => "jpeg segment",
        ImageFormat::WebP => "webp chunk",
    }
}

// never quote value; compressed ones are empty
fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.image else { return };
    let Some(field) = first_prompt_field(doc) else {
        return;
    };
    let container = container_label(doc.format);
    let message = if field.compressed {
        format!(
            "{container} `{}` (offset {}) ships a compressed generation-prompt field: the `{}` \
             keyword is the tell, the zlib-compressed value can't be read",
            field.key, field.offset, field.key
        )
    } else {
        format!(
            "{container} `{}` (offset {}) ships its generation prompt",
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
    use crate::lang::Lang;

    const PNG_SIG: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

    // parser skips CRC, so a dummy works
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
    fn flags_a1111_parameters_field() {
        let bytes = png(&[
            (
                "tEXt",
                &text_chunk("parameters", "a photo of a cat, steps: 20"),
            ),
            ("IEND", &[]),
        ]);
        let diags = diagnostics_for(&bytes);
        assert_eq!(diags.len(), 1);
        assert_eq!((diags[0].line, diags[0].col), (1, 1));
        assert!(diags[0].message.contains("parameters"));
    }

    #[test]
    fn flags_compressed_ztxt_workflow_on_keyword_alone() {
        let bytes = png(&[("zTXt", &ztxt_chunk("workflow")), ("IEND", &[])]);
        let diags = diagnostics_for(&bytes);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("workflow"));
        assert!(!diags[0].message.contains("not-real-zlib-data"));
    }

    #[test]
    fn fires_once_even_with_two_prompt_shaped_fields() {
        let bytes = png(&[
            ("tEXt", &text_chunk("parameters", "steps: 20")),
            ("tEXt", &text_chunk("workflow", "{}")),
            ("IEND", &[]),
        ]);
        assert_eq!(diagnostics_for(&bytes).len(), 1);
    }

    #[test]
    fn clean_on_bare_prompt_key_alone() {
        let bytes = png(&[("tEXt", &text_chunk("prompt", "a cat")), ("IEND", &[])]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn owns_bare_prompt_only_beside_a_prompt_key() {
        let lone = ImageDoc::parse(&png(&[("tEXt", &text_chunk("prompt", "{}"))])).unwrap();
        assert!(!owns_field(&lone, "prompt"));
        let comfy = ImageDoc::parse(&png(&[
            ("tEXt", &text_chunk("prompt", "{}")),
            ("tEXt", &text_chunk("workflow", "{}")),
        ]))
        .unwrap();
        assert!(owns_field(&comfy, "prompt"));
    }

    #[test]
    fn clean_on_icc_profile_and_author_keys() {
        let bytes = png(&[
            ("zTXt", &ztxt_chunk("Raw profile type icc")),
            ("tEXt", &text_chunk("author", "Maria Silva")),
            ("IEND", &[]),
        ]);
        assert!(diagnostics_for(&bytes).is_empty());
    }

    #[test]
    fn clean_on_bare_png_with_no_text_chunks() {
        let bytes = png(&[("IHDR", &[0; 13]), ("IEND", &[])]);
        assert!(diagnostics_for(&bytes).is_empty());
    }
}
