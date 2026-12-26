use super::ProseDoc;

// shorter runs are cheap to walk
const WINDOW: usize = 64;

struct Run {
    start: usize,
    end: usize,
    blank: bool,
}

// walking a long run per hit is quadratic
pub(super) struct Gaps(Vec<Run>);

impl ProseDoc<'_> {
    pub(super) fn gaps(&self) -> &Gaps {
        self.gaps.get_or_init(|| Gaps::of(&self.masked))
    }
}

impl Gaps {
    pub(super) fn of(text: &str) -> Gaps {
        let mut runs = Vec::new();
        let mut at = 0;
        while at + WINDOW < text.len() {
            let window = &text[at..text.floor_char_boundary(at + WINDOW)];
            let last_blank = window.char_indices().rfind(|(_, c)| c.is_whitespace());
            let blank = last_blank.is_some();
            if let (Some((i, c)), true) = (last_blank, window.contains(is(false))) {
                at += i + c.len_utf8();
                continue;
            }
            let start = text[..at].trim_end_matches(is(blank)).len();
            let end = text.len() - text[at..].trim_start_matches(is(blank)).len();
            runs.push(Run { start, end, blank });
            at = end;
        }
        Gaps(runs)
    }

    pub(super) fn before(&self, text: &str, from: usize, gaps: usize) -> usize {
        let mut at = self.back(text, from, false);
        for _ in 0..gaps {
            at = self.back(text, self.back(text, at, true), false);
        }
        at
    }

    pub(super) fn after(&self, text: &str, from: usize, gaps: usize) -> usize {
        let mut at = self.ahead(text, from, false);
        for _ in 0..gaps {
            at = self.ahead(text, self.ahead(text, at, true), false);
        }
        at
    }

    fn back(&self, text: &str, at: usize, blank: bool) -> usize {
        let next = self.0.partition_point(|run| run.start < at);
        let run = self.0[..next].last();
        run.filter(|run| at <= run.end && run.blank == blank)
            .map_or_else(
                || text[..at].trim_end_matches(is(blank)).len(),
                |run| run.start,
            )
    }

    fn ahead(&self, text: &str, at: usize, blank: bool) -> usize {
        let next = self.0.partition_point(|run| run.end <= at);
        let run = self.0.get(next);
        run.filter(|run| run.start <= at && run.blank == blank)
            .map_or_else(
                || text.len() - text[at..].trim_start_matches(is(blank)).len(),
                |run| run.end,
            )
    }
}

fn is(blank: bool) -> impl Fn(char) -> bool {
    move |c| c.is_whitespace() == blank
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_runs_only_change_the_speed() {
        let (word, gap) = ("é_".repeat(70), " \u{A0}\n".repeat(60));
        let text = format!("a bc{gap}d {word} e{gap}{word}\nf  g{gap}");
        let gaps = Gaps::of(&text);
        assert!(gaps.0.len() >= 5, "{}", gaps.0.len());
        let walk = Gaps(Vec::new());
        for (at, _) in text.char_indices().chain([(text.len(), ' ')]) {
            for count in 0..4 {
                let found = (gaps.before(&text, at, count), gaps.after(&text, at, count));
                let walked = (walk.before(&text, at, count), walk.after(&text, at, count));
                assert_eq!(found, walked, "{at} {count}");
            }
        }
        assert_eq!(walk.before("a b  c d", 6, 1), 2);
    }
}
