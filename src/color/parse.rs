use super::convert::oklab_to_rgba;
use super::Rgba;

pub fn parse_hsl_triplet(value: &str) -> Option<Rgba> {
    let color = value.split('/').next().unwrap_or(value);
    let mut parts = color.split_whitespace();
    let (_, s, l) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || !s.ends_with('%') || !l.ends_with('%') {
        return None;
    }
    parse_hsl(value)
}

pub(super) fn parse_hex(hex: &str) -> Option<Rgba> {
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let digit = |i: usize| u8::from_str_radix(&hex[i..=i], 16).ok().map(|d| d * 17);
    let pair = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let (r, g, b, a) = match hex.len() {
        3 => (digit(0)?, digit(1)?, digit(2)?, 255),
        4 => (digit(0)?, digit(1)?, digit(2)?, digit(3)?),
        6 => (pair(0)?, pair(2)?, pair(4)?, 255),
        8 => (pair(0)?, pair(2)?, pair(4)?, pair(6)?),
        _ => return None,
    };
    Some(Rgba {
        r,
        g,
        b,
        a: f32::from(a) / 255.0,
    })
}

pub(super) fn function_args<'t>(t: &'t str, names: &[&str]) -> Option<&'t str> {
    names.iter().find_map(|n| {
        t.strip_prefix(n)
            .and_then(|rest| rest.strip_prefix('('))
            .and_then(|rest| rest.strip_suffix(')'))
    })
}

fn split_args(args: &str) -> Option<Vec<&str>> {
    let (color, alpha) = args.split_once('/').unwrap_or((args, ""));
    let mut parts: Vec<&str> = color
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    parts.extend(alpha.split_whitespace());
    (parts.len() >= 3).then_some(parts)
}

fn number(p: &str, scale: f32) -> Option<f32> {
    let n = match p.strip_suffix('%') {
        Some(v) => v.parse::<f32>().ok().map(|v| v / 100.0 * scale),
        None if p == "none" => Some(0.0),
        None => p.parse::<f32>().ok(),
    };
    n.filter(|n| n.is_finite())
}

// CSS Color 4: unitless means percent
fn fraction(p: &str) -> Option<f32> {
    let n = number(p, 1.0)?;
    Some(if p.ends_with('%') { n } else { n / 100.0 }.clamp(0.0, 1.0))
}

fn hue(p: &str) -> Option<f32> {
    let (value, per_unit) = if let Some(v) = p.strip_suffix("deg") {
        (v, 1.0)
    } else if let Some(v) = p.strip_suffix("grad") {
        (v, 0.9)
    } else if let Some(v) = p.strip_suffix("rad") {
        (v, 180.0 / std::f32::consts::PI)
    } else if let Some(v) = p.strip_suffix("turn") {
        (v, 360.0)
    } else {
        (p, 1.0)
    };
    let degrees = if value == "none" {
        0.0
    } else {
        value.parse::<f32>().ok()? * per_unit
    };
    degrees.is_finite().then_some(degrees)
}

pub(super) fn alpha(parts: &[&str]) -> Option<f32> {
    parts
        .get(3)
        .map_or(Some(1.0), |p| number(p, 1.0))
        .map(|a| a.clamp(0.0, 1.0))
}

pub(super) fn parse_rgb(args: &str) -> Option<Rgba> {
    let p = split_args(args)?;
    let ch = |i: usize| number(p[i], 255.0).map(|v| v.round().clamp(0.0, 255.0) as u8);
    Some(Rgba {
        r: ch(0)?,
        g: ch(1)?,
        b: ch(2)?,
        a: alpha(&p)?,
    })
}

pub(super) fn parse_hsl(args: &str) -> Option<Rgba> {
    let p = split_args(args)?;
    let h = hue(p[0])?;
    let s = fraction(p[1])?;
    let l = fraction(p[2])?;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u8 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let byte = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Some(Rgba {
        r: byte(r),
        g: byte(g),
        b: byte(b),
        a: alpha(&p)?,
    })
}

pub(super) fn parse_oklch(args: &str) -> Option<Rgba> {
    let p = split_args(args)?;
    let l = number(p[0], 1.0)?;
    let chroma = number(p[1], 0.4)?;
    let h = hue(p[2])?.to_radians();
    Some(oklab_to_rgba(
        l,
        chroma * h.cos(),
        chroma * h.sin(),
        alpha(&p)?,
    ))
}

pub(super) fn parse_oklab(args: &str) -> Option<Rgba> {
    let p = split_args(args)?;
    Some(oklab_to_rgba(
        number(p[0], 1.0)?,
        number(p[1], 0.4)?,
        number(p[2], 0.4)?,
        alpha(&p)?,
    ))
}
