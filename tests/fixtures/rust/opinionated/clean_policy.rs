/// # Safety
/// `p` must point at one readable byte.
pub unsafe fn first(p: *const u8) -> u8 {
    // SAFETY: the caller promised that p points at one readable byte.
    unsafe { *p }
}
