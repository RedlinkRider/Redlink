//! Player-placed automap marks.
//!
//! Classic Doom keeps ten marks. Each new mark takes the next slot in turn,
//! overwriting the oldest once all are used, and is drawn as the digit of
//! its slot. Marks are cleared when a level starts.

use crate::level::MapPoint;

/// Number of classic mark slots.
pub const AUTOMAP_MARK_SLOTS: usize = 10;

/// Tracked player marks placed at map coordinates.
///
/// ```
/// use redlink_engine::{AutomapMarks, MapPoint};
///
/// let mut marks = AutomapMarks::default();
/// let door = MapPoint { x: 128.0, y: 0.0 };
/// assert_eq!(marks.add(door), 0);
/// assert!(marks.iter().eq([(0, door)]));
/// marks.clear();
/// assert_eq!(marks.iter().count(), 0);
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AutomapMarks {
    slots: [Option<MapPoint>; AUTOMAP_MARK_SLOTS],
    next: usize,
}

impl AutomapMarks {
    /// Marks `point` in the next slot and returns that slot.
    /// See the [example](Self).
    pub fn add(&mut self, point: MapPoint) -> usize {
        let slot = self.next;
        if let Some(entry) = self.slots.get_mut(slot) {
            *entry = Some(point);
        }
        self.next = (slot + 1) % AUTOMAP_MARK_SLOTS;
        slot
    }

    /// Removes every mark; the next mark uses slot 0 again.
    /// See the [example](Self).
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Set marks with their slot numbers, in slot order.
    /// See the [example](Self).
    pub fn iter(&self) -> impl Iterator<Item = (usize, MapPoint)> + '_ {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(slot, point)| Some((slot, (*point)?)))
    }
}
