// Plenty Software (Plenty Core 0.34.7): a node's box trimmed to the scrollers it's in.
//
// Slint gives every node its whole box, even a row scrolled out of a menu's or a dialog's list: sideways, the sound
// chooser's fourth choice ("Wired headset") was told to TalkBack and the screens walk as on screen, over the dialog's
// Cancel row, so a tap there did nothing (Screens 51788736902). Plenty Core marks such a scroller with the
// accessible-id `plenty-clip` (its box is what shows of the list); a node inside one is given only the part of its
// box inside every such scroller, and when none of it shows it isn't visible to the user. Plain numbers only, so
// Plenty Core's Check tests it on its own (`rustc --test`).

/// A box on the screen: left, top, right, bottom, in pixels.
pub(crate) type Edges = (f64, f64, f64, f64);

/// The part of `bounds` inside every box in `clips`, or `None` when nothing of it shows.
pub(crate) fn clipped(bounds: Edges, clips: &[Edges]) -> Option<Edges> {
    let mut b = bounds;
    for c in clips {
        b = (b.0.max(c.0), b.1.max(c.1), b.2.min(c.2), b.3.min(c.3));
    }
    if b.0 < b.2 && b.1 < b.3 { Some(b) } else { None }
}

#[cfg(test)]
mod tests {
    use super::clipped;

    #[test]
    fn a_row_in_sight_keeps_its_whole_box() {
        let list = (0.0, 100.0, 600.0, 700.0);
        assert_eq!(clipped((10.0, 200.0, 590.0, 300.0), &[list]), Some((10.0, 200.0, 590.0, 300.0)));
    }

    #[test]
    fn a_row_partly_scrolled_out_is_trimmed() {
        // the sound chooser sideways: the list shows down to 723, the row runs 650 to 870
        let list = (659.0, 282.0, 1260.0, 723.0);
        assert_eq!(clipped((659.0, 650.0, 1260.0, 870.0), &[list]), Some((659.0, 650.0, 1260.0, 723.0)));
    }

    #[test]
    fn a_row_scrolled_right_out_is_not_shown() {
        // Wired headset, 723 to 870, below a list that shows down to 723
        let list = (659.0, 282.0, 1260.0, 723.0);
        assert_eq!(clipped((659.0, 723.0, 1260.0, 870.0), &[list]), None);
    }

    #[test]
    fn every_scroller_it_is_in_trims_it() {
        let page = (0.0, 0.0, 600.0, 1000.0);
        let card = (100.0, 300.0, 500.0, 500.0);
        assert_eq!(clipped((50.0, 250.0, 550.0, 400.0), &[page, card]), Some((100.0, 300.0, 500.0, 400.0)));
        assert_eq!(clipped((50.0, 600.0, 550.0, 700.0), &[page, card]), None);
    }

    #[test]
    fn no_scroller_leaves_the_box_as_it_is() {
        assert_eq!(clipped((1.0, 2.0, 3.0, 4.0), &[]), Some((1.0, 2.0, 3.0, 4.0)));
    }
}
