use super::*;

use super::super::fake::{BOTTOM, fake_stack};

#[test_case]
fn the_copy_holds_the_words_between_esp_and_the_top() {
    let (top, copy) = fake_stack(256);
    let mut saved = Saved::empty();
    saved.record(top - 0x30, top - 0x10, (BOTTOM, top), copy);
    assert_eq!((saved.esp(), saved.ebp()), (top - 0x30, top - 0x10));
    assert_eq!(saved.bounds(), (BOTTOM, top));
    assert_eq!(saved.start(), top - 0x30);
    assert_eq!(saved.skipped, 0);
    let expected: [u32; 12] = core::array::from_fn(|i| (top - 0x30 + i * 4) as u32);
    assert_eq!(saved.words(), expected);
    assert_eq!(saved.word_at(top - 4), Some((top - 4) as u32));
    assert_eq!(saved.word_at(top), None);
    assert_eq!(saved.word_at(top - 0x34), None);
    assert_eq!(saved.word_at(top - 0x2e), None);
}

#[test_case]
fn an_unaligned_esp_starts_the_copy_on_its_row() {
    let (top, copy) = fake_stack(256);
    let mut saved = Saved::empty();
    saved.record(top - 0x2c, top - 0x10, (BOTTOM, top), copy);
    assert_eq!(saved.esp(), top - 0x2c);
    assert_eq!(saved.start(), top - 0x30);
    assert_eq!(saved.words().len(), 12);
}

#[test_case]
fn a_stack_bigger_than_the_buffer_is_cut_and_the_rest_counted() {
    let (top, copy) = fake_stack(SAVED_WORDS + 40);
    let mut saved = Saved::empty();
    saved.record(BOTTOM, top - 8, (BOTTOM, top), copy);
    assert_eq!(saved.words().len(), SAVED_WORDS);
    assert_eq!(saved.skipped, 40);
    assert_eq!(
        saved.words()[SAVED_WORDS - 1],
        (BOTTOM + (SAVED_WORDS - 1) * 4) as u32
    );
    assert_eq!(saved.word_at(BOTTOM + SAVED_WORDS * 4), None);
}

#[test_case]
fn a_second_record_replaces_the_first() {
    let (top, copy) = fake_stack(256);
    let mut saved = Saved::empty();
    saved.record(top - 0x40, top - 8, (BOTTOM, top), &copy);
    saved.record(top - 0x10, top - 8, (BOTTOM, top), &copy);
    assert_eq!(saved.words().len(), 4);
    assert_eq!(saved.esp(), top - 0x10);
}

#[test_case]
fn save_copies_the_live_stack_and_keeps_it() {
    save();
    with_saved(|saved| {
        let (bottom, top) = x86::stack_bounds();
        assert_eq!(saved.magic, MAGIC);
        assert_eq!(saved.bounds(), (bottom, top));
        assert!(saved.start() <= saved.esp());
        assert!(saved.esp() < saved.ebp() && saved.ebp() < top);
        assert_eq!(
            saved.words().len() + saved.skipped as usize,
            (top - saved.start()) / 4
        );
        // The copy and the live stack agree on a frame's return address.
        let caller = saved.word_at(saved.ebp()).unwrap() as usize;
        assert!(saved.ebp() < caller && caller < top);
        let ret = saved.word_at(caller + 4).unwrap();
        assert_eq!(Some(ret), x86::stack_word(caller + 4));
    });
}
