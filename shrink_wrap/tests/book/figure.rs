//! Figures drawn from the bytes a test really wrote: strips of bytes, each bit coloured by the field it belongs to.
//! The SVG carries classes only, so the book's stylesheet gives it the colours of the light and the dark scheme.

use std::fmt::Write;

/// Width of one bit.
const BIT_PX: u32 = 14;
/// Height of one strip with its labels.
const ROW_PX: u32 = 96;
/// Room for the strip's name, left of the first byte.
const NAME_PX: u32 = 130;
/// A longer strip continues on the next row, so that its text stays readable.
const ROW_BYTES: usize = 6;

/// What a run of bits holds, and with it its colour.
#[derive(Clone, Copy)]
pub enum Kind {
    /// A value of the type's own field.
    Value,
    /// A second value, to tell neighbours apart.
    Other,
    /// A length, a count or a tag the format adds.
    Format,
    /// Bits nothing is stored in.
    Padding,
}

impl Kind {
    fn class(self) -> &'static str {
        match self {
            Self::Value => "tint-blue",
            Self::Other => "tint-green",
            Self::Format => "tint-amber",
            Self::Padding => "faint",
        }
    }
}

/// One strip: its name, the bytes, and the fields from the first bit to the last as `(bits, kind, label)`.
pub struct Strip<'a> {
    pub name: &'a str,
    pub bytes: Vec<u8>,
    pub fields: &'a [(u32, Kind, &'a str)],
}

/// The SVG of `strips`, one below the other, with `title` and `description` for readers who don't see it.
///
/// # Panics
///
/// When the fields of a strip don't add up to its bytes.
pub fn byte_strips(title: &str, description: &str, strips: &[Strip<'_>]) -> String {
    let longest = strips.iter().map(|s| s.bytes.len()).max().unwrap_or(0);
    let longest = longest.min(ROW_BYTES);
    let width = NAME_PX + u32::try_from(longest).expect("a short row") * 8 * BIT_PX + 20;
    let row_count: usize = strips.iter().map(|s| rows(s.bytes.len())).sum();
    let height = u32::try_from(row_count).expect("a few rows") * ROW_PX + 8;
    let mut svg = String::new();
    let out = &mut svg;
    line(
        out,
        format_args!(
            "<svg class=\"vz-svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\" \
             role=\"img\" xmlns=\"http://www.w3.org/2000/svg\">"
        ),
    );
    line(out, format_args!("  <title>{}</title>", escape(title)));
    line(out, format_args!("  <desc>{}</desc>", escape(description)));
    let mut top = 8;
    for strip in strips {
        draw(out, strip, top);
        top += u32::try_from(rows(strip.bytes.len())).expect("a few rows") * ROW_PX;
    }
    line(out, format_args!("</svg>"));
    svg
}

/// The rows a strip of `bytes` takes.
fn rows(bytes: usize) -> usize {
    bytes.div_ceil(ROW_BYTES).max(1)
}

fn draw(out: &mut String, strip: &Strip<'_>, top: u32) {
    let bits: u32 = strip.fields.iter().map(|f| f.0).sum();
    assert_eq!(
        bits as usize,
        strip.bytes.len() * 8,
        "the fields of `{}` don't make its bytes",
        strip.name
    );
    line(
        out,
        format_args!(
            "  <text x=\"4\" y=\"{}\" class=\"strong\">{}</text>",
            top + 37,
            escape(strip.name)
        ),
    );
    let row_bits = u32::try_from(ROW_BYTES).expect("a short row") * 8;
    let mut row_top = top;
    for row in strip.bytes.chunks(ROW_BYTES) {
        draw_bytes(out, row, row_top);
        row_top += ROW_PX;
    }
    let mut start = 0;
    for (index, (bits, kind, label)) in strip.fields.iter().enumerate() {
        // A field that crosses the end of a row is drawn in parts, labelled once.
        let mut at = start;
        start += bits;
        let mut label = Some(*label);
        while at < start {
            let row_end = (at / row_bits + 1) * row_bits;
            let part = start.min(row_end) - at;
            let x = NAME_PX + (at % row_bits) * BIT_PX;
            let wide = part * BIT_PX;
            let row_top = top + at / row_bits * ROW_PX;
            line(
                out,
                format_args!(
                    "  <rect x=\"{x}\" y=\"{}\" width=\"{wide}\" height=\"24\" class=\"{}\"/>",
                    row_top + 22,
                    kind.class()
                ),
            );
            if let Some(label) = label.take() {
                // Labels of neighbours alternate between two lines, so short fields don't overlap.
                let label_y = row_top + if index % 2 == 0 { 62 } else { 78 };
                line(
                    out,
                    format_args!(
                        "  <text x=\"{}\" y=\"{label_y}\" text-anchor=\"middle\" class=\"small\">{}</text>",
                        x + wide / 2,
                        escape(label)
                    ),
                );
            }
            at += part;
        }
    }
    // Byte boundaries and bit ticks over the fields.
    let mut row_top = top;
    for row in strip.bytes.chunks(ROW_BYTES) {
        draw_ticks(out, row.len(), row_top);
        row_top += ROW_PX;
    }
}

/// The value of each byte, above its bits.
fn draw_bytes(out: &mut String, bytes: &[u8], top: u32) {
    let mut x = NAME_PX;
    for byte in bytes {
        line(
            out,
            format_args!(
                "  <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" class=\"mono\">{byte:02X}</text>",
                x + 4 * BIT_PX,
                top + 14
            ),
        );
        x += 8 * BIT_PX;
    }
}

fn draw_ticks(out: &mut String, bytes: usize, top: u32) {
    let mut x = NAME_PX;
    for index in 0..=bytes * 8 {
        let (class, from) = if index % 8 == 0 {
            ("line", top + 18)
        } else {
            ("thin", top + 40)
        };
        line(
            out,
            format_args!(
                "  <path d=\"M{x} {from} V{}\" class=\"{class}\"/>",
                top + 46
            ),
        );
        x += BIT_PX;
    }
}

fn line(out: &mut String, args: std::fmt::Arguments<'_>) {
    out.write_fmt(args).expect("a String takes any text");
    out.push('\n');
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Height of the tallest bar.
const BAR_MAX_PX: u32 = 220;
/// Width of one bar, and the gap after a group of two.
const BAR_PX: u32 = 26;
const BAR_GAP_PX: u32 = 6;
const GROUP_GAP_PX: u32 = 26;
/// Room below the bars for the case name, above them for the legend.
const AXIS_PX: u32 = 60;
const LEGEND_PX: u32 = 36;

/// A bar chart of `rv32ic` against `thumbv6m` flash, in bytes, one group of two bars per case.
///
/// # Panics
///
/// When `cases` is empty.
pub fn flash_bars(title: &str, description: &str, cases: &[(&str, u32, u32)]) -> String {
    let max = cases
        .iter()
        .flat_map(|(_, a, b)| [*a, *b])
        .max()
        .expect("at least one case");
    let group_width = 2 * BAR_PX + BAR_GAP_PX + GROUP_GAP_PX;
    let width = u32::try_from(cases.len()).expect("a few cases") * group_width + 20;
    let height = LEGEND_PX + BAR_MAX_PX + AXIS_PX;
    let mut svg = String::new();
    let out = &mut svg;
    line(
        out,
        format_args!(
            "<svg class=\"vz-svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\" \
             role=\"img\" xmlns=\"http://www.w3.org/2000/svg\">"
        ),
    );
    line(out, format_args!("  <title>{}</title>", escape(title)));
    line(out, format_args!("  <desc>{}</desc>", escape(description)));

    let baseline = LEGEND_PX + BAR_MAX_PX;
    line(
        out,
        format_args!(
            "  <path d=\"M10 {baseline} H{}\" class=\"line\"/>",
            width - 10
        ),
    );
    // Legend.
    line(
        out,
        format_args!("  <rect x=\"10\" y=\"8\" width=\"14\" height=\"14\" class=\"blue\"/>"),
    );
    line(
        out,
        format_args!("  <text x=\"30\" y=\"19\" class=\"small\">rv32ic</text>"),
    );
    line(
        out,
        format_args!("  <rect x=\"100\" y=\"8\" width=\"14\" height=\"14\" class=\"green\"/>"),
    );
    line(
        out,
        format_args!("  <text x=\"120\" y=\"19\" class=\"small\">thumbv6m</text>"),
    );

    let mut x = 10;
    for (name, rv32ic, thumbv6m) in cases {
        for (value, class) in [(*rv32ic, "blue"), (*thumbv6m, "green")] {
            let bar_height: u32 = (u64::from(value) * u64::from(BAR_MAX_PX) / u64::from(max))
                .try_into()
                .expect("a bar fits its own chart");
            let y = baseline - bar_height;
            line(
                out,
                format_args!(
                    "  <rect x=\"{x}\" y=\"{y}\" width=\"{BAR_PX}\" height=\"{bar_height}\" class=\"{class}\"/>"
                ),
            );
            line(
                out,
                format_args!(
                    "  <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" class=\"small mono\">{value}</text>",
                    x + BAR_PX / 2,
                    y.saturating_sub(4).max(10)
                ),
            );
            x += BAR_PX;
        }
        line(
            out,
            format_args!(
                "  <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" class=\"small mono\">{}</text>",
                x - BAR_PX - BAR_GAP_PX / 2,
                baseline + 18,
                escape(name)
            ),
        );
        x += BAR_GAP_PX + GROUP_GAP_PX;
    }
    line(out, format_args!("</svg>"));
    svg
}
