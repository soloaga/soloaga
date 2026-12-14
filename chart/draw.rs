//! draws a year of github contributions, and its numbers, as svg.
//!
//! reads one line per week from stdin: `date count date count ...`.
//! merged pull requests count private repos, which this repo's token can't see:
//! that number lives in totals.txt.
//!
//! no dependencies, no third parties. text is drawn as outlines, because an svg
//! inside a readme can't load fonts.
//!
//!     rustc -O --edition 2021 chart/draw.rs -o draw && ./draw chart < weeks.txt

use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;
use std::{env, fs, io};

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const TOTALS: &str = include_str!("totals.txt");
const GLYPHS: &str = include_str!("glyphs.txt");

/// the ramp goes bottom to top. dark climbs towards light, light climbs towards ink.
struct Theme {
    name: &'static str,
    ramp: [[u8; 3]; 3],
    text: &'static str,
    muted: &'static str,
    dot: &'static str,
    dot_opacity: f64,
    glow: bool,
}

const THEMES: [Theme; 2] = [
    Theme {
        name: "dark",
        ramp: [[0x25, 0x41, 0xC8], [0x4A, 0x99, 0xF0], [0x7A, 0xE5, 0xF5]],
        text: "#f0f6fc",
        muted: "#9198a1",
        dot: "#4A99F0",
        dot_opacity: 0.22,
        glow: true,
    },
    Theme {
        name: "light",
        ramp: [[0x4A, 0x8F, 0xE8], [0x25, 0x41, 0xC8], [0x0F, 0x1B, 0x4D]],
        text: "#0b1552",
        muted: "#59636e",
        dot: "#2541C8",
        dot_opacity: 0.20,
        glow: false,
    },
];

struct Layout {
    name: &'static str,
    width: f64,
    /// room for the axis labels, on the left.
    axis: f64,
    /// from one square to the next.
    step: f64,
    cell: f64,
    radius: f64,
    size: f64,
    columns: usize,
    label: f64,
}

const LAYOUTS: [Layout; 2] = [
    Layout {
        name: "wide",
        width: 846.0,
        axis: 37.5,
        step: 15.3,
        cell: 12.5,
        radius: 3.0,
        size: 15.0,
        columns: 4,
        label: 15.0,
    },
    Layout {
        name: "mobile",
        width: 360.0,
        axis: 29.5,
        step: 6.26,
        cell: 5.0,
        radius: 1.3,
        size: 12.5,
        columns: 2,
        label: 13.5,
    },
];

struct Day {
    date: String,
    count: u32,
}

struct Week {
    start: String,
    count: u32,
}

/// glyph outlines by font and character: advance width and path.
struct Type {
    em: HashMap<&'static str, f64>,
    glyphs: HashMap<(&'static str, char), (i32, &'static str)>,
}

#[derive(Clone, Copy)]
enum Anchor {
    Start,
    End,
}

impl Type {
    /// `font name em credit` opens a font. then, one glyph per line: `code width path`.
    fn load() -> Self {
        let (mut em, mut glyphs, mut font) = (HashMap::new(), HashMap::new(), "");
        for line in GLYPHS.lines() {
            let mut part = line.splitn(3, ' ');
            let (first, second) = (part.next().unwrap(), part.next().unwrap());
            let rest = part.next().unwrap_or("");
            if first == "font" {
                font = second;
                em.insert(font, rest.split(' ').next().unwrap().parse().unwrap());
            } else {
                let code = u32::from_str_radix(first, 16).unwrap();
                let width = second.parse().unwrap();
                glyphs.insert((font, char::from_u32(code).unwrap()), (width, rest));
            }
        }
        Type { em, glyphs }
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&self, t: &str, x: f64, y: f64, size: f64, color: &str, font: &'static str, anchor: Anchor) -> String {
        let scale = size / self.em[font];
        let (mut paths, mut width) = (String::new(), 0);
        for c in t.chars() {
            let (advance, d) = self
                .glyphs
                .get(&(font, c))
                .unwrap_or_else(|| panic!("no outline for {c:?} in {font}"));
            if !d.is_empty() {
                write!(paths, r#"<path transform="translate({width})" d="{d}"/>"#).unwrap();
            }
            width += advance;
        }
        let x = match anchor {
            Anchor::Start => x,
            Anchor::End => x - f64::from(width) * scale,
        };
        format!(
            r#"<g transform="translate({x:.1} {y:.1}) scale({scale:.4} {:.4})" fill="{color}">{paths}</g>"#,
            -scale
        )
    }
}

/// 1234567 -> 1,234,567
fn commas(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// month of a `yyyy-mm-dd` date.
fn month(date: &str) -> &'static str {
    MONTHS[date[5..7].parse::<usize>().unwrap() - 1]
}

/// color of the ramp at t, from 0 to 1.
fn mix(ramp: &[[u8; 3]; 3], t: f64) -> String {
    let position = t * 2.0;
    let i = (position as usize).min(1);
    let channel = |k: usize| {
        let (a, b) = (f64::from(ramp[i][k]), f64::from(ramp[i + 1][k]));
        (a + (b - a) * (position - i as f64)).round_ties_even() as u8
    };
    format!("#{:02x}{:02x}{:02x}", channel(0), channel(1), channel(2))
}

/// how many contributions one square is worth, so the tallest week fits.
fn unit(highest: u32) -> u32 {
    const ROWS: u32 = 18;
    [1, 2, 5, 10, 25, 50, 100, 250, 500, 1000]
        .into_iter()
        .find(|u| highest <= u * ROWS)
        .unwrap_or(highest.div_ceil(ROWS))
}

fn svg(width: f64, height: f64, title: &str, body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height:.0}" width="{width}" height="{height:.0}" role="img" aria-labelledby="t">
<title id="t">{title}</title>
{body}
</svg>
"#
    )
}

/// one column per week. every square is worth the same, and the last one is cut
/// where the count ends.
fn draw_weeks(total: u32, weeks: &[Week], theme: &Theme, f: &Layout, letters: &Type) -> String {
    let (step, cell, size) = (f.step, f.cell, f.size);
    // the first of the highest weeks.
    let peak = (0..weeks.len()).rev().max_by_key(|&i| weeks[i].count).unwrap();
    let highest = weeks[peak].count.max(1);
    let u = unit(highest);
    let rows = highest.div_ceil(u);
    let head = size * 3.4;
    let base = head + f64::from(rows) * step;
    let left = |col: usize| f.axis + col as f64 * step;

    let (mut dots, mut cells, mut current) = (String::new(), String::new(), String::new());
    for (col, week) in weeks.iter().enumerate() {
        let x = left(col);
        let filled = f64::from(week.count) / f64::from(u);
        for row in (0..rows).map(f64::from) {
            // squares stand on the baseline, one step apart.
            let bottom = base - row * step - (step - cell);
            if row < filled {
                let tall = ((filled - row).min(1.0) * cell).max(1.2);
                let target = if col == weeks.len() - 1 {
                    &mut current
                } else {
                    &mut cells
                };
                write!(
                    target,
                    r#"<rect x="{x:.1}" y="{:.1}" width="{cell}" height="{tall:.1}" rx="{:.1}" fill="{}"/>"#,
                    bottom - tall,
                    f.radius.min(tall / 2.0),
                    mix(&theme.ramp, row / f64::from((rows - 1).max(1)))
                )
                .unwrap();
            } else {
                let opacity = theme.dot_opacity * (1.0 - 0.75 * row / f64::from(rows));
                write!(
                    dots,
                    r#"<circle cx="{:.1}" cy="{:.1}" r="{:.2}" opacity="{opacity:.2}"/>"#,
                    x + cell / 2.0,
                    bottom - cell / 2.0,
                    cell / 11.0
                )
                .unwrap();
            }
        }
    }

    let label = |t: &str, x, y, anchor| letters.text(t, x, y, size, theme.muted, "text", anchor);
    let plural = if u == 1 { "" } else { "s" };
    let mut labels = label(
        &format!("last 12 months. one square = {u} contribution{plural}"),
        0.0,
        size,
        Anchor::Start,
    );
    let (x, anchor) = if peak * 2 > weeks.len() {
        (left(peak) + cell, Anchor::End)
    } else {
        (left(peak), Anchor::Start)
    };
    labels += &label(&format!("{} in a week", commas(highest)), x, head - size * 0.5, anchor);

    // the axis: one number every four squares.
    for row in (0..=rows).step_by(4) {
        let y = base - f64::from(row) * step;
        labels += &label(&commas(row * u), 0.0, y + size * 0.35, Anchor::Start);
    }

    // a month is named on the first week that starts in it.
    for col in 1..weeks.len() {
        let name = month(&weeks[col].start);
        if name != month(&weeks[col - 1].start) && left(col) + size * 1.8 <= f.width {
            labels += &label(name, left(col), base + size * 1.9, Anchor::Start);
        }
    }

    let glow = if theme.glow {
        format!(r#"<g filter="url(#h)" opacity=".55">{cells}</g>"#)
    } else {
        String::new()
    };
    let body = format!(
        r#"<style>@media (prefers-reduced-motion:no-preference){{.now{{animation:r 4s ease-in-out infinite}}}}@keyframes r{{50%{{opacity:.45}}}}</style>
<defs><filter id="h" x="-10%" y="-10%" width="120%" height="120%"><feGaussianBlur stdDeviation="{:.1}"/></filter></defs>
<g fill="{}">{dots}</g>
{glow}<g>{cells}</g>
<g class="now">{current}</g>
{labels}"#,
        step * 0.45,
        theme.dot
    );
    let title = format!(
        "{} contributions in the last 12 months, by week. highest week: {}.",
        commas(total),
        commas(highest)
    );
    svg(f.width, base + size * 2.7, &title, &body)
}

/// a big number and, under it, what it counts. four columns; two on mobile.
fn draw_numbers(numbers: &[(String, String)], theme: &Theme, f: &Layout, letters: &Type) -> String {
    let width = f.width / f.columns as f64;
    let mut body = String::new();
    for (i, (n, what)) in numbers.iter().enumerate() {
        let (x, y) = ((i % f.columns) as f64 * width, (i / f.columns) as f64 * 80.0);
        body += &letters.text(n, x, y + 32.0, 38.0, theme.text, "display", Anchor::Start);
        body += &letters.text(what, x, y + 55.0, f.label, theme.muted, "text", Anchor::Start);
    }
    let list: Vec<String> = numbers.iter().map(|(n, what)| format!("{n} {what}")).collect();
    let rows = numbers.len().div_ceil(f.columns) as f64;
    svg(f.width, rows * 80.0, &list.join(", "), &body)
}

fn read_weeks(input: &str) -> Vec<Vec<Day>> {
    input
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            words
                .chunks(2)
                .map(|day| Day {
                    date: day[0].to_string(),
                    count: day[1].parse().expect("a count"),
                })
                .collect()
        })
        .collect()
}

fn main() -> io::Result<()> {
    let folder = env::args().nth(1).unwrap_or_else(|| "chart".into());
    let calendar = read_weeks(&io::read_to_string(io::stdin())?);
    if calendar.is_empty() {
        eprintln!("no weeks to draw");
        std::process::exit(1);
    }

    let days = || calendar.iter().flatten();
    let total: u32 = days().map(|d| d.count).sum();
    let active: Vec<&Day> = days().filter(|d| d.count > 0).collect();
    let weeks: Vec<Week> = calendar[calendar.len().saturating_sub(53)..]
        .iter()
        .map(|w| Week {
            start: w[0].date.clone(),
            count: w.iter().map(|d| d.count).sum(),
        })
        .collect();

    let mut numbers = vec![
        (commas(total), "contributions".to_string()),
        (commas(active.len() as u32), "active days".to_string()),
    ];
    numbers.extend(
        TOTALS
            .lines()
            .filter_map(|l| l.split_once(' '))
            .map(|(n, what)| (n.into(), what.into())),
    );
    let last = match active.last() {
        Some(d) => format!("{} {}", month(&d.date), d.date[8..].trim_start_matches('0')),
        None => "not yet".into(),
    };
    numbers.push((last.clone(), "last built".into()));

    let letters = Type::load();
    for f in &LAYOUTS {
        for theme in &THEMES {
            let file = |what: &str| Path::new(&folder).join(format!("{what}-{}-{}.svg", f.name, theme.name));
            fs::write(file("weeks"), draw_weeks(total, &weeks, theme, f, &letters))?;
            fs::write(file("numbers"), draw_numbers(&numbers, theme, f, &letters))?;
        }
    }
    println!(
        "{total} contributions, {} active days, {} weeks, last built {last}",
        active.len(),
        weeks.len()
    );
    Ok(())
}
