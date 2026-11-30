//! Shortcut in the menu that opens with a right-click on the desktop's applications button
//! (the Linux counterpart of the Windows Start button's Win+X menu).

use std::path::Path;

/// Adds "Computer Management" to the applications button's right-click menu, where the
/// desktop has one we know how to change. Does nothing elsewhere.
pub fn add_shortcut(_desktop_file: &Path) {}

/// Removes what `add_shortcut` added.
pub fn remove_shortcut() {}
