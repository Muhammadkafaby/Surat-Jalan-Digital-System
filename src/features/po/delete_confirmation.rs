// Port of src/features/po/utils/delete-confirmation.ts

#[derive(Debug, Clone)]
pub struct DeleteConfirmationState {
    pub confirmation_text: String,
    pub is_acknowledged: bool,
    pub is_pending: bool,
    pub not_printed_count: i64,
    pub po_number: String,
}

pub fn can_submit_delete_confirmation(state: &DeleteConfirmationState) -> bool {
    state.is_acknowledged
        && state.confirmation_text == state.po_number
        && !state.is_pending
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_state() -> DeleteConfirmationState {
        DeleteConfirmationState {
            confirmation_text: "678/PPU SOF CCM/VII/2026".into(),
            is_acknowledged: true,
            is_pending: false,
            not_printed_count: 92,
            po_number: "678/PPU SOF CCM/VII/2026".into(),
        }
    }

    #[test]
    fn allows_confirmation_even_with_unprinted_delivery_notes() {
        assert!(can_submit_delete_confirmation(&base_state()));
    }

    #[test]
    fn rejects_when_acknowledgement_unchecked() {
        let state = DeleteConfirmationState {
            is_acknowledged: false,
            ..base_state()
        };
        assert!(!can_submit_delete_confirmation(&state));
    }

    #[test]
    fn rejects_when_po_number_not_exact() {
        let state = DeleteConfirmationState {
            confirmation_text: "678/PPU SOF CCM/VII/2026 ".into(),
            ..base_state()
        };
        assert!(!can_submit_delete_confirmation(&state));
    }

    #[test]
    fn rejects_double_submit_while_pending() {
        let state = DeleteConfirmationState {
            is_pending: true,
            ..base_state()
        };
        assert!(!can_submit_delete_confirmation(&state));
    }
}
