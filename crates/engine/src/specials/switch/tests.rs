use super::*;

fn run(switches: &mut Switches, steps: u32) {
    for _ in 0..steps {
        switches.step(|_| {});
    }
}

#[test]
fn one_shot_switches_stay_pressed() {
    let mut switches = Switches::default();
    switches.press(3, false, SimulationRate::DEFAULT);
    run(&mut switches, 500);
    assert!(switches.is_toggled(3));
    assert!(!switches.is_toggled(4));
}

#[test]
fn repeatable_switches_change_back_after_one_second() {
    for hz in [35.0, 70.0] {
        let rate = SimulationRate::new(hz).unwrap();
        let mut switches = Switches::default();
        switches.press(3, true, rate);
        run(&mut switches, hz as u32 - 1);
        assert!(switches.is_toggled(3));
        run(&mut switches, 1);
        assert!(!switches.is_toggled(3));
    }
}

#[test]
fn pressing_during_the_second_exchanges_again_without_a_new_timer() {
    let rate = SimulationRate::DEFAULT;
    let mut switches = Switches::default();
    switches.press(3, true, rate);
    run(&mut switches, 30);
    switches.press(3, true, rate);
    // The second press shows the released texture at once.
    assert!(!switches.is_toggled(3));
    // The first timer still ends at one second and restores the
    // texture from before the first press; nothing follows it.
    run(&mut switches, 40);
    assert!(!switches.is_toggled(3));
    run(&mut switches, 200);
    assert!(!switches.is_toggled(3));
}
