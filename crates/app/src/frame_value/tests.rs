use super::FrameValue;

#[test]
fn an_unchanged_frame_needs_no_upload() {
    let mut value = FrameValue::new(vec![1, 2]);
    value.next().extend([1, 2]);
    assert_eq!(value.changed(), None);
    assert_eq!(value.uploaded, [1, 2]);
}

#[test]
fn a_changed_frame_replaces_the_uploaded_value() {
    let mut value = FrameValue::new(vec![1, 2]);
    value.next().extend([3]);
    assert_eq!(value.changed(), Some([3].as_slice()));
    assert_eq!(value.uploaded, [3]);
    // The next frame starts empty, not with the replaced value.
    assert!(value.next().is_empty());
}

#[test]
fn an_empty_frame_is_a_value_unless_it_means_none() {
    let mut value = FrameValue::new(vec![1]);
    assert_eq!(value.changed_nonempty(), None);
    assert_eq!(value.uploaded, [1]);
    assert_eq!(value.changed(), Some([].as_slice()));
    assert!(value.uploaded.is_empty());
}

#[test]
fn an_unfinished_frame_is_discarded_by_the_next_change() {
    let mut value = FrameValue::new(vec![1]);
    value.next().push(2);
    assert_eq!(value.changed_nonempty(), Some([2].as_slice()));
    value.next().push(2);
    assert_eq!(value.changed_nonempty(), None);
    // The unchanged frame was cleared, so this frame holds only its own.
    value.next().push(4);
    assert_eq!(value.changed(), Some([4].as_slice()));
}
