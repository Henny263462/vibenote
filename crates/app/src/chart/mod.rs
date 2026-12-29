mod axes;
mod bars;
mod brush;
mod frame;
mod lines;
mod live;
mod round;
mod tip;

pub use live::Live;

use gpui::{Hsla, rgb};
use vibenote_core::chart::{Data, Kind, Plan, Trait};

pub const HIGH: f32 = 300.;

pub struct Palette {
    pub key: &'static str,
    pub name: &'static str,
    light: [u32; 8],
    dark: [u32; 8],
}

pub const PALETTES: &[Palette] = &[
    Palette {
        key: "",
        name: "Standard",
        light: [0x257de0, 0xf47230, 0x00b894, 0xf2a600, 0xee7fac, 0x008a17, 0x6a4ce2, 0xec4647],
        dark: [0x338ced, 0xe76624, 0x00a888, 0xd28e05, 0xe24d8b, 0x0aac23, 0x9887ef, 0xeb6263],
    },
    Palette {
        key: "ocean",
        name: "Ocean",
        light: [0x2e81ba, 0x1fc7bf, 0x5360c9, 0x1d7c4e, 0x1bbcfb, 0x734c93, 0x2baf8c, 0x5d93fe],
        dark: [0x0073aa, 0x17abab, 0x5572f6, 0x348b55, 0x059dd2, 0x9551d4, 0x3daf89, 0x5684d4],
    },
    Palette {
        key: "sunset",
        name: "Sunset",
        light: [0xe63802, 0xcea639, 0xa83b6e, 0xf38400, 0xa8305a, 0xd68bf6, 0xf28119, 0xa98ffd],
        dark: [0xad3515, 0xc09235, 0xae437d, 0x9e8b2c, 0xbf1f51, 0xbe6dd2, 0xa8572b, 0x9987f5],
    },
    Palette {
        key: "forest",
        name: "Forest",
        light: [0x1fb36d, 0xc5b12f, 0x22bdb3, 0xd17620, 0x336607, 0x01a5cc, 0xafa436, 0xd6334a],
        dark: [0x09792e, 0x9c850d, 0x0eaf98, 0xbc6127, 0x83a34b, 0x20a9cf, 0x706b00, 0xeb7058],
    },
    Palette {
        key: "berry",
        name: "Berry",
        light: [0xb72072, 0x8d88ec, 0xf4755e, 0x66a6e5, 0x983696, 0xe39e55, 0x455aac, 0x15c0ca],
        dark: [0xad3475, 0x8d78f9, 0xf85943, 0x4ba1e8, 0x9b3a94, 0xa36911, 0x475dac, 0x22aba1],
    },
];

impl Palette {
    pub fn find(key: &str) -> &'static Self {
        PALETTES.iter().find(|palette| palette.key == key).unwrap_or(&PALETTES[0])
    }

    pub fn color(&self, index: usize, dark: bool) -> Hsla {
        rgb(if dark { self.dark } else { self.light }[index % 8]).into()
    }
}

pub struct Figure {
    pub plan: Plan,
    pub data: Option<Data>,
    pub nth: usize,
}

impl Figure {
    pub fn high(&self) -> f32 {
        let known = self.data.as_ref().is_some_and(|data| !data.is_empty());
        self.plan.height.unwrap_or(if known { HIGH } else { 96. })
    }

    fn color(&self, index: usize, dark: bool) -> Hsla {
        Palette::find(&self.plan.palette).color(index, dark)
    }

    fn stacks(&self) -> bool {
        self.plan.has(Trait::Stacked) && matches!(self.plan.kind, Kind::Columns | Kind::Bars | Kind::Area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_a_name() {
        assert!(PALETTES.iter().all(|palette| vibenote_lang::known(palette.name)));
        for (kind, _, name, _) in vibenote_core::chart::KINDS {
            assert!(vibenote_lang::known(name), "{name}");
            assert!(crate::assets::ICONS.iter().any(|(icon, _)| *icon == format!("icons/{}.svg", icon_of(*kind))));
        }
    }
}

pub fn icon_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Columns => "chart",
        Kind::Bars => "chart-bars",
        Kind::Line => "chart-line",
        Kind::Area => "chart-area",
        Kind::Pie => "chart-pie",
        Kind::Donut => "chart-ring",
        Kind::Scatter => "chart-dots",
        Kind::Radar => "chart-net",
    }
}
