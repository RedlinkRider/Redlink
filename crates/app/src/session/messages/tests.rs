use redlink_definitions::GameMessage;

use super::{DURATION_SECONDS, GameMessages, ROWS};

fn shown(messages: &GameMessages) -> Vec<GameMessage> {
    messages.queue.iter().map(|&(message, _)| message).collect()
}

#[test]
fn a_message_too_many_pushes_out_the_oldest() {
    let mut messages = GameMessages::new(Vec::new());
    messages.push(GameMessage::MarksCleared);
    for level in 0..ROWS {
        messages.push(GameMessage::Gamma(level as u8));
    }
    assert_eq!(shown(&messages), [0, 1, 2, 3].map(GameMessage::Gamma));
    assert_eq!(messages.position_below(1), [0.0, 50.0]);
}

#[test]
fn each_message_leaves_when_its_own_time_is_up() {
    let mut messages = GameMessages::new(Vec::new());
    messages.push(GameMessage::Gamma(0));
    messages.advance(1.0);
    messages.push(GameMessage::Gamma(1));
    messages.advance(DURATION_SECONDS - 1.0);
    assert_eq!(shown(&messages), [GameMessage::Gamma(1)]);
}

#[test]
fn repeating_a_message_resets_only_its_own_time() {
    let mut messages = GameMessages::new(Vec::new());
    messages.push(GameMessage::Gamma(1));
    messages.push(GameMessage::MarksCleared);
    messages.advance(DURATION_SECONDS - 1.0);
    messages.push(GameMessage::MarksCleared);
    assert_eq!(
        shown(&messages),
        [GameMessage::Gamma(1), GameMessage::MarksCleared]
    );
    messages.advance(1.0);
    assert_eq!(shown(&messages), [GameMessage::MarksCleared]);
    messages.advance(DURATION_SECONDS - 1.0);
    assert!(messages.queue.is_empty());
}

#[test]
fn repeating_a_message_in_a_full_queue_keeps_it_newest() {
    let mut messages = GameMessages::new(Vec::new());
    for level in 0..ROWS {
        messages.push(GameMessage::Gamma(level as u8));
    }
    messages.push(GameMessage::Gamma(2));
    assert_eq!(shown(&messages), [0, 1, 3, 2].map(GameMessage::Gamma));
}

#[test]
fn messages_turned_off_show_only_what_is_pushed_always() {
    let mut messages = GameMessages::new(Vec::new());
    messages.set_enabled(false);
    messages.push(GameMessage::MarksCleared);
    messages.push_always(GameMessage::MessagesOff);
    assert_eq!(shown(&messages), [GameMessage::MessagesOff]);
}
