//! The cast call that a WAD defines, frame by frame.

use redlink_definitions::{
    CastEntry, CastFrame, GameDefinitions, GameMission, SoundEffect,
};

/// Who shows in a WAD's own cast call, and in which frame.
#[derive(Debug)]
pub(super) struct OwnCast {
    game: &'static GameDefinitions,
    mission: GameMission,
    members: &'static [CastEntry],
    member: usize,
    dying: bool,
    frame: usize,
    /// Tics left in the frame; `None` until it first shows.
    tics: Option<u32>,
    /// Whether the call ends once the last member has died.
    ends: bool,
}

/// What a tic brought.
pub(super) struct CastTic {
    pub(super) changed: bool,
    pub(super) sound: Option<SoundEffect>,
    pub(super) over: bool,
}

impl OwnCast {
    pub(super) const fn new(
        game: &'static GameDefinitions,
        mission: GameMission,
        members: &'static [CastEntry],
        ends: bool,
    ) -> Self {
        Self {
            game,
            mission,
            members,
            member: 0,
            dying: false,
            frame: 0,
            tics: None,
            ends,
        }
    }

    /// The name of the member shown. A name that no patch gives a text shows
    /// as it is.
    pub(super) fn name(&self) -> &'static str {
        self.entry().map_or("", |entry| {
            self.game.string(self.mission, &entry.name).unwrap_or(&entry.name)
        })
    }

    pub(super) fn frame(&self) -> Option<&'static CastFrame> {
        self.frames().get(self.frame)
    }

    /// Runs one tic. A press kills the member shown, unless it is dying.
    pub(super) fn tic(&mut self, press: bool) -> CastTic {
        let mut sound = None;
        let mut changed = false;
        match self.tics {
            None => sound = self.enter(self.member),
            Some(_) if press && !self.dying => {
                (self.dying, self.frame) = (true, 0);
                changed = true;
            }
            Some(tics) if tics > 1 => self.tics = Some(tics - 1),
            Some(_) => {
                self.frame += 1;
                changed = true;
            }
        }
        if changed && self.frame >= self.frames().len() {
            if !self.dying {
                self.frame = 0;
            } else if self.ends && self.member + 1 == self.members.len() {
                // What showed last stays until the next map does.
                self.frame = self.frame.saturating_sub(1);
                self.dying = !self.frames().is_empty();
                return CastTic { changed: false, sound, over: true };
            } else {
                sound = self.enter((self.member + 1) % self.members.len());
            }
        }
        if (changed || self.tics.is_none())
            && let Some(frame) = self.frame()
        {
            self.tics = Some(frame.tics);
            sound = sound.or_else(|| self.game.sound(frame.sound?));
        }
        CastTic { changed, sound, over: false }
    }

    /// Lets a member walk on, and returns what it says to that.
    fn enter(&mut self, member: usize) -> Option<SoundEffect> {
        (self.member, self.dying, self.frame) = (member, false, 0);
        self.game.sound(self.entry()?.alert_sound?)
    }

    fn entry(&self) -> Option<&'static CastEntry> {
        self.members.get(self.member)
    }

    fn frames(&self) -> &'static [CastFrame] {
        self.entry().map_or(&[], |entry| {
            if self.dying { &entry.death } else { &entry.alive }
        })
    }
}
