//! The Flatpak runs Lumeton in a sandbox. The trash, the password prompt and real-time priority
//! take another way there, so those places ask here.

use std::path::Path;

/// Every Flatpak sandbox has this file.
pub fn is_inside() -> bool {
    Path::new("/.flatpak-info").exists()
}
