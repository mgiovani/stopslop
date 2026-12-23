use super::text::utf8_lossy_bounded;
use super::{push_field, MetaField, MAX_FIELDS};

// little-endian; even padding is not counted in size
pub(super) fn parse_webp(bytes: &[u8]) -> Vec<MetaField> {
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
