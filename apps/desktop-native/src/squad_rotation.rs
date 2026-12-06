//! Ephemeral, bounded presentation-only selection for manual A/B rest.
#[derive(Default)]
pub(crate) struct RotationControls {
    pub(crate) expanded: bool,
    pub(crate) selected: Vec<String>,
}

pub(crate) enum RotationEdit {
    TogglePanel,
    Toggle(String),
    Clear,
}

impl RotationControls {
    pub(crate) fn edit(&mut self, edit: RotationEdit) {
        match edit {
            RotationEdit::TogglePanel => {
                self.expanded = !self.expanded;
                self.selected.clear();
            }
            RotationEdit::Toggle(id) if self.expanded => {
                if let Some(index) = self.selected.iter().position(|p| p == &id) {
                    self.selected.remove(index);
                } else if self.selected.len() < 11 {
                    self.selected.push(id);
                }
            }
            RotationEdit::Toggle(_) => {}
            RotationEdit::Clear => self.selected.clear(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_selection_is_bounded_toggleable_and_cleared_on_close() {
        let mut state = RotationControls::default();
        state.edit(RotationEdit::Toggle("ignored".into()));
        assert!(state.selected.is_empty());
        state.edit(RotationEdit::TogglePanel);
        assert!(state.expanded);
        for i in 0..12 {
            state.edit(RotationEdit::Toggle(format!("p{i}")));
        }
        assert_eq!(state.selected.len(), 11);
        state.edit(RotationEdit::Toggle("p0".into()));
        assert_eq!(state.selected.len(), 10);
        state.edit(RotationEdit::Clear);
        assert!(state.selected.is_empty());
        state.edit(RotationEdit::Toggle("p5".into()));
        state.edit(RotationEdit::TogglePanel);
        assert!(!state.expanded && state.selected.is_empty());
        state.edit(RotationEdit::TogglePanel);
        assert!(state.expanded && state.selected.is_empty());
    }
}
