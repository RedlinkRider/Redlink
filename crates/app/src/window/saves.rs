//! Quicksave and quickload: F6, F9, and what they ask and say.

use std::io;

use redlink_definitions::{GameMessage, SoundEffect, menu_text};
use tracing::{info, warn};

use super::WindowSession;
use crate::AppError;
use crate::menu::{MenuKind, SaveMessage};
use crate::saved_game::{MapMatch, SaveFolder, SavedGame, SavedGameError};

/// The folder of the saved games, and the one being loaded.
#[derive(Default)]
pub(super) struct Saves {
    pub(super) folder: Option<SaveFolder>,
    /// The quicksave F9 read, which waits for its question.
    asked: Option<(SavedGame, MapMatch)>,
    /// Set while a saved game loads: how the mounted WADs compare with it.
    loading: Option<MapMatch>,
}

impl WindowSession {
    /// Asks to quicksave. Source: `M_QuickSave`, which refuses outside a game
    /// and does nothing between levels.
    pub(super) fn ask_quicksave(&mut self) {
        if !self.session.has_scene() || self.loading_for_new_game {
            self.session.queue_presentation_sound(SoundEffect::Switch);
            if !self.session.in_game() {
                self.session.queue_presentation_sound(SoundEffect::Grunt);
            }
            return;
        }
        if !self.redlink_settings.confirm_quicksave {
            self.session.queue_presentation_sound(SoundEffect::Switch);
            self.quicksave();
            return;
        }
        let slots = self.redlink_settings.quicksave_slots;
        let folder = self.saves.folder.as_ref();
        let replaced =
            folder.and_then(|folder| folder.replaced_quicksave(slots));
        let game = self.session.definitions();
        let text = menu_text::quicksave_message(game, replaced.as_deref());
        self.show_save_message(SaveMessage::Quicksave, &text);
    }

    pub(super) fn quicksave(&mut self) {
        match self.write_quicksave() {
            Ok(()) => self.session.announce(GameMessage::GameSaved),
            Err(error) => {
                warn!(%error, "could not quicksave");
                self.show_error(&format!("could not save the game: {error}"));
            }
        }
    }

    fn write_quicksave(&self) -> Result<(), SavedGameError> {
        let folder = self.saves.folder.as_ref().ok_or_else(|| {
            io::Error::other("there is no folder for saved games")
        })?;
        let Some(game) = self.session.save_game()? else { return Ok(()) };
        folder.quicksave(&game, self.redlink_settings.quicksave_slots)
    }

    /// Reads the newest quicksave and asks whether to load it. Source:
    /// `M_QuickLoad`.
    pub(super) fn ask_quickload(&mut self) {
        if self.loading_for_new_game || self.loading.is_some() {
            return;
        }
        let folder = self.saves.folder.as_ref();
        let Some(path) = folder.and_then(SaveFolder::newest_quicksave) else {
            let text = menu_text::no_quicksave_message();
            self.show_save_message(SaveMessage::Notice, text);
            return;
        };
        let game = match SavedGame::read(&path) {
            Ok(game) => game,
            Err(error) => {
                warn!(path = %path.display(), %error, "could not quickload");
                self.show_error(&format!("could not load the game: {error}"));
                return;
            }
        };
        let Some(resources) = self.session.resource_store() else { return };
        let map_match = game.map.compare(&resources);
        // A changed map is asked about whatever the setting.
        let text = if map_match == MapMatch::OtherMap {
            Some(menu_text::changed_map_message(&game.map.wad_names()))
        } else {
            let asks = self.redlink_settings.confirm_quicksave;
            let texts = resources.game_definitions();
            asks.then(|| {
                menu_text::quickload_message(texts, &game.description())
            })
        };
        self.saves.asked = Some((game, map_match));
        let Some(text) = text else {
            self.session.queue_presentation_sound(SoundEffect::Switch);
            self.quickload();
            return;
        };
        self.show_save_message(SaveMessage::Quickload, &text);
    }

    pub(super) fn quickload(&mut self) {
        let Some((game, map_match)) = self.saves.asked.take() else { return };
        info!(map = %game.map.name, "loading the quicksave");
        self.saves.loading = Some(map_match);
        self.session.load_game(game);
    }

    /// Says after loading a saved game that other WADs are mounted. A changed
    /// map was asked about before.
    pub(super) fn announce_loaded_game(&mut self) {
        if self.saves.loading.take() == Some(MapMatch::OtherWads) {
            self.session.announce(GameMessage::SavedWithOtherWads);
        }
    }

    /// Says why a saved game could not be loaded, over the game that goes on.
    pub(super) fn report_failed_load(&mut self, error: &AppError) {
        if self.saves.loading.take().is_some() {
            self.show_error(&error.to_string());
        }
    }

    fn show_error(&mut self, reason: &str) {
        let text = menu_text::save_error_message(reason);
        self.show_save_message(SaveMessage::Notice, &text);
    }

    fn show_save_message(&mut self, page: SaveMessage, text: &str) {
        self.open_menu(MenuKind::Doom);
        self.session.show_save_message(page, text);
    }
}
