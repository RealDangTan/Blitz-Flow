//! What people read is in English or Vietnamese. Both texts stand side by side where they are used, so neither is forgotten.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static VI: AtomicBool = AtomicBool::new(false);

pub fn vi() -> bool {
    VI.load(Relaxed)
}
/// From now on in Vietnamese, or in English.
pub fn speak(vi: bool) {
    VI.store(vi, Relaxed);
}
pub fn tr(en: &'static str, vi: &'static str) -> &'static str {
    if self::vi() { vi } else { en }
}
/// The same for texts with `{values}` in them.
#[macro_export]
macro_rules! tr {
    ($en:literal, $vi:literal $(, $x:expr)*) => {
        if $crate::i18n::vi() { format!($vi $(, $x)*) } else { format!($en $(, $x)*) }
    };
}
