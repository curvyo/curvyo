//! The accessible description of the Advanced disclosure's changed marker
//! (`specs/cb8k-image-sharpen` criterion 43, `ux-notes.md` §9.2).

/// "Changed: " and the hidden parts that differ from what Laser (auto) would give, in the order
/// Preset, Dither, steps ("1 step", "3 steps"); `None` when nothing differs (no marker).
#[must_use]
pub fn advanced_changed(preset: bool, dither: bool, hidden_steps: usize) -> Option<String> {
    let mut parts = Vec::new();
    if preset {
        parts.push("Preset".to_owned());
    }
    if dither {
        parts.push("Dither".to_owned());
    }
    match hidden_steps {
        0 => {}
        1 => parts.push("1 step".to_owned()),
        n => parts.push(format!("{n} steps")),
    }
    (!parts.is_empty()).then(|| format!("Changed: {}", parts.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::advanced_changed;

    #[test]
    fn the_description_lists_preset_dither_and_steps_in_order() {
        assert_eq!(advanced_changed(false, false, 0), None);
        assert_eq!(
            advanced_changed(true, false, 0).as_deref(),
            Some("Changed: Preset")
        );
        assert_eq!(
            advanced_changed(false, true, 0).as_deref(),
            Some("Changed: Dither")
        );
        assert_eq!(
            advanced_changed(false, false, 1).as_deref(),
            Some("Changed: 1 step")
        );
        assert_eq!(
            advanced_changed(false, false, 2).as_deref(),
            Some("Changed: 2 steps")
        );
        assert_eq!(
            advanced_changed(true, true, 3).as_deref(),
            Some("Changed: Preset, Dither, 3 steps")
        );
    }
}
