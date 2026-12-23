//! The original menu pages: the main menu, the episodes, the skills, the
//! messages and the help pages.

use redlink_render::ScreenSprite;

use super::{ITEM_STEP, Label, Page, SkullCursor, picture};
use crate::{ScreenFont, ScreenPicture, ScreenPictures};

const MAIN_LEFT: f32 = 97.0;
const LOGO: [f32; 2] = [94.0, 2.0];
/// The first row of the episode and skill menus. Source: `EpiDef`, `NewDef`.
const CHOICES: [f32; 2] = [48.0, 63.0];
const NEW_GAME: [f32; 2] = [96.0, 14.0];
const CHOOSE: [f32; 2] = [54.0, 38.0];
const SKILL_PICTURES: [&str; 5] =
    ["M_JKILL", "M_ROUGH", "M_HURT", "M_ULTRA", "M_NMARE"];
const EPISODE_PICTURES: [&str; 4] = ["M_EPI1", "M_EPI2", "M_EPI3", "M_EPI4"];
const MESSAGE_WIDTH: f32 = 272.0;

/// The pictures the pages may draw, beside the main menu's items and the help
/// pages.
pub fn main_menu_picture_names() -> impl Iterator<Item = &'static str> {
    ["M_DOOM", "M_SKULL1", "M_SKULL2", "M_NEWG", "M_SKILL", "M_EPISOD"]
        .into_iter()
        .chain(SKILL_PICTURES)
}

/// One row of the main menu: its picture, and the text without it.
#[derive(Clone, Copy, Debug)]
pub struct MainMenuItem {
    pub picture: &'static str,
    pub label: &'static str,
}

/// What the game being played puts on the pages.
#[derive(Clone, Debug)]
pub struct MainMenuContents<'a> {
    /// The rows of the main menu, from `top` down.
    pub items: Vec<MainMenuItem>,
    pub top: f32,
    /// Each help page and where its menu puts the skull cursor. A page
    /// without its picture is left out.
    pub help_pages: &'a [(&'a str, [f32; 2])],
    pub nightmare_message: &'a str,
    pub end_game_message: &'a str,
    pub unavailable_message: &'a str,
    pub quit_messages: &'a [String],
}

/// The page shown, with the selected row.
#[derive(Clone, Copy, Debug)]
pub enum MenuPage<'a> {
    Main {
        selected: usize,
    },
    /// The episodes listed, counted from 1.
    Episode {
        episodes: &'a [u8],
        selected: usize,
    },
    Skill {
        selected: usize,
    },
    Message(MenuMessage),
    /// A message made while playing, by [`MainMenu::message_text`].
    Text(&'a MessageText),
    Help(usize),
}

/// A message the player answers or dismisses.
#[derive(Clone, Copy, Debug)]
pub enum MenuMessage {
    Nightmare,
    EndGame,
    EpisodeUnavailable,
    /// One of the quit messages.
    Quit(usize),
}

/// Wrapped lines and where each starts, centred on the screen.
type Lines = Vec<(String, [f32; 2])>;

/// A message laid out for the menu, made by [`MainMenu::message_text`].
#[derive(Clone, Debug, Default)]
pub struct MessageText(Lines);

/// The original menu's pictures and texts.
pub struct MainMenu {
    font: ScreenFont,
    logo: Label,
    items: Vec<Label>,
    top: f32,
    new_game: Label,
    choose_skill: Label,
    skills: [Label; SKILL_PICTURES.len()],
    choose_episode: Label,
    episodes: [Label; EPISODE_PICTURES.len()],
    help_pages: Vec<(ScreenPicture, [f32; 2])>,
    nightmare: Lines,
    end_game: Lines,
    unavailable: Lines,
    quit: Vec<Lines>,
}

impl MainMenu {
    pub fn new(
        pictures: &ScreenPictures,
        font: ScreenFont,
        contents: &MainMenuContents<'_>,
    ) -> Self {
        let label = |name: &str, text: &str| Label::new(pictures, name, text);
        let message = |text: &str| centered_lines(&font, text);
        let mut skill = 0;
        let mut episode = 0;
        Self {
            logo: label("M_DOOM", "DOOM"),
            items: contents
                .items
                .iter()
                .map(|item| label(item.picture, item.label))
                .collect(),
            top: contents.top,
            new_game: label("M_NEWG", "NEW GAME"),
            choose_skill: label("M_SKILL", "CHOOSE SKILL LEVEL"),
            skills: SKILL_PICTURES.map(|name| {
                skill += 1;
                label(name, &format!("Skill {skill}"))
            }),
            choose_episode: label("M_EPISOD", "CHOOSE EPISODE"),
            episodes: EPISODE_PICTURES.map(|name| {
                episode += 1;
                label(name, &format!("Episode {episode}"))
            }),
            help_pages: contents
                .help_pages
                .iter()
                .filter_map(|&(name, skull)| {
                    Some((picture(pictures, name)?, skull))
                })
                .collect(),
            nightmare: message(contents.nightmare_message),
            end_game: message(contents.end_game_message),
            unavailable: message(contents.unavailable_message),
            quit: contents
                .quit_messages
                .iter()
                .map(|text| message(text))
                .collect(),
            font,
        }
    }

    /// Lays out `text`, wrapped and centred, for [`MenuPage::Text`].
    pub fn message_text(&self, text: &str) -> MessageText {
        MessageText(centered_lines(&self.font, text))
    }

    /// How many help pages the WAD has.
    pub const fn help_page_count(&self) -> usize {
        self.help_pages.len()
    }

    /// Draws `page` in the original's 320 by 200 layout. Only a help page
    /// reaches past it, across the viewport.
    pub fn append_sprites(
        &self,
        page: MenuPage<'_>,
        skull: &SkullCursor,
        viewport_width: f32,
        output: &mut Vec<ScreenSprite>,
    ) {
        let mut drawn = Page::new(&self.font, output);
        match page {
            MenuPage::Main { selected } => {
                self.logo.draw(&mut drawn, LOGO);
                for (row, item) in self.items.iter().enumerate() {
                    item.draw(&mut drawn, [MAIN_LEFT, self.item_y(row)]);
                }
                skull.draw(&mut drawn, [MAIN_LEFT, self.top], selected);
            }
            MenuPage::Episode { episodes, selected } => {
                self.draw_episodes(&mut drawn, episodes, selected, skull);
            }
            MenuPage::Skill { selected } => {
                self.new_game.draw(&mut drawn, NEW_GAME);
                self.draw_heading(&mut drawn, &self.choose_skill);
                for (row, skill) in self.skills.iter().enumerate() {
                    skill.draw(&mut drawn, choice(row));
                }
                skull.draw(&mut drawn, CHOICES, selected);
            }
            MenuPage::Message(message) => {
                draw_lines(&mut drawn, self.message(message));
            }
            MenuPage::Text(MessageText(lines)) => {
                draw_lines(&mut drawn, lines);
            }
            MenuPage::Help(page) => {
                let Some(&(picture, cursor)) = self.help_pages.get(page) else {
                    return;
                };
                drawn.output.push(picture.full_screen_sprite(viewport_width));
                skull.draw(&mut drawn, cursor, 0);
            }
        }
        drawn.finish();
    }

    fn draw_episodes(
        &self,
        page: &mut Page<'_>,
        episodes: &[u8],
        selected: usize,
        skull: &SkullCursor,
    ) {
        self.draw_heading(page, &self.choose_episode);
        for &episode in episodes {
            let row = usize::from(episode.saturating_sub(1));
            if let Some(label) = self.episodes.get(row) {
                label.draw(page, choice(row));
            }
        }
        if let Some(&episode) = episodes.get(selected) {
            let row = usize::from(episode.saturating_sub(1));
            skull.draw(page, CHOICES, row);
        }
    }

    /// Draws the title over the choices; its text is centred.
    fn draw_heading(&self, page: &mut Page<'_>, heading: &Label) {
        if !page.picture(heading.picture, CHOOSE) {
            let width = self.font.measure_width(&heading.text);
            page.text(&heading.text, [(320.0 - width) * 0.5, CHOOSE[1]]);
        }
    }

    fn message(&self, message: MenuMessage) -> &Lines {
        const NONE: &Lines = &Vec::new();
        match message {
            MenuMessage::Nightmare => &self.nightmare,
            MenuMessage::EndGame => &self.end_game,
            MenuMessage::EpisodeUnavailable => &self.unavailable,
            MenuMessage::Quit(message) => {
                self.quit.get(message).unwrap_or(NONE)
            }
        }
    }

    /// The top of a main menu row.
    pub fn item_y(&self, row: usize) -> f32 {
        self.top + row as f32 * ITEM_STEP
    }

    /// The row of `page` under `point`.
    pub fn row_at(&self, page: MenuPage<'_>, point: [f32; 2]) -> Option<usize> {
        match page {
            MenuPage::Main { .. } => {
                self.items.iter().enumerate().position(|(row, item)| {
                    let offset =
                        item.picture.map_or(0, |picture| picture.offset[1]);
                    item.hit(point, self.item_y(row) - f32::from(offset))
                })
            }
            MenuPage::Episode { episodes, .. } => {
                episodes.iter().position(|&episode| {
                    let row = usize::from(episode.saturating_sub(1));
                    self.episodes
                        .get(row)
                        .is_some_and(|label| label.hit(point, choice(row)[1]))
                })
            }
            MenuPage::Skill { .. } => self
                .skills
                .iter()
                .enumerate()
                .position(|(row, label)| label.hit(point, choice(row)[1])),
            MenuPage::Message(_) | MenuPage::Text(_) | MenuPage::Help(_) => {
                None
            }
        }
    }
}

/// Where row `row` of the episode or skill menu is drawn.
fn choice(row: usize) -> [f32; 2] {
    [CHOICES[0], CHOICES[1] + row as f32 * ITEM_STEP]
}

fn draw_lines(page: &mut Page<'_>, lines: &Lines) {
    for (line, position) in lines {
        page.text(line, *position);
    }
}

fn centered_lines(font: &ScreenFont, message: &str) -> Lines {
    let lines = font.wrap(message, MESSAGE_WIDTH);
    let line_height = f32::from(font.line_height());
    let top = 100.0 - lines.len() as f32 * line_height * 0.5;
    lines
        .into_iter()
        .enumerate()
        .filter(|(_, line)| !line.is_empty())
        .map(|(index, line)| {
            let x = (320.0 - font.measure_width(&line)) * 0.5;
            (line, [x, top + index as f32 * line_height])
        })
        .collect()
}
