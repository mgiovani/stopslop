use super::{truncate_value, MAX_FIELD_BYTES};

// cap input first: Latin-1 bytes double in UTF-8
pub(super) fn latin1_lossy(bytes: &[u8]) -> String {
    let cap = bytes.len().min(MAX_FIELD_BYTES / 2);
    bytes[..cap].iter().map(|&b| b as char).collect()
}

// cap input first: lossy UTF-8 can triple size
pub(super) fn utf8_lossy_bounded(bytes: &[u8]) -> String {
    let cap = bytes.len().min(MAX_FIELD_BYTES / 3);
    String::from_utf8_lossy(&bytes[..cap]).into_owned()
}

pub(super) fn split_null(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let pos = data.iter().position(|&b| b == 0)?;
    Some((&data[..pos], &data[pos + 1..]))
}

// shortcut: cannot tell which EXIF tag a string
pub(super) fn printable(bytes: &[u8]) -> String {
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
