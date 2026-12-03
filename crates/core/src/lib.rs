//! CTFDeck core: everything that is not user interface.

pub mod assistant;
pub mod cache;
pub mod danger;
pub mod deck;
pub mod flags;
pub mod hostfw;
pub mod kits;
pub mod listeners;
pub mod llm;
pub mod memory;
pub mod netguard;
pub mod offline;
pub mod process;
pub mod pty;
pub mod registry;
pub mod runner;
pub mod sandbox;
pub mod scope;
pub mod screen;
pub mod store;
pub mod toolkb;
pub mod urlrole;
pub mod verify;

pub use deck::Deck;
pub use registry::{Registry, Tool};
pub use runner::{Event, Job};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
