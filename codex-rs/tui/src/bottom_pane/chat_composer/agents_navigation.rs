//! Availability of the empty-prompt agents shortcut and its footer hint.
//!
//! Draft contents, transient input surfaces, and explicit editor remaps take precedence.

use super::*;

impl ChatComposer {
    pub(crate) fn agents_navigation_key_available(&self) -> bool {
        self.pane_arrow_bound(KeyCode::Left)
    }

    fn pane_arrow_bound(&self, arrow: KeyCode) -> bool {
        let keys = match (self.draft.textarea.is_vim_normal_mode(), arrow) {
            (true, KeyCode::Left) => &self.keymap.vim_normal.move_left,
            (true, KeyCode::Right) => &self.keymap.vim_normal.move_right,
            (false, KeyCode::Left) => &self.keymap.editor.move_left,
            (false, KeyCode::Right) => &self.keymap.editor.move_right,
            _ => return false,
        };
        keys.is_pressed(arrow.into())
    }

    pub(in crate::bottom_pane) fn pane_arrow_available(&self, arrow: KeyCode) -> bool {
        self.pane_arrow_bound(arrow)
            && self.empty_prompt_navigation_available()
            && self.footer_mode() == FooterMode::ComposerEmpty
            && !self.blocks_direct_input
            && !self.image_paste_is_current()
    }

    pub(super) fn agents_navigation_available(&self) -> bool {
        self.agents_navigation_key_available() && self.empty_prompt_navigation_available()
    }

    fn empty_prompt_navigation_available(&self) -> bool {
        self.command_center_enabled
            && self.has_focus
            && self.draft.input_enabled
            && self.slash_commands_enabled()
            && self.is_empty()
            && !self.is_in_paste_burst()
            && !self.popup_active()
            && !self.draft.textarea.is_vim_operator_pending()
    }

    pub(super) fn handle_agents_navigation(&mut self, key: KeyEvent) -> bool {
        if key.kind == KeyEventKind::Press
            && key_hint::plain(KeyCode::Left).is_press(key)
            && self.agents_navigation_available()
        {
            self.app_event_tx.send(AppEvent::OpenAgentsOverview);
            return true;
        }
        false
    }
}
