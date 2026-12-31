use super::{call_args, declared, split_top, unprefixed};
use crate::style::Decl;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    Loading,
    Bounce,
    Marquee,
    Cursor,
    Other,
}

const NAMES: [(Motion, &[&str]); 4] = [
    (
        Motion::Loading,
        &[
            "spin",
            "load",
            "progress",
            "shimmer",
            "skeleton",
            "rotate",
            "lds-",
            "circular",
            "placeholder",
            "aria-busy",
            "typing-indicator",
        ],
    ),
    (
        Motion::Bounce,
        &["bounce", "elastic", "wobble", "jiggle", "rubber"],
    ),
    (Motion::Marquee, &["marquee", "ticker"]),
    (Motion::Cursor, &["blink", "caret", "cursor", "typing"]),
];

const LOOKALIKES: [&str; 3] = ["download", "sticker", "upload"];

fn has_word(name: &str, word: &str) -> bool {
    name.match_indices(word).any(|(at, _)| {
        let upto = &name[..at + word.len()];
        !LOOKALIKES.iter().any(|l| upto.ends_with(l))
    })
}

pub(crate) fn motion_named(name: &str) -> Motion {
    let named = NAMES
        .iter()
        .find(|(_, words)| words.iter().any(|w| has_word(name, w)));
    named.map_or(Motion::Other, |(motion, _)| *motion)
}

pub(crate) fn is_animation(property: &str) -> bool {
    matches!(unprefixed(property), "animation" | "animation-name")
}

pub(crate) fn is_endless(value: &str) -> bool {
    let mut words = split_top(value, |c| c == ',' || c.is_whitespace());
    words.any(|word| word.trim_end_matches("!important") == "infinite")
}

// the declaration that names the endless animation
pub(crate) fn endless<'b, 'a>(block: &'b [Decl<'a>]) -> Option<&'b Decl<'a>> {
    if let Some(d) = declared(block, "animation") {
        return Some(d).filter(|d| is_endless(&d.normalized));
    }
    let count = declared(block, "animation-iteration-count")?;
    declared(block, "animation-name").filter(|_| is_endless(&count.normalized))
}

const SETTLED: std::ops::RangeInclusive<f32> = -0.1..=1.1;

// y past 0..1 overshoots, then comes back
pub(crate) fn overshoots(value: &str) -> bool {
    call_args(value, "cubic-bezier").any(|curve| {
        let points = curve.split(',').filter_map(|n| n.trim().parse().ok());
        points.skip(1).step_by(2).any(|y| !SETTLED.contains(&y))
    })
}

// `scale` in `{{ scale: 1.05, y: -4 }}` is 1.05
pub(crate) fn motion_prop(object: &str, key: &str) -> Option<f32> {
    object.split(['{', ',']).find_map(|pair| {
        let (name, value) = pair.split_once(':')?;
        let value = value.trim_matches([' ', '\n', '}', '"', '\'']);
        (name.trim() == key).then(|| value.parse().ok())?
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_sort_into_one_motion_each() {
        let cases = [
            ("spin 1s infinite", Motion::Loading),
            ("softBounce", Motion::Other),
            ("soft-bounce", Motion::Bounce),
            ("ticker 20s", Motion::Marquee),
            ("caret-blink", Motion::Cursor),
            ("float 6s", Motion::Other),
            ("download 1s", Motion::Other),
            ("sticker-float 3s", Motion::Other),
            ("preload 1s", Motion::Loading),
        ];
        for (name, motion) in cases {
            assert_eq!(motion_named(name), motion, "{name}");
        }
        assert!(is_endless("a 1s, b 2s infinite"));
        assert!(is_endless("a 1s infinite!important"));
        assert!(!is_endless("infinite-loop 1s"));
    }

    #[test]
    fn motion_props_read_one_number_by_name() {
        let object = "{{ opacity: 0, y: -4,\n scale: 1.05 }}";
        assert_eq!(motion_prop(object, "opacity"), Some(0.0));
        assert_eq!(motion_prop(object, "y"), Some(-4.0));
        assert_eq!(motion_prop(object, "scale"), Some(1.05));
        assert_eq!(motion_prop("{{ opacity: visible }}", "opacity"), None);
        assert_eq!(motion_prop("{variants}", "y"), None);
    }
}
