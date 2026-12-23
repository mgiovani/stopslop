use super::text::printable;
use super::{push_field, MetaField, MAX_FIELDS};

pub(super) const JPEG_EXIF_PREFIX: &[u8] = b"Exif\0\0";
pub(super) const JPEG_XMP_PREFIX: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
pub(super) const JPEG_C2PA_PREFIX: &[u8] = b"JP";
pub(super) const JPEG_IPTC_PREFIX: &[u8] = b"Photoshop 3.0\0";

// past SOS is scan data, not segments
pub(super) fn parse_jpeg(bytes: &[u8]) -> Vec<MetaField> {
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
