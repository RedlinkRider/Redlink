//! The finale after an episode or map group. Source: `f_finale.c`.

mod cast;

use redlink_definitions::{
    Ending, GameDefinitions, GameMission, MapNamingScheme, Setting, finale_text,
};

use crate::MapExitRoute;

pub use cast::CastCall;

/// Tics per typed character, and how long Doom's text stands once typed.
/// Source: `TEXTSPEED`, `TEXTWAIT`.
const TEXT_TICS: u32 = 3;
const TEXT_WAIT_TICS: u32 = 250;
/// Tics before the first character is typed. Source: `F_TextWrite`.
const TEXT_DELAY_TICS: u32 = 10;
/// Tics before a press ends Doom II's text. Source: `F_Ticker`.
const PRESS_DELAY_TICS: u32 = 50;

/// Bunny scroll tic at which "THE END" starts spelling out, one letter
/// every [`END_LETTER_TICS`], each with a pistol shot after the first.
/// Source: `F_BunnyScroll`.
const END_SPELL_TICS: u32 = 1180;
const END_LETTER_TICS: u32 = 5;
/// The last of the "THE END" pictures, `END6`.
const END_LAST_LETTER: u32 = 6;

/// The map whose finale goes on to the cast call. Source: `F_Ticker`.
pub const CAST_MAP: &str = "MAP30";

/// Runs a finale's text and what follows it.
pub struct Finale {
    text: &'static str,
    stage: Stage,
    stage_tics: u32,
    /// What the text gives way to; `None` when the next map loads.
    after_text: Option<Stage>,
    /// Whether a press ends the text, as in Doom II; Doom's ends by itself.
    text_ends_on_press: bool,
    over: bool,
}

enum Stage {
    Text,
    Art,
    BunnyScroll,
    Cast(CastCall),
    TheEnd,
}

/// The finale page to show.
#[derive(Debug)]
pub enum FinalePage<'a> {
    /// The finale text typed so far.
    Text(&'a str),
    /// The picture at the end of the game or of an episode.
    Art,
    /// The bunny scroll, after running for this many tics.
    BunnyScroll(u32),
    /// The cast call page, including its current member and sprite state.
    Cast(&'a CastCall),
    /// The end of a game whose next map is missing.
    TheEnd,
}

impl Finale {
    pub(crate) fn new(
        game: &'static GameDefinitions,
        map: &str,
        naming_scheme: MapNamingScheme,
        mission: GameMission,
        route: &MapExitRoute,
    ) -> Self {
        let after_text = match route.ending {
            None => route.destination.is_none().then_some(Stage::TheEnd),
            Some(Ending::Bunny) => Some(Stage::BunnyScroll),
            Some(Ending::CastCall) => Some(
                CastCall::new(game, mission).map_or(Stage::TheEnd, Stage::Cast),
            ),
            Some(_) => Some(Stage::Art),
        };
        let entry = game.map_entry(map);
        let text = match entry
            .and_then(|entry| entry.story_after(route.secret_exit))
        {
            Some(Setting::Given(text)) => Some(text),
            Some(Setting::Cleared) => None,
            None => {
                let text = finale_text(map, mission)
                    .filter(|_| route.has_classic_story(map))
                    .and_then(|text| game.string(mission, &text.text));
                // Without an entry even an empty page stands its time.
                text.or(entry.is_none().then_some(""))
            }
        };
        let (stage, after_text) = if text.is_some() {
            (Stage::Text, after_text)
        } else {
            (after_text.unwrap_or(Stage::TheEnd), None)
        };
        let text = text.unwrap_or_default();
        Self {
            text,
            stage,
            stage_tics: 0,
            after_text,
            text_ends_on_press: naming_scheme == MapNamingScheme::Numbered,
            over: false,
        }
    }

    /// Whether the finale gives way to the next map.
    pub(crate) const fn over(&self) -> bool {
        self.over
    }

    pub(crate) fn page(&self) -> FinalePage<'_> {
        match &self.stage {
            Stage::Text => FinalePage::Text(self.typed_text()),
            Stage::Art => FinalePage::Art,
            Stage::BunnyScroll => FinalePage::BunnyScroll(self.stage_tics),
            Stage::Cast(cast) => FinalePage::Cast(cast),
            Stage::TheEnd => FinalePage::TheEnd,
        }
    }

    /// The whole story, of which the page shows what is typed.
    pub(crate) const fn text(&self) -> &'static str {
        self.text
    }

    /// Runs one tic and returns whether the page changed. Source:
    /// `F_Ticker`.
    pub(crate) fn tic(
        &mut self,
        button: bool,
    ) -> (bool, Option<redlink_definitions::SoundEffect>) {
        self.stage_tics += 1;
        if matches!(self.stage, Stage::Text) && self.text_ends(button) {
            return (self.leave_text(), None);
        }
        match &mut self.stage {
            Stage::Text => (true, None),
            Stage::BunnyScroll => (true, self.end_letter_shot()),
            Stage::Cast(cast) => {
                let death = button.then(|| cast.kill()).flatten();
                let (changed, sound) = cast.tic();
                (changed || death.is_some(), death.or(sound))
            }
            Stage::Art | Stage::TheEnd => (false, None),
        }
    }

    /// The pistol shot of each "THE END" letter after the first, as the
    /// bunny scroll spells it out. Source: `F_BunnyScroll`.
    fn end_letter_shot(&self) -> Option<redlink_definitions::SoundEffect> {
        let since = self.stage_tics.checked_sub(END_SPELL_TICS)?;
        let letter = since / END_LETTER_TICS;
        (since % END_LETTER_TICS == 0
            && (1..=END_LAST_LETTER).contains(&letter))
        .then_some(redlink_definitions::SoundEffect::Pistol)
    }

    fn leave_text(&mut self) -> bool {
        let Some(stage) = self.after_text.take() else {
            self.over = true;
            return false;
        };
        self.stage = stage;
        self.stage_tics = 0;
        true
    }

    fn text_ends(&self, button: bool) -> bool {
        if self.text_ends_on_press {
            return button && self.stage_tics >= PRESS_DELAY_TICS;
        }
        self.stage_tics > self.text.len() as u32 * TEXT_TICS + TEXT_WAIT_TICS
    }

    fn typed_text(&self) -> &'static str {
        let typed = self.stage_tics.saturating_sub(TEXT_DELAY_TICS) / TEXT_TICS;
        self.text
            .char_indices()
            .nth(typed as usize)
            .and_then(|(end, _)| self.text.get(..end))
            .unwrap_or(self.text)
    }
}

#[cfg(test)]
mod tests;
