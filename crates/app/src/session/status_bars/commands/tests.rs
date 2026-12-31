use super::*;

fn lines(history: &CommandHistory) -> Vec<String> {
    history.lines().collect()
}

const RUN: TicCommand = TicCommand {
    forward_move: 50,
    side_move: -40,
    turn: 0,
    attack: false,
    use_action: false,
};

#[test]
fn equal_commands_share_a_line_and_the_newest_comes_first() {
    let mut history = CommandHistory::default();
    let still = TicCommand::default();
    history.add(&[still, RUN, RUN]);
    history.add(&[RUN, still]);
    history.choose_slot(3);
    let all = TicCommand {
        forward_move: -25,
        side_move: 24,
        turn: -1280,
        attack: true,
        use_action: true,
    };
    history.add(&[all, still, TicCommand { turn: 640, ..still }]);
    assert_eq!(
        lines(&history),
        ["TL640", "MB25 SR24 TR1280 A U C3", "MF50 SL40 X3"]
    );
    history.clear();
    assert!(lines(&history).is_empty());
}

#[test]
fn old_commands_leave() {
    let mut history = CommandHistory::default();
    for turn in 1..=12 {
        history.add(&[TicCommand { turn, ..TicCommand::default() }]);
    }
    let lines = lines(&history);
    assert_eq!(lines.len(), LINES);
    assert_eq!((&*lines[0], &*lines[9]), ("TL12", "TL3"));
}
