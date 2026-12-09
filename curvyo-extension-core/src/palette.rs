//! The palettes an extension provides (ADR r5pn decision 1): static data, listed by the shell
//! beside the user's palettes and never stored in the library.

/// One colour of a provided palette; its maker is the palette's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvidedEntry {
    /// Red, green, blue and alpha.
    pub rgba: [u8; 4],
    /// The colour's name, 1 to 40 characters.
    pub name: Option<&'static str>,
    /// The maker's code, 1 to 24 characters.
    pub code: Option<&'static str>,
}

/// One palette an extension provides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvidedPalette {
    /// The id inside the extension; the full id is `<extension id>/<id>` and never changes, as it
    /// is stored in thread links and project copies.
    pub id: &'static str,
    /// The name, 1 to 32 characters.
    pub name: &'static str,
    /// The thread maker, 1 to 40 characters; every entry has it.
    pub maker: Option<&'static str>,
    /// The entries, 1 to 1024.
    pub entries: &'static [ProvidedEntry],
}
