//! What touching a thing gives, where a patch says so.

use super::SoundId;

/// What picking up a thing gives by ID24's fields. A thing without any of them
/// but the message goes by its sprite, as in the original.
///
/// ```
/// use redlink_definitions::GameDefinitions;
///
/// let game = GameDefinitions::with_id24();
/// let fuel = game.map_thing(0x9032).ok_or("no fuel")?.pickup;
/// assert!(fuel.replaces_sprite());
/// assert_eq!(fuel.message, Some("ID24_GOTFUELCAN"));
/// let clip = game.map_thing(2007).ok_or("no clip")?.pickup;
/// assert!(!clip.replaces_sprite());
/// # Ok::<(), &'static str>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ItemPickup {
    /// The number of the ammunition. Source: `Pickup ammo type`.
    pub ammo: Option<u32>,
    /// How much of it, as [bits](Self::DROPPED). Source: `Pickup ammo
    /// category`.
    pub ammo_category: Option<u32>,
    /// The number of the weapon. Source: `Pickup weapon type`.
    pub weapon: Option<u32>,
    /// The item, by the numbers of the ID24 specification; 0 gives only the
    /// message. Source: `Pickup item type`.
    pub item: Option<u32>,
    /// Added to the flash of the screen. Source: `Pickup bonus count`.
    pub flash: i32,
    /// Played instead of the usual sound; 0 is that one. Source: `Pickup
    /// sound`.
    pub sound: SoundId,
    /// The source name of the string shown. Source: `Pickup message`.
    pub message: Option<&'static str>,
}

impl ItemPickup {
    /// The bit of [`Self::ammo_category`] for as little as a dropped item
    /// gives.
    pub const DROPPED: u32 = 0x4;

    /// Whether the fields say what the thing gives, so that its sprite does
    /// not. See the [example](Self).
    #[must_use]
    pub const fn replaces_sprite(&self) -> bool {
        self.ammo.is_some()
            || self.ammo_category.is_some()
            || self.weapon.is_some()
            || self.item.is_some()
    }
}

impl Default for ItemPickup {
    fn default() -> Self {
        Self {
            ammo: None,
            ammo_category: None,
            weapon: None,
            item: None,
            flash: 6,
            sound: SoundId(0),
            message: None,
        }
    }
}
