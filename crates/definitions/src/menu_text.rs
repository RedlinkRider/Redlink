//! Source-authored Doom prompts and independent labels for missing menu art.
//!
//! Prompt wording follows id Software's released Doom source, in
//! `linuxdoom-1.10/d_englsh.h`.
//! Source: <https://github.com/id-Software/DOOM/blob/master/linuxdoom-1.10/d_englsh.h>.

pub const MAIN_ITEM_LABELS: [&str; 6] =
    ["Start Game", "Settings", "Load Game", "Save Game", "Help", "Exit"];

pub const NIGHTMARE_MESSAGE: &str = "ARE YOU SURE? THIS SKILL LEVEL\nISN'T EVEN REMOTELY FAIR.\n\nPRESS Y OR N.";
pub const SHAREWARE_EPISODE_MESSAGE: &str = "THIS IS THE SHAREWARE VERSION OF DOOM.\n\nYOU NEED TO ORDER THE ENTIRE TRILOGY.\n\nPRESS A KEY.";
pub const UNAVAILABLE_EPISODE_MESSAGE: &str =
    "That episode is not available in this game. Press any key.";

pub const fn unavailable_episode_message(shareware: bool) -> &'static str {
    if shareware {
        SHAREWARE_EPISODE_MESSAGE
    } else {
        UNAVAILABLE_EPISODE_MESSAGE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episode_notice_uses_shareware_copy_only_for_shareware() {
        assert_eq!(
            unavailable_episode_message(true),
            SHAREWARE_EPISODE_MESSAGE
        );
        assert_eq!(
            unavailable_episode_message(false),
            UNAVAILABLE_EPISODE_MESSAGE
        );
    }
}
