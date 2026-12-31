//! Everything in BlitzFlow that does not touch the operating system, so it can be tested anywhere.
pub mod asr;
pub mod cli;
pub mod cloud;
pub mod dock;
pub mod hotkey;
pub mod i18n;
pub mod llm;
pub mod meeting;
pub mod sound;
pub mod store;
pub mod text;
pub mod packs;
pub mod update;
pub mod wav;
pub use i18n::tr;
