//! The list of line indices a spatial query returns.

/// Line indices a query holds without allocating: more than a body-sized
/// box meets in ordinary maps.
const INLINE_LINE_CANDIDATES: usize = 64;

/// Linedef indices found by a spatial query, kept inline up to
/// [`INLINE_LINE_CANDIDATES`] so the common query allocates nothing.
#[derive(Clone)]
pub struct LineCandidates {
    inline: [usize; INLINE_LINE_CANDIDATES],
    len: usize,
    /// Every index once the inline array overflows.
    spilled: Vec<usize>,
}

impl LineCandidates {
    const fn new() -> Self {
        Self {
            inline: [0; INLINE_LINE_CANDIDATES],
            len: 0,
            spilled: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, index: usize) {
        if self.spilled.is_empty() {
            if let Some(slot) = self.inline.get_mut(self.len) {
                *slot = index;
                self.len += 1;
                return;
            }
            self.spilled.extend_from_slice(&self.inline);
        }
        self.spilled.push(index);
    }

    pub(super) fn sort_and_dedup(&mut self) {
        if !self.spilled.is_empty() {
            self.spilled.sort_unstable();
            self.spilled.dedup();
            return;
        }
        let Some(indices) = self.inline.get_mut(..self.len) else { return };
        indices.sort_unstable();
        let mut kept = 0_usize;
        let mut previous = None;
        for read in 0..indices.len() {
            let Some(&index) = indices.get(read) else { break };
            if previous == Some(index) {
                continue;
            }
            previous = Some(index);
            if let Some(slot) = indices.get_mut(kept) {
                *slot = index;
            }
            kept += 1;
        }
        self.len = kept;
    }
}

impl Default for LineCandidates {
    fn default() -> Self {
        Self::new()
    }
}

impl std::ops::Deref for LineCandidates {
    type Target = [usize];

    fn deref(&self) -> &[usize] {
        if self.spilled.is_empty() {
            self.inline.get(..self.len).unwrap_or_default()
        } else {
            &self.spilled
        }
    }
}

impl Extend<usize> for LineCandidates {
    fn extend<I: IntoIterator<Item = usize>>(&mut self, indices: I) {
        for index in indices {
            self.push(index);
        }
    }
}

impl FromIterator<usize> for LineCandidates {
    fn from_iter<I: IntoIterator<Item = usize>>(indices: I) -> Self {
        let mut candidates = Self::new();
        candidates.extend(indices);
        candidates
    }
}

impl IntoIterator for LineCandidates {
    type Item = usize;
    type IntoIter = LineCandidatesIter;

    fn into_iter(self) -> LineCandidatesIter {
        LineCandidatesIter { candidates: self, next: 0 }
    }
}

/// The indices of [`LineCandidates`], in order.
pub struct LineCandidatesIter {
    candidates: LineCandidates,
    next: usize,
}

impl Iterator for LineCandidatesIter {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let index = self.candidates.get(self.next).copied()?;
        self.next += 1;
        Some(index)
    }
}

impl PartialEq for LineCandidates {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl<const N: usize> PartialEq<[usize; N]> for LineCandidates {
    fn eq(&self, other: &[usize; N]) -> bool {
        **self == *other
    }
}

impl std::fmt::Debug for LineCandidates {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_list().entries(self.iter()).finish()
    }
}
