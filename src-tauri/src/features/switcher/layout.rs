//! How large the pictures of the windows are and in which rows they lie, in
//! points. Pure, no Tauri types.

/// Around the rows, inside the panel.
const PADDING: f64 = 12.0;
/// Around a picture, inside its tile. The name lies under the picture.
const TILE_PADDING: f64 = 10.0;
const NAME_HEIGHT: f64 = 36.0;
/// Between tiles, and between rows.
const GAP: f64 = 4.0;

/// How tall a picture is at most, and at least: under that, the rows scroll.
const TALLEST: f64 = 260.0;
const SHORTEST: f64 = 112.0;
/// How much shorter each try is.
const STEP: f64 = 2.0;
/// Room for a name under the picture of a narrow window.
const NARROWEST: f64 = 112.0;
/// How much wider than tall a picture gets at most. That of a wider window is
/// less tall than the others.
const WIDEST: f64 = 1.9;

/// How much of the display the panel takes at most.
const OF_WIDTH: f64 = 0.9;
const OF_HEIGHT: f64 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// Where a tile is, from the left end of the rows, and how large the picture in
/// the middle of it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub row: usize,
    pub x: f64,
    pub width: f64,
    pub picture: Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub panel: Size,
    /// The room for the pictures of a row, in the middle of which each is.
    pub picture_height: f64,
    pub tiles: Vec<Tile>,
    rows: usize,
    /// How many rows are seen whole.
    rows_in_panel: usize,
}

impl Layout {
    /// The largest pictures with which every window fits. `windows` has one at
    /// least.
    pub fn of(windows: &[Size], display: Size) -> Layout {
        let width = display.width * OF_WIDTH - PADDING * 2.0;
        let height = display.height * OF_HEIGHT - PADDING * 2.0;
        let mut picture_height = TALLEST;
        let mut tiles = in_rows(windows, picture_height, width);
        while rows_height(rows(&tiles), picture_height) > height && picture_height > SHORTEST {
            picture_height = (picture_height - STEP).max(SHORTEST);
            tiles = in_rows(windows, picture_height, width);
        }
        let rows = rows(&tiles);
        let all = rows_height(rows, picture_height);
        let widest = tiles
            .iter()
            .map(|tile| tile.x + tile.width)
            .fold(0.0, f64::max);
        let row = row_height(picture_height) + GAP;
        // Rows that scroll go on under the edge of the panel, to be seen as more.
        let (panel_height, rows_in_panel) = if all <= height {
            (all + PADDING * 2.0, rows)
        } else {
            let seen = display.height * OF_HEIGHT - PADDING;
            (seen + PADDING, (((seen + GAP) / row) as usize).max(1))
        };
        Layout {
            panel: Size {
                width: widest + PADDING * 2.0,
                height: panel_height,
            },
            picture_height,
            tiles,
            rows,
            rows_in_panel,
        }
    }

    /// How far down the row begins, from the first one.
    pub fn top_of(&self, row: usize) -> f64 {
        row as f64 * (row_height(self.picture_height) + GAP)
    }

    /// The first row to be seen, for the tile to be seen whole, when `first` was
    /// the first one until now.
    pub fn first_row(&self, tile: usize, first: usize) -> usize {
        let row = self.tiles[tile].row;
        let last = self.rows - self.rows_in_panel;
        first
            .clamp((row + 1).saturating_sub(self.rows_in_panel), row)
            .min(last)
    }

    /// The tile the arrow leads to. Past the end it comes in again at the other,
    /// unless the key is held down: `None` then.
    pub fn neighbour(&self, tile: usize, direction: Direction, held_down: bool) -> Option<usize> {
        match direction {
            Direction::Left => step(tile, self.tiles.len(), false, held_down),
            Direction::Right => step(tile, self.tiles.len(), true, held_down),
            Direction::Up | Direction::Down => {
                let from = self.tiles[tile];
                let down = direction == Direction::Down;
                let row = step(from.row, self.rows, down, held_down)?;
                let middle = |tile: &Tile| tile.x + tile.width / 2.0;
                let away = |tile: &Tile| (middle(tile) - middle(&from)).abs();
                (0..self.tiles.len())
                    .filter(|index| self.tiles[*index].row == row)
                    .min_by(|a, b| away(&self.tiles[*a]).total_cmp(&away(&self.tiles[*b])))
            }
        }
    }
}

/// The next or the one before of so many, which go round.
pub fn step(from: usize, count: usize, forward: bool, held_down: bool) -> Option<usize> {
    let at_the_end = if forward {
        from + 1 == count
    } else {
        from == 0
    };
    if at_the_end && held_down {
        return None;
    }
    Some((from + if forward { 1 } else { count - 1 }) % count)
}

fn in_rows(windows: &[Size], picture_height: f64, width: f64) -> Vec<Tile> {
    let mut row = 0;
    let mut end = 0.0;
    windows
        .iter()
        .map(|window| {
            let picture = picture(*window, picture_height);
            let tile = picture.width.max(NARROWEST) + TILE_PADDING * 2.0;
            let mut x = if end > 0.0 { end + GAP } else { 0.0 };
            if x > 0.0 && x + tile > width {
                row += 1;
                x = 0.0;
            }
            end = x + tile;
            Tile {
                row,
                x,
                width: tile,
                picture,
            }
        })
        .collect()
}

fn picture(window: Size, height: f64) -> Size {
    // macOS has windows of no size for a moment.
    let window = Size {
        width: window.width.max(1.0),
        height: window.height.max(1.0),
    };
    let scale = (height / window.height).min(height * WIDEST / window.width);
    Size {
        width: (window.width * scale).round().max(1.0),
        height: (window.height * scale).round().max(1.0),
    }
}

fn rows(tiles: &[Tile]) -> usize {
    tiles.last().map_or(0, |tile| tile.row + 1)
}

fn row_height(picture_height: f64) -> f64 {
    picture_height + TILE_PADDING + NAME_HEIGHT
}

fn rows_height(rows: usize, picture_height: f64) -> f64 {
    let rows = rows as f64;
    rows * row_height(picture_height) + (rows - 1.0) * GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    const AIR: Size = size(1470.0, 956.0);
    const DISPLAYS: [Size; 4] = [
        AIR,
        size(1280.0, 720.0),
        size(3440.0, 1440.0),
        size(1080.0, 1920.0),
    ];

    const fn size(width: f64, height: f64) -> Size {
        Size { width, height }
    }

    /// Windows of every shape: ordinary, tall, wide, tiny and as large as the
    /// display.
    fn windows(count: usize) -> Vec<Size> {
        let shapes = [
            size(1200.0, 800.0),
            size(400.0, 900.0),
            size(1470.0, 200.0),
            size(120.0, 80.0),
            size(1470.0, 956.0),
            size(900.0, 900.0),
            size(0.0, 0.0),
        ];
        (0..count)
            .map(|index| shapes[index % shapes.len()])
            .collect()
    }

    fn row_lengths(layout: &Layout) -> Vec<usize> {
        (0..layout.rows)
            .map(|row| layout.tiles.iter().filter(|tile| tile.row == row).count())
            .collect()
    }

    #[test]
    fn stays_within_the_display_whatever_the_windows() {
        for display in DISPLAYS {
            for count in 1..=60 {
                let layout = Layout::of(&windows(count), display);
                let at = format!("{count} windows on {display:?}");
                assert_eq!(layout.tiles.len(), count, "{at}");
                assert!(
                    layout.panel.width <= display.width * OF_WIDTH + 0.01,
                    "{at}"
                );
                assert!(
                    layout.panel.height <= display.height * OF_HEIGHT + 0.01,
                    "{at}"
                );
                assert!(layout.picture_height >= SHORTEST, "{at}");
                assert!(layout.picture_height <= TALLEST, "{at}");
                for tile in &layout.tiles {
                    assert!(tile.picture.height <= layout.picture_height + 0.5, "{at}");
                    assert!(
                        tile.picture.width <= tile.width - TILE_PADDING * 2.0,
                        "{at}"
                    );
                }
                for pair in layout.tiles.windows(2) {
                    let next_in_row =
                        pair[1].row == pair[0].row && pair[1].x == pair[0].x + pair[0].width + GAP;
                    let next_row = pair[1].row == pair[0].row + 1 && pair[1].x == 0.0;
                    assert!(next_in_row || next_row, "{at}");
                }
            }
        }
    }

    #[test]
    fn the_pictures_are_the_largest_that_fit() {
        for count in 1..=60 {
            let windows = windows(count);
            let layout = Layout::of(&windows, AIR);
            let taller = layout.picture_height + STEP;
            if taller <= TALLEST {
                let tiles = in_rows(&windows, taller, AIR.width * OF_WIDTH - PADDING * 2.0);
                let height = rows_height(rows(&tiles), taller);
                assert!(
                    height > AIR.height * OF_HEIGHT - PADDING * 2.0,
                    "{count} windows"
                );
            }
        }
    }

    #[test]
    fn few_windows_lie_in_one_row_with_the_tallest_pictures() {
        let layout = Layout::of(&[size(1200.0, 800.0); 3], AIR);
        assert_eq!(layout.picture_height, TALLEST);
        assert_eq!(row_lengths(&layout), [3]);
        assert_eq!(layout.tiles[0].picture, size(390.0, 260.0));
        assert_eq!(layout.panel, size(3.0 * 410.0 + 2.0 * GAP + 24.0, 330.0));
    }

    #[test]
    fn a_narrow_window_has_room_for_its_name() {
        let layout = Layout::of(&[size(100.0, 900.0)], AIR);
        assert_eq!(layout.tiles[0].width, NARROWEST + TILE_PADDING * 2.0);
        assert!(layout.tiles[0].picture.width < NARROWEST);
    }

    #[test]
    fn a_wide_window_is_less_tall_than_the_others() {
        let layout = Layout::of(&[size(1400.0, 100.0)], AIR);
        assert_eq!(layout.tiles[0].picture.width, (TALLEST * WIDEST).round());
        assert!(layout.tiles[0].picture.height < 40.0);
    }

    #[test]
    fn many_windows_scroll_by_the_row() {
        let layout = Layout::of(&[size(1200.0, 800.0); 40], AIR);
        assert_eq!(layout.picture_height, SHORTEST);
        assert!(layout.rows > layout.rows_in_panel);
        let last = layout.rows - layout.rows_in_panel;
        let mut first = 0;
        for tile in 0..40 {
            first = layout.first_row(tile, first);
            let row = layout.tiles[tile].row;
            assert!((first..first + layout.rows_in_panel).contains(&row));
        }
        assert_eq!(first, last);
        // Going back scrolls only once the row is out of sight.
        assert_eq!(layout.first_row(layout.tiles.len() - 1, last), last);
        assert_eq!(layout.first_row(0, last), 0);
    }

    #[test]
    fn a_list_that_scrolls_takes_all_it_can_and_counts_the_rows_seen_whole() {
        for height in 600..=1600 {
            let display = size(1470.0, height.into());
            let layout = Layout::of(&windows(60), display);
            assert!(layout.rows_in_panel < layout.rows, "{height}");
            assert_eq!(layout.panel.height, display.height * OF_HEIGHT);
            // Where that many rows end.
            let end = |rows| PADDING + layout.top_of(rows) - GAP;
            assert!(end(layout.rows_in_panel) <= layout.panel.height, "{height}");
            assert!(
                end(layout.rows_in_panel + 1) > layout.panel.height,
                "{height}"
            );
        }
    }

    #[test]
    fn rows_lie_under_each_other_with_the_names_between_the_pictures() {
        let layout = Layout::of(&[size(1200.0, 800.0); 40], AIR);
        assert_eq!((layout.rows, layout.rows_in_panel), (7, 4));
        assert_eq!(layout.panel, size(1172.0, 956.0 * 0.8));
        assert_eq!([0, 1, 3].map(|row| layout.top_of(row)), [0.0, 162.0, 486.0]);
    }

    #[test]
    fn scrolls_back_when_windows_closed_and_fewer_rows_are_left() {
        let of = |count| Layout::of(&vec![size(1200.0, 800.0); count], AIR);
        assert_eq!(of(40).first_row(39, 0), 3);
        let fewer = of(28);
        assert_eq!((fewer.rows, fewer.rows_in_panel), (5, 4));
        assert_eq!(fewer.first_row(27, 3), 1);
    }

    #[test]
    fn rows_that_all_fit_never_scroll() {
        let layout = Layout::of(&windows(8), AIR);
        assert!(layout.rows > 1);
        let end = PADDING + layout.top_of(layout.rows) - GAP;
        assert_eq!(layout.panel.height, end + PADDING);
        for tile in 0..8 {
            assert_eq!(layout.first_row(tile, 0), 0);
        }
    }

    #[test]
    fn left_and_right_go_through_all_the_rows() {
        let layout = Layout::of(&[size(1200.0, 800.0); 8], AIR);
        assert_eq!(layout.neighbour(0, Direction::Right, false), Some(1));
        assert_eq!(layout.neighbour(7, Direction::Right, false), Some(0));
        assert_eq!(layout.neighbour(0, Direction::Left, false), Some(7));
        assert_eq!(layout.neighbour(7, Direction::Right, true), None);
        assert_eq!(layout.neighbour(0, Direction::Left, true), None);
        assert_eq!(layout.neighbour(3, Direction::Left, true), Some(2));
    }

    #[test]
    fn up_and_down_lead_to_the_nearest_of_the_next_row() {
        for count in 1..=60 {
            let layout = Layout::of(&windows(count), AIR);
            let middle = |tile: usize| layout.tiles[tile].x + layout.tiles[tile].width / 2.0;
            for tile in 0..count {
                let row = layout.tiles[tile].row;
                for (direction, end, next) in [
                    (Direction::Down, layout.rows - 1, (row + 1) % layout.rows),
                    (Direction::Up, 0, (row + layout.rows - 1) % layout.rows),
                ] {
                    let to = layout.neighbour(tile, direction, false).expect("one");
                    assert_eq!(layout.tiles[to].row, next);
                    for other in (0..count).filter(|other| layout.tiles[*other].row == next) {
                        let away = |to| f64::abs(middle(to) - middle(tile));
                        assert!(away(to) <= away(other));
                    }
                    let held = layout.neighbour(tile, direction, true);
                    assert_eq!(held.is_none(), row == end);
                }
            }
        }
    }

    /// The page has the sizes in its style, and is told where the tiles are.
    #[test]
    fn the_page_leaves_as_much_room_as_is_reckoned_with() {
        let style =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/switcher/style.css");
        let style = std::fs::read_to_string(style).unwrap();
        for (selector, room) in [
            (".rows", format!("margin: {PADDING}px;")),
            (
                ".tile",
                format!("padding: {TILE_PADDING}px {TILE_PADDING}px 0;"),
            ),
            (".name", format!("height: {NAME_HEIGHT}px;")),
        ] {
            let (_, rule) = style
                .split_once(&format!("\n{selector} {{"))
                .expect(selector);
            let (rule, _) = rule.split_once('}').expect(selector);
            assert!(
                rule.contains(&format!("\n  {room}")),
                "{selector} has no {room}"
            );
        }
    }
}
