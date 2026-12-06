//! Renderer inputs rebuilt every frame and uploaded only when they change.

/// The value last uploaded to the renderer, and the one being built for
/// this frame.
///
/// Each frame fills [`next`](Self::next) and then ends with
/// [`changed`](Self::changed) or [`changed_nonempty`](Self::changed_nonempty),
/// which return the new value when it needs uploading. Both reuse the two
/// buffers, so a steady frame allocates nothing.
#[derive(Debug)]
pub(super) struct FrameValue<T> {
    uploaded: Vec<T>,
    next: Vec<T>,
}

impl<T: PartialEq> FrameValue<T> {
    /// Starts from the value already uploaded.
    pub(super) fn new(uploaded: Vec<T>) -> Self {
        let next = Vec::with_capacity(uploaded.len());
        Self { uploaded, next }
    }

    /// This frame's value; empty until the frame fills it.
    pub(super) fn next(&mut self) -> &mut Vec<T> {
        &mut self.next
    }

    /// Ends the frame. Returns this frame's value when it differs from the
    /// one uploaded, which it then replaces.
    pub(super) fn changed(&mut self) -> Option<&[T]> {
        let changed = self.next != self.uploaded;
        if changed {
            std::mem::swap(&mut self.uploaded, &mut self.next);
        }
        self.next.clear();
        changed.then_some(self.uploaded.as_slice())
    }

    /// Like [`changed`](Self::changed), but an empty frame value means the
    /// frame produced none, and the uploaded value is kept.
    pub(super) fn changed_nonempty(&mut self) -> Option<&[T]> {
        if self.next.is_empty() {
            return None;
        }
        self.changed()
    }

    pub(super) fn clear(&mut self) {
        self.uploaded.clear();
        self.next.clear();
    }
}

#[cfg(test)]
mod tests;
