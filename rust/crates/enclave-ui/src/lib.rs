//! Couche interface native Win32 + Direct2D/DirectWrite/WIC + OLE DnD + UI Automation.

pub mod d2d;
pub mod dialog_bar;
pub mod dnd;
pub mod draft;
pub mod events;
pub mod first_run;
pub mod note;
pub mod query_window;
pub mod search_bar;
pub mod session;
pub mod settings_window;
pub mod strings;
pub mod theme;
pub mod tray;
pub mod uia;
pub mod zone_window;

pub use session::run_app;
