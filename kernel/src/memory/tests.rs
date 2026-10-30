use super::*;

#[test_case]
fn the_kernel_and_the_loaders_memory_are_never_handed_out() {
    let map = memory_map();
    let image = x86::kernel_image();
    for addr in [
        0,
        0x800 & !0xFFF,
        0xB_8000,
        image.start,
        image.end - 1,
        map.info.start,
        map.buffer.start,
    ] {
        let frame = Frame(addr & !(FRAME_SIZE - 1));
        assert_eq!(
            alloc_frame_at(frame.start()),
            Err(FrameError::Reserved),
            "{addr:#x}"
        );
        assert_eq!(free_frame(frame), Err(FrameError::Reserved), "{addr:#x}");
    }
    let before = stats();
    let mut taken = [Frame(0); 16];
    for slot in &mut taken {
        *slot = alloc_frame().unwrap();
        let addr = slot.start().0;
        assert!(addr >= LOW_MEMORY && !image.contains(&addr), "{addr:#x}");
    }
    assert_eq!(stats().used, before.used + 16);
    for frame in taken {
        free_frame(frame).unwrap();
    }
    assert_eq!(stats(), before);
}

#[test_case]
fn stats_match_the_ram_qemu_gives() {
    // tools/qemu-runner.sh keeps QEMU's default 128 MiB.
    let Stats { total, used, free } = stats();
    let mib = total / (0x10_0000 / FRAME_SIZE);
    assert!((120..128).contains(&mib), "{mib} MiB");
    assert_eq!(used + free, total);
}
