//! How good the operator wants their video to look, as four presets in plain terms.

use lemonfiber_words::bytes::span;
use serde::{Deserialize, Serialize};

/// How good the operator wants their media to look, and how much disk they will
/// spend on it — chosen without ever learning what a custom format is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    /// Good enough on a laptop or tablet: 720p–1080p, smaller encodes.
    SpaceSaving,
    /// Looks right on a TV, at sensible file sizes: 1080p, good encodes. The one
    /// chosen when the operator expresses no preference.
    Balanced,
    /// The best 1080p available, with size a secondary concern: 1080p, high-bitrate.
    HighQuality,
    /// 4K where it exists, with HDR preserved: 2160p, very large files.
    Maximum,
}

/// What choosing a preset practically costs: the resolution it targets, roughly how
/// much disk an hour of it takes, and whether a typical client will have to
/// transcode it — the three things the choice actually decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consequence {
    /// The resolution and encode the preset targets, in plain terms.
    pub resolution: &'static str,
    /// Roughly how much disk an hour of content at this preset takes.
    pub size_per_hour: String,
    /// What playback costs: whether content at this preset plays directly on most
    /// devices, or commonly needs transcoding — and what that means.
    pub transcoding: &'static str,
}

impl Preset {
    /// Every preset, in the order they are offered — least to most demanding.
    pub const ALL: [Self; 4] = [
        Self::SpaceSaving,
        Self::Balanced,
        Self::HighQuality,
        Self::Maximum,
    ];

    /// The preset chosen when the operator expresses no preference: looks right on a
    /// television at sensible file sizes.
    #[must_use]
    pub const fn default_preset() -> Self {
        Self::Balanced
    }

    /// The plain-language name an operator selects the preset by, and that it is
    /// stored under — never a custom-format or scoring term.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SpaceSaving => "space-saving",
            Self::Balanced => "balanced",
            Self::HighQuality => "high-quality",
            Self::Maximum => "maximum",
        }
    }

    /// The preset an operator named, or `None` where the name is not one of the four
    /// — so a mistyped choice is refused rather than guessed.
    #[must_use]
    pub fn from_label(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| preset.label() == name)
    }

    /// What the preset means, in the operator's terms rather than the tool's.
    #[must_use]
    pub const fn means(self) -> &'static str {
        match self {
            Self::SpaceSaving => "Good enough on a laptop or tablet.",
            Self::Balanced => "Looks right on a TV, at sensible file sizes.",
            Self::HighQuality => "The best 1080p available; size is secondary.",
            Self::Maximum => "4K where it exists, with HDR preserved.",
        }
    }

    /// What the preset practically costs — resolution, size per hour, and the
    /// transcoding it implies — so the choice is made knowing its consequence.
    #[must_use]
    pub fn consequence(self) -> Consequence {
        let (resolution, transcoding) = match self {
            Self::SpaceSaving => (
                "720p–1080p, smaller encodes",
                "plays directly on virtually any device",
            ),
            Self::Balanced => ("1080p, good encodes", "plays directly on most devices"),
            Self::HighQuality => (
                "1080p, high-bitrate",
                "plays directly on most devices; a weak client may transcode",
            ),
            Self::Maximum => (
                "2160p (4K), HDR preserved",
                "4K HDR often needs transcoding on a device that cannot play \
                    it directly, which is CPU-bound without hardware support",
            ),
        };
        let (least, most) = self.range_per_hour();
        Consequence {
            resolution,
            size_per_hour: format!("about {} per hour", span(least, most)),
            transcoding,
        }
    }

    /// Whether choosing this preset commonly forces the media server to transcode
    /// — true only for the 4K HDR maximum, the one whose [`Consequence`] calls
    /// transcoding a likely cost. It is the gate a host without hardware
    /// transcoding warns on, so the plain boolean lives beside the prose it agrees
    /// with rather than being read back out of that prose.
    #[must_use]
    pub const fn likely_needs_transcoding(self) -> bool {
        matches!(self, Self::Maximum)
    }

    /// The fewest and the most bytes an hour of content at this preset roughly takes.
    #[must_use]
    pub const fn range_per_hour(self) -> (u64, u64) {
        match self {
            Self::SpaceSaving => (500_000_000, 1_000_000_000),
            Self::Balanced => (2_000_000_000, 3_000_000_000),
            Self::HighQuality => (4_000_000_000, 6_000_000_000),
            Self::Maximum => (10_000_000_000, 25_000_000_000),
        }
    }

    /// Roughly how many bytes an hour of content at this preset takes: the midpoint of
    /// [`Self::range_per_hour`], a representative figure rather than a guarantee.
    #[must_use]
    pub const fn bytes_per_hour(self) -> u64 {
        let (least, most) = self.range_per_hour();
        u64::midpoint(least, most)
    }
}
