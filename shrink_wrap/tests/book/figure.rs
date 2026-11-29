//! Figures drawn from the bytes a test really wrote: strips of bytes, each bit coloured by the field it belongs to.
//! The SVG carries classes only, so the book's stylesheet gives it the colours of the light and the dark scheme.

use std::fmt::Write;

/// Width of one bit.
const BIT_PX: u32 = 14;
/// Height of one strip with its labels.
const ROW_PX: u32 = 96;
/// Room for the strip's name, left of the first byte.
const NAME_PX: u32 = 130;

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
    let width = NAME_PX + u32::try_from(longest).expect("a short strip") * 8 * BIT_PX + 20;
    let height = u32::try_from(strips.len()).expect("a few strips") * ROW_PX + 8;
    let mut svg = String::new();
    let out = &mut svg;
    line(
        out,
        format_args!(
            "<svg class=\"ww-svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\" \
             role=\"img\" xmlns=\"http://www.w3.org/2000/svg\">"
        ),
    );
    line(out, format_args!("  <title>{}</title>", escape(title)));
    line(out, format_args!("  <desc>{}</desc>", escape(description)));
    let mut top = 8;
    for strip in strips {
        draw(out, strip, top);
        top += ROW_PX;
    }
    line(out, format_args!("</svg>"));
    svg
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
    let mut x = NAME_PX;
    for byte in &strip.bytes {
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
    let mut x = NAME_PX;
    for (index, (bits, kind, label)) in strip.fields.iter().enumerate() {
        let wide = bits * BIT_PX;
        line(
            out,
            format_args!(
                "  <rect x=\"{x}\" y=\"{}\" width=\"{wide}\" height=\"24\" class=\"{}\"/>",
                top + 22,
                kind.class()
            ),
        );
        // Labels of neighbours alternate between two lines, so short fields don't overlap.
        let label_y = top + if index % 2 == 0 { 62 } else { 78 };
        line(
            out,
            format_args!(
                "  <text x=\"{}\" y=\"{label_y}\" text-anchor=\"middle\" class=\"small\">{}</text>",
                x + wide / 2,
                escape(label)
            ),
        );
        x += wide;
    }
    // Byte boundaries and bit ticks over the fields.
    let mut bit_x = NAME_PX;
    for index in 0..=strip.bytes.len() * 8 {
        let (class, from) = if index % 8 == 0 {
            ("line", top + 18)
        } else {
            ("thin", top + 40)
        };
        line(
            out,
            format_args!(
                "  <path d=\"M{bit_x} {from} V{}\" class=\"{class}\"/>",
                top + 46
            ),
        );
        bit_x += BIT_PX;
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
