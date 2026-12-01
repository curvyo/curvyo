//! The tool picks of a plotter operation beyond Score's tool (`specs/0159-cutting-plotter`
//! criteria 47 to 49, 69, `adrs.md` PL14, PL26): a Cut's Blade, Foil's Size and the GPGL
//! Carriage, stored in `op_options`.

/// The `op_options` key of a Cut's Blade.
pub const KEY_BLADE: &str = "blade";
/// The `op_options` key of Foil's Size.
pub const KEY_SIZE: &str = "size";
/// The `op_options` key of the Carriage on a two-carriage GPGL page (criterion 69).
pub const KEY_CARRIAGE: &str = "carriage";

/// The blade of a Cut on a Design Space page (criterion 48).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Blade {
    /// The Fine-point blade, which every Cricut has.
    #[default]
    FinePoint,
    /// The Deep-point blade.
    DeepPoint,
    /// The rotary blade (Maker only).
    Rotary,
    /// The knife blade (Maker only).
    Knife,
}

impl Blade {
    /// Every blade, in the Blade strip's order.
    pub const ALL: [Self; 4] = [Self::FinePoint, Self::DeepPoint, Self::Rotary, Self::Knife];

    /// The stored value.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::FinePoint => "fine_point",
            Self::DeepPoint => "deep_point",
            Self::Rotary => "rotary",
            Self::Knife => "knife",
        }
    }

    /// The blade a stored value names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|blade| blade.key() == key)
    }

    /// Its cell in the Blade strip ("Fine-point").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FinePoint => "Fine-point",
            Self::DeepPoint => "Deep-point",
            Self::Rotary => "Rotary",
            Self::Knife => "Knife",
        }
    }

    /// Its tool name ("Deep-point blade"), in the row's line 3 and the group's label.
    #[must_use]
    pub const fn tool_name(self) -> &'static str {
        match self {
            Self::FinePoint => "Fine-point blade",
            Self::DeepPoint => "Deep-point blade",
            Self::Rotary => "Rotary blade",
            Self::Knife => "Knife blade",
        }
    }
}

/// Foil's Size (criterion 47).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FoilSize {
    /// The fine tip.
    Fine,
    /// The medium tip (Proposal: the default).
    #[default]
    Medium,
    /// The bold tip.
    Bold,
}

impl FoilSize {
    /// Every size, in the Size strip's order.
    pub const ALL: [Self; 3] = [Self::Fine, Self::Medium, Self::Bold];

    /// The stored value.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Fine => "fine",
            Self::Medium => "medium",
            Self::Bold => "bold",
        }
    }

    /// The size a stored value names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.key() == key)
    }

    /// Its cell in the Size strip ("Medium").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fine => "Fine",
            Self::Medium => "Medium",
            Self::Bold => "Bold",
        }
    }
}

/// The tool carriage of an operation on a two-carriage GPGL page (criterion 69).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Carriage {
    /// Tool 1, the GP-GL tool select `J1`.
    Tool1,
    /// Tool 2, `J2`.
    Tool2,
}

impl Carriage {
    /// Both, in the Carriage strip's order.
    pub const ALL: [Self; 2] = [Self::Tool1, Self::Tool2];

    /// The stored value.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Tool1 => "tool_1",
            Self::Tool2 => "tool_2",
        }
    }

    /// The carriage a stored value names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.key() == key)
    }

    /// Its cell in the Carriage strip and its words in the play bar ("Tool 1").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tool1 => "Tool 1",
            Self::Tool2 => "Tool 2",
        }
    }

    /// The tool number GP-GL's `J` selects.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Tool1 => 1,
            Self::Tool2 => 2,
        }
    }
}
