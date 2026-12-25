// Copyright 2025 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Plenty Software (Plenty Core 0.34.7): AccessKit's own filter, plus a page that
// still shows under a menu or a dialog leaving the tree. Plenty Core's window
// gives the app's screens, the choose page, the join page and the menu an
// accessible-id: "plenty-covered" while something is over them (left out, with
// all that's inside), or "plenty-screens" (left out itself, its insides kept,
// so the tree is as it was before the id).

use accesskit_consumer::{FilterResult, NodeRef, common_filter};

/// The id of a part that's covered: it and everything inside it are left out.
pub(crate) const COVERED: &str = "plenty-covered";

/// The id of a part that isn't covered: only the part itself is left out.
pub(crate) const UNCOVERED: &str = "plenty-screens";

/// The id of a scroller whose box is what shows of its list (Plenty Core 0.34.7): left out itself, its insides
/// kept, and each node inside given only the part of its box that shows (`crate::clip`).
pub(crate) const CLIP: &str = "plenty-clip";

pub(crate) fn filter(node: &NodeRef) -> FilterResult {
    if node.author_id() == Some(COVERED) || covered(node) {
        return FilterResult::ExcludeSubtree;
    }
    if node.author_id() == Some(UNCOVERED) || node.author_id() == Some(CLIP) {
        return FilterResult::ExcludeNode;
    }
    common_filter(node)
}

/// Whether the node is inside a covered part.
fn covered(node: &NodeRef) -> bool {
    let mut at = node.parent();
    while let Some(n) = at {
        if n.author_id() == Some(COVERED) {
            return true;
        }
        at = n.parent();
    }
    false
}
