// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use crate::{ModePalette, smolweb::SmolwebPalette};
use tinct::{Palette, Srgb, color_to_hex};

/// Document defaults. These are aliases of two existing roles, not new seeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaperInk {
    pub paper: Srgb,
    pub ink: Srgb,
}

impl From<Palette> for PaperInk {
    fn from(palette: Palette) -> Self {
        Self { paper: palette.surface, ink: palette.text }
    }
}

impl ModePalette {
    pub fn paper_ink(&self) -> PaperInk {
        self.palette.into()
    }

    /// Reader uses the syntax roles gated against this very surface.
    pub fn reader_palette(&self) -> SmolwebPalette {
        let pair = self.paper_ink();
        SmolwebPalette {
            bg: color_to_hex(pair.paper),
            fg: color_to_hex(pair.ink),
            link: color_to_hex(self.syntax.link),
            quote: color_to_hex(self.syntax.quote),
            pre_bg: color_to_hex(self.palette.surface_2),
        }
    }
}
