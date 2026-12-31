//! Reads the text of a `UMAPINFO` lump.

use std::iter::Peekable;

use redlink_definitions::{
    Boss, BossAction, Ending, LumpName, MapEntry, MapEpisode, Permission,
    Setting,
};

use super::{Problem, ProblemKind};
use crate::map_text::{Token, tokens};

/// The entries of one lump, in its own order. Reading never fails: a mistake
/// costs no more than its key and is listed in the problems.
#[derive(Debug, Default)]
pub(crate) struct MapEntries {
    pub(crate) entries: Vec<(LumpName, MapEntry)>,
    pub(super) problems: Vec<Problem>,
}

impl MapEntries {
    pub(crate) fn read(text: &str) -> Self {
        let mut reader = Reader {
            tokens: tokens(text).into_iter().peekable(),
            line: 1,
            found: Self::default(),
        };
        reader.read();
        reader.found
    }
}

struct Reader {
    /// Each with its line.
    tokens: Peekable<std::vec::IntoIter<(usize, Token)>>,
    /// The line of the last token taken.
    line: usize,
    found: MapEntries,
}

impl Reader {
    fn read(&mut self) {
        while let Some(token) = self.next() {
            if token.is_word("map") {
                self.read_map();
                continue;
            }
            self.report(ProblemKind::UnknownText(token.into_text()));
            while self
                .tokens
                .next_if(|(_, token)| !token.is_word("map"))
                .is_some()
            {}
        }
    }

    fn next(&mut self) -> Option<Token> {
        let (line, token) = self.tokens.next()?;
        self.line = line;
        Some(token)
    }

    /// Takes the next token if it is this mark.
    fn take(&mut self, mark: char) -> bool {
        self.tokens.next_if(|(_, it)| *it == Token::Mark(mark)).is_some()
    }

    fn report(&mut self, kind: ProblemKind) {
        self.report_at(self.line, kind);
    }

    fn report_at(&mut self, line: usize, kind: ProblemKind) {
        self.found.problems.push(Problem { line, kind });
    }

    fn read_map(&mut self) {
        let name = self.next().map(Token::into_text).unwrap_or_default();
        let map = LumpName::parse(&name)
            .ok()
            .filter(|_| name.starts_with(|it: char| it.is_ascii_alphabetic()));
        if map.is_none() {
            self.report(ProblemKind::NotAMap(name));
        }
        if !self.take('{') {
            return;
        }
        let entry = self.read_entry(map.unwrap_or_default());
        self.found.entries.extend(map.map(|map| (map, entry)));
    }

    fn read_entry(&mut self, map: LumpName) -> MapEntry {
        let mut entry = MapEntry::default();
        loop {
            // A map in here means that the brace before it is missing.
            let inside = |(_, token): &(_, Token)| !token.is_word("map");
            if !self.tokens.peek().is_some_and(inside) {
                self.report(ProblemKind::Unclosed(map));
                return entry;
            }
            match self.next() {
                None | Some(Token::Mark('}')) => return entry,
                Some(Token::Mark('{')) => self.skip_block(),
                Some(Token::Word(key)) => self.read_key(&mut entry, &key),
                Some(other) => {
                    self.report(ProblemKind::UnknownText(other.into_text()));
                }
            }
        }
    }

    /// Skips to the end of a block that another port may have in an entry.
    fn skip_block(&mut self) {
        let mut depth = 1;
        while depth > 0 {
            match self.next() {
                Some(Token::Mark('{')) => depth += 1,
                Some(Token::Mark('}')) => depth -= 1,
                Some(_) => {}
                None => return,
            }
        }
    }

    fn read_key(&mut self, entry: &mut MapEntry, key: &str) {
        let line = self.line;
        let mut values = Vec::new();
        if self.take('=') {
            loop {
                let is_value =
                    |(_, it): &(_, Token)| !matches!(it, Token::Mark(_));
                values.extend(self.tokens.next_if(is_value).map(|it| it.1));
                if !self.take(',') {
                    break;
                }
            }
        }
        // Another port's own key.
        if key.contains('_') {
            return;
        }
        let result = if values.is_empty() {
            Err(ProblemKind::NoValue(key.to_owned()))
        } else {
            set(entry, key, &values)
        };
        if let Err(kind) = result {
            self.report_at(line, kind);
        }
    }
}

/// Gives the entry what a key says.
fn set(
    entry: &mut MapEntry,
    key: &str,
    values: &[Token],
) -> Result<(), ProblemKind> {
    let needs =
        |expected| ProblemKind::BadValue { key: key.to_owned(), expected };
    let title = || single(values).ok_or(needs("one text"));
    let lump = || lump(values).ok_or(needs("a name of up to 8 letters"));
    let switch = || switch(values).ok_or(needs("`true` or `false`"));
    let story = || story(values).ok_or(needs("texts or `clear`"));
    let permission =
        || permission(values).ok_or(needs("`disallow`, `allow` or `require`"));
    let lacking = |name| match permission()? {
        Permission::Require => Err(ProblemKind::Lacking(name)),
        _ => Ok(()),
    };
    let ending = |ending| {
        Ok(Some(if switch()? {
            Setting::Given(ending)
        } else {
            Setting::Cleared
        }))
    };
    match key.to_ascii_lowercase().as_str() {
        "levelname" => entry.title = Some(title()?),
        "label" => {
            entry.label = Some(match values {
                [word] if word.is_word("clear") => Setting::Cleared,
                _ => Setting::Given(title()?),
            });
        }
        "author" => entry.author = Some(title()?),
        "levelpic" => entry.title_picture = lump()?,
        "next" => entry.next = lump()?,
        "nextsecret" => entry.next_secret = lump()?,
        "skytexture" => entry.sky = lump()?,
        "music" => entry.music = lump()?,
        "exitpic" => entry.exit_picture = lump()?,
        "enterpic" => entry.enter_picture = lump()?,
        "exitanim" => entry.exit_animation = lump()?,
        "enteranim" => entry.enter_animation = lump()?,
        "partime" => {
            let seconds = single(values).and_then(|it| it.parse().ok());
            entry.par_seconds =
                Some(seconds.ok_or(needs("a number of seconds"))?);
        }
        "endgame" => entry.ending = ending(Ending::Classic)?,
        "endpic" => {
            entry.ending =
                lump()?.map(|it| Setting::Given(Ending::Picture(it)));
        }
        "endbunny" => entry.ending = ending(Ending::Bunny)?,
        "endcast" => entry.ending = ending(Ending::CastCall)?,
        "enddemon" => entry.ending = ending(Ending::Demon)?,
        "endfinale" => entry.finale = lump()?,
        "endpalette" => entry.ending_palette = lump()?,
        "nointermission" => entry.no_intermission = Some(switch()?),
        "intertext" => entry.story = Some(story()?),
        "intertextsecret" => entry.secret_story = Some(story()?),
        "interbackdrop" => entry.story_backdrop = lump()?,
        "intermusic" => entry.story_music = lump()?,
        "bossaction" | "bossactionednum" => {
            let clears = matches!(values, [word] if word.is_word("clear"));
            let actions = if clears {
                Vec::new()
            } else {
                let by_number = key.eq_ignore_ascii_case("bossactionednum");
                let action = boss_action(values, by_number)
                    .ok_or(needs("a thing, a line special and a tag"))?;
                let before = entry.boss_actions.take().unwrap_or_default();
                before.into_iter().chain([action]).collect()
            };
            entry.boss_actions = Some(actions);
        }
        "episode" => match episode(values)
            .ok_or(needs("a picture, a name and a key, or `clear`"))?
        {
            Setting::Cleared => {
                entry.clears_episodes = true;
                entry.episodes.clear();
            }
            Setting::Given(episode) => entry.episodes.push(episode),
        },
        "jumping" => {
            entry.jumping = Some(permission()?);
            lacking("jumping")?;
        }
        "crouching" => {
            entry.crouching = Some(permission()?);
            lacking("crouching")?;
        }
        "freeaim" => entry.free_aim = Some(permission()?),
        _ => return Err(ProblemKind::UnknownKey(key.to_owned())),
    }
    Ok(())
}

fn single(values: &[Token]) -> Option<String> {
    let [value] = values else { return None };
    Some(value.clone().into_text())
}

/// The name of a lump, a texture or a map; an empty one says nothing.
fn lump(values: &[Token]) -> Option<Option<LumpName>> {
    let name = LumpName::parse(&single(values)?).ok()?;
    Some((name != LumpName::default()).then_some(name))
}

fn switch(values: &[Token]) -> Option<bool> {
    single(values)?.to_ascii_lowercase().parse().ok()
}

fn permission(values: &[Token]) -> Option<Permission> {
    Some(match single(values)?.to_ascii_lowercase().as_str() {
        "disallow" => Permission::Disallow,
        "allow" => Permission::Allow,
        "require" => Permission::Require,
        _ => return None,
    })
}

/// The lines of a story, each a text of its own.
fn story(values: &[Token]) -> Option<Setting<String>> {
    if matches!(values, [word] if word.is_word("clear")) {
        return Some(Setting::Cleared);
    }
    let lines: Option<Vec<&str>> = values
        .iter()
        .map(|value| match value {
            Token::Text(line) => Some(line.as_str()),
            _ => None,
        })
        .collect();
    Some(Setting::Given(lines?.join("\n")))
}

fn boss_action(values: &[Token], by_number: bool) -> Option<BossAction> {
    let [boss, special, tag] = values else { return None };
    let text = |token: &Token| token.clone().into_text();
    let name = text(boss);
    Some(BossAction {
        boss: if by_number {
            Boss::EditorNumber(name.parse().ok()?)
        } else {
            // ID24 takes DeHackEd's numbers, which count from 1 and are
            // negative for its own things.
            match name.parse::<i64>() {
                Ok(0) => return None,
                Ok(number) => Boss::Thing(
                    u32::try_from(number)
                        .or_else(|_| {
                            i32::try_from(number).map(i32::cast_unsigned)
                        })
                        .ok()?,
                ),
                Err(_) => Boss::from_name(&name)?,
            }
        },
        special: text(special).parse().ok()?,
        tag: text(tag).parse().ok()?,
    })
}

fn episode(values: &[Token]) -> Option<Setting<MapEpisode>> {
    let (picture, name, key) = match values {
        [word] if word.is_word("clear") => return Some(Setting::Cleared),
        [picture, name] => (picture, name, None),
        [picture, name, key] => (picture, name, Some(key)),
        _ => return None,
    };
    Some(Setting::Given(MapEpisode {
        picture: LumpName::parse(&picture.clone().into_text()).ok()?,
        name: name.clone().into_text(),
        key: key.and_then(|key| key.clone().into_text().chars().next()),
    }))
}
