use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Tier {
    A,
    B,
    C,
}

impl Tier {
    pub fn parse(s: &str) -> Option<Tier> {
        match s {
            "A" => Some(Tier::A),
            "B" => Some(Tier::B),
            "C" => Some(Tier::C),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tier::A => "A",
            Tier::B => "B",
            Tier::C => "C",
        }
    }

    fn rank(self) -> u8 {
        match self {
            Tier::A => 2,
            Tier::B => 1,
            Tier::C => 0,
        }
    }

    pub fn at_least_as_severe_as(self, floor: Tier) -> bool {
        self.rank() >= floor.rank()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    pub code: &'static str, // "SLOP001"
    pub name: &'static str, // human name
    pub tier: Tier,
    pub path: String, // display path: relative to cwd, forward-slash
    pub line: usize,  // 1-based
    pub col: usize,   // 1-based
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
}

impl Diagnostic {
    pub fn at(
        rule: &crate::registry::RuleDef,
        ctx: &crate::context::LintContext,
        line: usize,
        col: usize,
        message: impl Into<String>,
    ) -> Self {
        Diagnostic {
            code: rule.code,
            name: rule.name,
            tier: rule.tier,
            path: ctx.display_path.clone(),
            line,
            col,
            message: message.into(),
            fix: None,
        }
    }
    pub fn at_fix(
        rule: &crate::registry::RuleDef,
        ctx: &crate::context::LintContext,
        line: usize,
        col: usize,
        message: impl Into<String>,
        fix: impl Into<String>,
    ) -> Self {
        Diagnostic {
            fix: Some(fix.into()),
            ..Diagnostic::at(rule, ctx, line, col, message)
        }
    }
    pub fn sort_key(&self) -> (&str, usize, usize, &str) {
        (self.path.as_str(), self.line, self.col, self.code)
    }
}
