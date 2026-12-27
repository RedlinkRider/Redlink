//! What every menu page draws, compared with `src/testdata/menu.txt`.

use super::{
    MAIN_ITEM_NAMES, MenuController, MenuKind, MenuShortcut, SaveMessage,
    options,
};
use crate::screen::recording::{Fixture, assert_recorded};
use redlink_definitions::{GameDefinitions, MapNamingScheme, menu_text};
use winit::keyboard::KeyCode;

const NO_KEYS: &[KeyCode] = &[];

#[test]
fn every_menu_page_draws_what_the_record_says() {
    let mut record = String::new();
    for (art, fixture) in
        [("artwork", Fixture::new(names())), ("no artwork", Fixture::new([]))]
    {
        for width in [320.0, 427.0] {
            let mut book =
                Book { record: &mut record, fixture: &fixture, art, width };
            book.main_pages();
            book.options_pages();
        }
    }
    assert_recorded("menu.txt", include_str!("../testdata/menu.txt"), &record);
}

/// Every picture the menu may draw, and the flat behind Options. The fixture
/// sizes them by their order.
fn names() -> impl Iterator<Item = String> {
    ["M_DOOM", "M_SKULL1", "M_SKULL2", "M_NEWG", "M_SKILL", "M_EPISOD"]
        .into_iter()
        .chain(MAIN_ITEM_NAMES)
        .chain(["M_JKILL", "M_ROUGH", "M_HURT", "M_ULTRA", "M_NMARE"])
        .chain(["M_EPI1", "M_EPI2", "M_EPI3", "M_EPI4"])
        .chain(["HELP", "HELP1", "HELP2", "FLOOR7_2"])
        .chain(options::PICTURE_NAMES)
        .map(str::to_owned)
}

/// Writes pages at one width, with or without artwork.
struct Book<'a> {
    record: &'a mut String,
    fixture: &'a Fixture,
    art: &'a str,
    width: f32,
}

impl Book<'_> {
    fn menu(&self, scheme: MapNamingScheme, episodes: &[u8]) -> MenuController {
        let mut menu = MenuController::new(
            GameDefinitions::builtin(),
            &self.fixture.pictures,
            episodes.to_vec(),
            scheme,
            self.width,
        );
        menu.set_viewport_width(self.width);
        menu.set_in_game(true);
        menu.open(MenuKind::Doom);
        menu
    }

    /// Writes the page `keys` lead to, `elapsed` seconds later.
    fn page(
        &mut self,
        name: &str,
        menu: &mut MenuController,
        keys: &[KeyCode],
        elapsed: f32,
    ) {
        for &key in keys {
            menu.key(key);
        }
        let mut sprites = Vec::new();
        menu.advance(elapsed, &mut sprites);
        let title = format!("{name}, {}, {}", self.width, self.art);
        self.fixture.write(self.record, &title, &sprites);
    }

    fn main_pages(&mut self) {
        use KeyCode::{ArrowDown, Enter, Escape, KeyN, KeyQ, KeyR};
        let mut doom = self.menu(MapNamingScheme::Episodes, &[1]);
        self.page("main menu of Doom", &mut doom, NO_KEYS, 0.0);
        self.page("next item, other skull", &mut doom, &[ArrowDown], 0.25);
        self.page("episodes", &mut doom, &[KeyN, ArrowDown], 0.0);
        self.page("missing episode", &mut doom, &[Enter], 0.0);
        self.page("skills", &mut doom, &[Enter, KeyCode::KeyK], 0.0);
        self.page("Nightmare message", &mut doom, &[KeyN], 0.0);
        self.page("skills again", &mut doom, &[Escape], 0.0);
        self.page("first help page", &mut doom, &[Escape, Escape, KeyR], 0.0);
        self.page("second help page", &mut doom, &[Enter], 0.0);
        self.page("main menu again", &mut doom, &[Escape], 0.0);
        self.page("quit message", &mut doom, &[KeyQ], 0.0);
        doom.open_shortcut(MenuShortcut::EndGame);
        self.page("End Game message", &mut doom, NO_KEYS, 0.0);
        let wads = ["DOOM2.WAD".to_owned(), "MUSIC.WAD".to_owned()];
        let question = menu_text::changed_map_message(&wads);
        doom.show_save_message(SaveMessage::Quickload, &question);
        self.page("changed map question", &mut doom, NO_KEYS, 0.0);
        let mut doom = self.menu(MapNamingScheme::Episodes, &[1, 2, 3, 4]);
        self.page("four episodes", &mut doom, &[KeyN], 0.0);
        let mut doom2 = self.menu(MapNamingScheme::Numbered, &[]);
        self.page("main menu of Doom II", &mut doom2, NO_KEYS, 0.0);
        self.page("skills of Doom II", &mut doom2, &[KeyN], 0.0);
        doom2.open_shortcut(MenuShortcut::Help);
        self.page("help page of Doom II", &mut doom2, NO_KEYS, 0.0);
    }

    fn options_pages(&mut self) {
        use KeyCode::{ArrowDown, ArrowUp, Enter, Escape, KeyO};
        let mut menu = self.menu(MapNamingScheme::Episodes, &[1]);
        self.page("Options", &mut menu, &[KeyO], 0.0);
        for category in 0..options::category_count() {
            self.page("Options category", &mut menu, &[Enter], 0.0);
            menu.key(ArrowDown);
            if options::has_description(&menu.doom.options) {
                self.page("second row", &mut menu, NO_KEYS, 0.0);
            }
            if menu.doom.options.sound_selection().0 == "Keybindings" {
                self.page("last row", &mut menu, &[ArrowUp, ArrowUp], 0.0);
                menu.scroll(false);
                self.page("one row up", &mut menu, NO_KEYS, 0.0);
            }
            menu.key(Escape);
            assert_eq!(
                menu.doom.options.sound_selection(),
                ("Options", category)
            );
            menu.key(ArrowDown);
        }
        let mut sprites = Vec::new();
        menu.doom.append_classic_options_sprites(&mut sprites);
        let title =
            format!("original Options page, {}, {}", self.width, self.art);
        self.fixture.write(self.record, &title, &sprites);
        self.page("main menu after Options", &mut menu, &[Escape], 0.0);
    }
}
