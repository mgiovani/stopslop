use super::text::{latin1_lossy, printable, split_null, utf8_lossy_bounded};
use super::{push_field, truncate_value, MetaField, MAX_FIELDS};

pub(super) const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

// skip bogus chunk types, or they hide others
pub(super) fn parse_png(bytes: &[u8]) -> Vec<MetaField> {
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
