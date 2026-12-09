use super::{PAIN_FLASH_STEP, pain_flash};

#[test]
fn the_pain_flash_steps_through_eight_red_palettes() {
    let strength = |count| pain_flash(count).map(|flash| flash.strength);
    assert_eq!(strength(0), None);
    assert_eq!(strength(1), Some(PAIN_FLASH_STEP));
    assert_eq!(strength(8), Some(PAIN_FLASH_STEP));
    assert_eq!(strength(9), Some(2.0 * PAIN_FLASH_STEP));
    assert_eq!(strength(100), Some(8.0 * PAIN_FLASH_STEP));
}
