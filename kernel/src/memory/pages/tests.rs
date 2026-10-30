use super::*;
use crate::arch::x86::paging::USER_SPACE;
use crate::memory::stats;

#[test_case]
fn alloc_page_and_free_page_give_the_frame_back() {
    let page = Page::at(VirtAddr(0xD100_0000)).unwrap();
    alloc_page(page, WRITABLE).unwrap(); // takes its Page Table too, kept afterwards
    free_page(page).unwrap();
    let before = stats();
    let frame = alloc_page(page, WRITABLE).unwrap();
    assert_eq!(stats().used, before.used + 1);
    assert_eq!(
        translate(page.start()).map(|(phys, _)| phys),
        Some(frame.start())
    );
    assert_eq!(free_page(page), Ok(()));
    assert_eq!(stats(), before);
    assert_eq!(free_page(page), Err(MapError::NotMapped));
}

#[test_case]
fn user_pages_are_user_and_kernel_pages_are_not() {
    let user = Page::at(VirtAddr(USER_SPACE.start)).unwrap();
    alloc_page(user, USER | WRITABLE).unwrap();
    assert_ne!(translate(user.start()).unwrap().1 & USER, 0);
    free_page(user).unwrap();
    let before = stats();
    assert_eq!(alloc_page(user, WRITABLE), Err(MapError::WrongSpace));
    assert_eq!(stats(), before); // the Frame went back
    assert_eq!(
        Page::at(VirtAddr(USER_SPACE.start + 4)),
        Err(MapError::Unaligned)
    );
}

#[test_case]
fn map_refuses_a_frame_the_manager_did_not_hand_out() {
    let page = Page::at(VirtAddr(0xD100_1000)).unwrap();
    let image = crate::arch::x86::kernel_image().start;
    for addr in [0xB_8000, image] {
        let frame = Frame::at(PhysAddr(addr)).unwrap();
        assert_eq!(
            map(page, frame, WRITABLE),
            Err(MapError::Reserved),
            "{addr:#x}"
        );
    }
}
