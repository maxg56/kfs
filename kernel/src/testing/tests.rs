use core::fmt::{self, Write as _};

use super::*;

#[test_case]
fn a_buffer_keeps_what_fits_and_refuses_the_rest() {
    let mut out = Buffer::<4>::default();
    assert_eq!(out.write_str("kfs"), Ok(()));
    assert_eq!(out.write_str("42"), Err(fmt::Error));
    assert_eq!(out.write_str("!"), Ok(()));
    assert_eq!(out.as_str(), "kfs!");
}
