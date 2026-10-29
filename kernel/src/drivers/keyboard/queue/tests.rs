use super::*;

#[test_case]
fn the_queue_is_fifo() {
    let queue = KeyQueue::new();
    for c in ['a', 'b', 'c'] {
        assert!(queue.push(Key::Char(c)));
    }
    assert_eq!(queue.pop(), Some(Key::Char('a')));
    assert_eq!(queue.pop(), Some(Key::Char('b')));
    assert_eq!(queue.pop(), Some(Key::Char('c')));
}

#[test_case]
fn an_empty_queue_pops_none() {
    let queue = KeyQueue::new();
    assert_eq!(queue.pop(), None);
    queue.push(Key::Enter);
    queue.pop();
    assert_eq!(queue.pop(), None);
}

#[test_case]
fn a_full_queue_drops_the_new_key() {
    let queue = KeyQueue::new();
    for n in 0..QUEUE_SIZE as u8 {
        assert!(queue.push(Key::Function(n)));
    }
    assert!(!queue.push(Key::Enter));
    for n in 0..QUEUE_SIZE as u8 {
        assert_eq!(queue.pop(), Some(Key::Function(n)));
    }
    assert_eq!(queue.pop(), None);
}

#[test_case]
fn the_queue_wraps_around_its_slots() {
    let queue = KeyQueue::new();
    // Three keys in flight while 40 go through, so both indexes pass the end several times.
    for n in 0..3 {
        queue.push(Key::Function(n));
    }
    for n in 3..43 {
        assert!(queue.push(Key::Function(n)));
        assert_eq!(queue.pop(), Some(Key::Function(n - 3)));
    }
    for n in 40..43 {
        assert_eq!(queue.pop(), Some(Key::Function(n)));
    }
    assert_eq!(queue.pop(), None);
}
