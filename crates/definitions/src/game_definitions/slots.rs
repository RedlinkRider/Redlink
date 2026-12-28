//! Tables whose rows patches may add under any number.

use std::collections::BTreeMap;

/// Below this, rows are found by their place in a list, which costs least.
const NEAR: usize = 1 << 16;

/// Rows by number. Numbers without a row between others take little room, and
/// those far beyond them none.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Slots<T> {
    near: Vec<Option<T>>,
    far: BTreeMap<usize, T>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self { near: Vec::new(), far: BTreeMap::new() }
    }
}

impl<T> FromIterator<T> for Slots<T> {
    fn from_iter<I: IntoIterator<Item = T>>(rows: I) -> Self {
        let near = rows.into_iter().map(Some).collect();
        Self { near, far: BTreeMap::new() }
    }
}

impl<T> Slots<T> {
    pub(super) fn get(&self, number: usize) -> Option<&T> {
        match self.near.get(number) {
            Some(row) => row.as_ref(),
            None => self.far.get(&number),
        }
    }

    /// Puts `row` under `number` in place of the one there, if any.
    pub(super) fn set(&mut self, number: usize, row: T) {
        if number >= NEAR {
            self.far.insert(number, row);
            return;
        }
        if number >= self.near.len() {
            self.near.resize_with(number + 1, || None);
        }
        if let Some(place) = self.near.get_mut(number) {
            *place = Some(row);
        }
    }

    /// Every row with its number, in order.
    pub(super) fn iter(&self) -> impl Iterator<Item = (usize, &T)> {
        self.near
            .iter()
            .enumerate()
            .filter_map(|(number, row)| Some((number, row.as_ref()?)))
            .chain(self.far.iter().map(|(&number, row)| (number, row)))
    }

    /// The lowest number whose row `wanted` accepts.
    pub(super) fn find(&self, wanted: impl Fn(&T) -> bool) -> Option<usize> {
        self.iter().find(|(_, row)| wanted(row)).map(|(number, _)| number)
    }

    /// Removes every row from `end` on.
    pub(super) fn truncate(&mut self, end: usize) {
        self.near.truncate(end);
        self.far.retain(|&number, _| number < end);
    }
}

#[cfg(test)]
mod tests {
    use super::{NEAR, Slots};

    #[test]
    fn rows_keep_their_numbers_near_and_far() {
        let mut slots: Slots<_> = ["a", "b"].into_iter().collect();
        for (number, row) in [(1, "c"), (5, "d"), (NEAR * 9, "e")] {
            slots.set(number, row);
        }
        let rows: Vec<_> = slots.iter().map(|(it, row)| (it, *row)).collect();
        assert_eq!(rows, [(0, "a"), (1, "c"), (5, "d"), (NEAR * 9, "e")]);
        assert_eq!((slots.get(3), slots.get(NEAR)), (None, None));
        assert_eq!(slots.find(|row| *row == "e"), Some(NEAR * 9));
        slots.truncate(5);
        assert_eq!(slots.iter().count(), 2);
    }
}
