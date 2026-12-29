#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tint(pub [u8; 3]);

const NAMES: &[(&str, u32)] = &[
    ("black", 0x000000),
    ("silver", 0xc0c0c0),
    ("gray", 0x808080),
    ("grey", 0x808080),
    ("white", 0xffffff),
    ("maroon", 0x800000),
    ("red", 0xff0000),
    ("purple", 0x800080),
    ("magenta", 0xff00ff),
    ("fuchsia", 0xff00ff),
    ("green", 0x008000),
    ("lime", 0x00ff00),
    ("lightgreen", 0x90ee90),
    ("olive", 0x808000),
    ("yellow", 0xffff00),
    ("gold", 0xffd700),
    ("navy", 0x000080),
    ("blue", 0x0000ff),
    ("lightblue", 0xadd8e6),
    ("teal", 0x008080),
    ("aqua", 0x00ffff),
    ("cyan", 0x00ffff),
    ("orange", 0xffa500),
    ("brown", 0xa52a2a),
    ("pink", 0xffc0cb),
    ("violet", 0xee82ee),
];

impl Tint {
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        if let Some(hex) = text.strip_prefix('#') {
            let value = u32::from_str_radix(hex, 16).ok().filter(|_| hex.bytes().all(|byte| byte.is_ascii_hexdigit()))?;
            return match hex.len() {
                3 => Some(Self([8, 4, 0].map(|shift| ((value >> shift) & 15) as u8 * 17))),
                6 => Some(Self::of(value)),
                8 => Some(Self::of(value >> 8)),
                _ => None,
            };
        }
        if let Some(inner) = text.strip_prefix("rgb").and_then(|rest| rest.trim_start_matches('a').strip_prefix('(')?.strip_suffix(')')) {
            let mut parts = inner.split([',', ' ', '/']).filter(|part| !part.is_empty()).map(|part| part.parse::<f32>().ok());
            let mut next = || Some(parts.next()??.clamp(0., 255.) as u8);
            return Some(Self([next()?, next()?, next()?]));
        }
        NAMES.iter().find(|(name, _)| *name == text).map(|(_, value)| Self::of(*value))
    }

    fn of(value: u32) -> Self {
        Self([(value >> 16) as u8, (value >> 8) as u8, value as u8])
    }
}

impl std::fmt::Display for Tint {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [red, green, blue] = self.0;
        write!(out, "#{red:02x}{green:02x}{blue:02x}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_way_to_write_a_color() {
        for text in ["#ff8800", "#F80", "rgb(255, 136, 0)", "rgba(255,136,0,0.5)", "#ff8800cc"] {
            assert_eq!(Tint::read(text).map(|tint| tint.to_string()).as_deref(), Some("#ff8800"), "{text}");
        }
        assert_eq!(Tint::read("Red"), Some(Tint([255, 0, 0])));
        for text in ["", "#12", "#xyzxyz", "var(--x)", "rgb(1,2)", "#+12345"] {
            assert_eq!(Tint::read(text), None, "{text}");
        }
    }
}
