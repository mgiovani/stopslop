use super::split_top;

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
        &["spin", "load", "progress", "shimmer", "skeleton", "rotate"],
    ),
    (
        Motion::Bounce,
        &["bounce", "elastic", "wobble", "jiggle", "rubber"],
    ),
    (Motion::Marquee, &["marquee", "ticker"]),
    (Motion::Cursor, &["blink", "caret", "cursor", "typing"]),
];

pub(crate) fn motion_named(name: &str) -> Motion {
    let named = NAMES
        .iter()
        .find(|(_, words)| words.iter().any(|w| name.contains(w)));
    named.map_or(Motion::Other, |(motion, _)| *motion)
}

pub(crate) fn is_animation(property: &str) -> bool {
    matches!(property, "animation" | "animation-name")
}

pub(crate) fn is_endless(value: &str) -> bool {
    split_top(value, |c| c == ',' || c.is_whitespace()).any(|word| word == "infinite")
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
        ];
        for (name, motion) in cases {
            assert_eq!(motion_named(name), motion, "{name}");
        }
        assert!(is_endless("a 1s, b 2s infinite"));
        assert!(!is_endless("infinite-loop 1s"));
    }
}
