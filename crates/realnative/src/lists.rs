//! Lazy lists, grids and sections: `list`, `section_list`, `each`.

use crate::*;

/// Every item at once, inside the enclosing stack: for short lists that are part of a page (inside
/// a `scroll(..)`, where a lazy `list` cannot be). Rows need an `id` like `list` rows.
pub fn each<T, F: Fn(&T) -> View>(items: &[T], row: F) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// Lazily built list: one row view per item, keyed by the item's `id` field.
/// Rows read their item: `list(&vm.sets, |set| text(&set.name))`. Fills the height it is offered
/// (give it `.flex(1.0)` in a `vstack!`).
pub fn list<T, F: Fn(&T) -> View>(items: &[T], row: F) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// A lazily built list in sections: each section has a header (sticky by default) and its rows.
/// `section_list(&vm.groups, |g| &g.items, |g| text(&g.title), |item| text(&item.name))`: the
/// sections and their rows are records with an `id` (row ids need to be unique within a section).
pub fn section_list<S, T, R: Fn(&S) -> &Vec<T>, H: Fn(&S) -> View, F: Fn(&T) -> View>(
    sections: &[S],
    rows: R,
    header: H,
    row: F,
) -> View {
    unreachable!("RealNative UI code is never executed")
}

impl View {
    /// List header, scrolls with the rows.
    pub fn header(self, view: View) -> View {
        self
    }

    /// List footer.
    pub fn footer(self, view: View) -> View {
        self
    }

    /// Shown instead of the rows when the list is empty; header and
    /// footer stay.
    pub fn empty(self, view: View) -> View {
        self
    }

    /// Between rows, not before the first or after the last.
    pub fn separator(self, view: View) -> View {
        self
    }

    /// Padding inside the scrolling area around header, rows and footer: one value for all sides.
    pub fn content_padding(self, all: f64) -> View {
        self
    }

    /// Padding inside the scrolling area on the left and right (a horizontal list's ends).
    pub fn content_padding_h(self, value: f64) -> View {
        self
    }

    /// Padding inside the scrolling area at the top and bottom.
    pub fn content_padding_v(self, value: f64) -> View {
        self
    }

    /// Called once per content length when the end is closer than the
    /// threshold. Use it to load the next page.
    pub fn on_end_reached(self, handler: Handler) -> View {
        self
    }

    /// Distance from the end in visible lengths (default 0.5).
    pub fn end_reached_threshold(self, visible_lengths: f64) -> View {
        self
    }

    /// Makes a `scroll(..)` horizontal.
    pub fn horizontal(self) -> View {
        self
    }

    /// A `list(..)` whose rows move: a long press (0.18 s) lifts a row, the others make room while
    /// it is dragged, and on release `handler` gets `{ from, to }` (`ui.send_with(Ev::Moved)` with
    /// `Moved(Move)`, `struct Move { from: i64, to: i64 }`). App logic reorders its data.
    pub fn on_reorder(self, handler: Handler) -> View {
        self
    }

    /// A `list(..)` as a grid of `columns` equal columns: cells fill the rows left to right and
    /// are built only when they come into view. Header, footer and empty view span the full width.
    pub fn columns(self, columns: u32) -> View {
        self
    }

    /// A horizontal `list(..)` as a grid of `rows` equal rows: cells fill the columns top to
    /// bottom and are built only when they come into view. Put it after `.horizontal()`.
    pub fn rows(self, rows: u32) -> View {
        self
    }

    /// `section_list(..)`: section headers stay at the top while their rows scroll (default `true`).
    pub fn sticky_headers(self, value: bool) -> View {
        self
    }

    /// `list(..)`: `handler` gets the first and last visible row index (`{ first, last }`, `i64`, -1
    /// when no row is visible) whenever they change.
    pub fn on_viewable_items_changed(self, handler: Handler) -> View {
        self
    }

    /// How much of a row (percent, 0 ..= 100) must be visible to count for
    /// `on_viewable_items_changed`; default 0: any part.
    pub fn item_visible_percent_threshold(self, percent: f64) -> View {
        self
    }

    /// `list(..)`: starts scrolled to the row at this index.
    pub fn initial_scroll_index(self, index: u32) -> View {
        self
    }

    /// `list(..)`: rows added before the visible ones do not move what is on screen (chats loading
    /// older messages, feeds loading newer ones above).
    pub fn maintain_visible_content_position(self) -> View {
        self
    }

    /// With `maintain_visible_content_position`: when the list is this close (points) to its start
    /// as rows are added before the visible ones, it scrolls to show them.
    pub fn autoscroll_to_top_threshold(self, value: f64) -> View {
        self
    }

    /// Space between the columns of a grid (`columns`).
    pub fn column_gap(self, value: f64) -> View {
        self
    }

    /// Space between the rows of a grid (`columns`), and around its header and footer.
    pub fn row_gap(self, value: f64) -> View {
        self
    }

    /// A `list(..)` from the end: the first row at the bottom (right when horizontal), new rows
    /// appear there and `on_end_reached` fires at the top. For chats.
    pub fn inverted(self) -> View {
        self
    }
}
