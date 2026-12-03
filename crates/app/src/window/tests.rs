use redlink_render::FrameStatus;

use super::{IDLE_FRAME_DELAY, idle_frame_delay};

#[test]
fn only_frames_that_did_not_present_wait_before_the_next_one() {
    for status in [FrameStatus::Suspended, FrameStatus::Unavailable] {
        assert_eq!(idle_frame_delay(status), Some(IDLE_FRAME_DELAY));
    }
    for status in
        [FrameStatus::Presented, FrameStatus::Reconfigured, FrameStatus::Lost]
    {
        assert_eq!(idle_frame_delay(status), None);
    }
}
