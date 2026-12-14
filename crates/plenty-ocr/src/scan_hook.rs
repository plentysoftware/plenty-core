//! The scanner's Reader hook (`plenty_ui::scan::Reader`): after Keep this receipt, each finished page is read in
//! rows (receipts), pages one after another.

use plenty_ui::picture::Picture;

use crate::{Layout, TextReader};

/// The text reader as the scanner's [`plenty_ui::scan::Reader`].
#[derive(Debug)]
pub struct ScanReader(pub TextReader);

impl plenty_ui::scan::Reader for ScanReader {
    fn read(&self, pages: &[Picture]) -> Option<String> {
        let text: Vec<String> = pages
            .iter()
            .filter_map(|p| {
                self.0
                    .read_rgba(&p.to_rgba(), p.width, p.height, Layout::Rows)
                    .ok()
            })
            .filter(|t| !t.trim().is_empty())
            .collect();
        (!text.is_empty()).then(|| text.join("\n"))
    }
}
