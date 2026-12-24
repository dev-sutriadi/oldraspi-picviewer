//! 16x16 pictures, one character per pixel.

use crate::chrome::Cmd;

pub fn color(b: u8) -> Option<u32> {
    Some(match b {
        b'#' => 0x000000,
        b'w' => 0xffffff,
        b'b' => 0x000080,
        b't' => 0x008080,
        b'c' => 0x00ffff,
        b'g' => 0x008000,
        b'y' => 0xffff00,
        b'o' => 0xffffff,
        b'd' => 0x808000,
        _ => return None,
    })
}

/// Picture of a toolbar button.
pub fn tool(cmd: Cmd) -> &'static [&'static str] {
    match cmd {
        Cmd::Open => &OPEN,
        Cmd::Previous => &PREVIOUS,
        Cmd::Next => &NEXT,
        Cmd::ZoomIn => &ZOOM_IN,
        Cmd::ZoomOut => &ZOOM_OUT,
        Cmd::Actual => &ACTUAL,
        Cmd::Fit => &FIT,
        Cmd::RotateLeft => &ROTATE_LEFT,
        Cmd::RotateRight => &ROTATE_RIGHT,
        Cmd::SlideShow => &SLIDE_SHOW,
        _ => &[],
    }
}

/// Application icon as `_NET_WM_ICON` data: 16x16 and 32x32.
pub fn app_icon() -> Vec<u32> {
    let mut out = Vec::new();
    for zoom in [1usize, 2] {
        let size = 16 * zoom;
        out.extend([size as u32; 2]);
        for i in 0..size * size {
            let b = APP[i / size / zoom].as_bytes()[i % size / zoom];
            out.push(color(b).map_or(0, |c| 0xff000000 | c));
        }
    }
    out
}

pub const CHECK: [&str; 6] = [
    "      #",
    "     ##",
    "#   ## ",
    "## ##  ",
    " ###   ",
    "  #    ",
];
/// Folder and picture file in the Open dialog.
pub const FOLDER: [&str; 11] = [
    "  ####          ",
    " #yyyy#         ",
    "#yyyyyy#######  ",
    "#yoyoyoyoyoyoy# ",
    "#oyoyoyoyoyoyo# ",
    "#yoyoyoyoyoyoy# ",
    "#oyoyoyoyoyoyo# ",
    "#yoyoyoyoyoyoy# ",
    "#oyoyoyoyoyoyo# ",
    "#yoyoyoyoyoyoy# ",
    "############### ",
];
pub const APP: [&str; 16] = [
    "                ",
    "################",
    "#wwwwwwwwwwwwww#",
    "#wccccccccccccw#",
    "#wccccccccyyccw#",
    "#wccccccccyyccw#",
    "#wccccgcccccccw#",
    "#wcccgggccccccw#",
    "#wccgggggccgccw#",
    "#wcgggggggggggw#",
    "#wggggggggggggw#",
    "#wggggggggggggw#",
    "#wwwwwwwwwwwwww#",
    "################",
    "                ",
    "                ",
];
const OPEN: [&str; 16] = [
    "                ",
    "          ###   ",
    "         #   # #",
    "              ##",
    "  ###        ###",
    " #yoy#######    ",
    " #oyoyoyoyo#    ",
    " #yoyoyoyoy#    ",
    " #oyo###########",
    " #yo#ddddddddd# ",
    " #o#ddddddddd#  ",
    " ##ddddddddd#   ",
    " ###########    ",
    "                ",
    "                ",
    "                ",
];
const PREVIOUS: [&str; 16] = [
    "                ",
    "       b        ",
    "      bb        ",
    "     bbb        ",
    "    bbbb        ",
    "   bbbbbbbbbbbb ",
    "  bbbbbbbbbbbbb ",
    " bbbbbbbbbbbbbb ",
    " bbbbbbbbbbbbbb ",
    "  bbbbbbbbbbbbb ",
    "   bbbbbbbbbbbb ",
    "    bbbb        ",
    "     bbb        ",
    "      bb        ",
    "       b        ",
    "                ",
];
const NEXT: [&str; 16] = [
    "                ",
    "        b       ",
    "        bb      ",
    "        bbb     ",
    "        bbbb    ",
    " bbbbbbbbbbbb   ",
    " bbbbbbbbbbbbb  ",
    " bbbbbbbbbbbbbb ",
    " bbbbbbbbbbbbbb ",
    " bbbbbbbbbbbbb  ",
    " bbbbbbbbbbbb   ",
    "        bbbb    ",
    "        bbb     ",
    "        bb      ",
    "        b       ",
    "                ",
];
const ZOOM_IN: [&str; 16] = [
    "     #####      ",
    "   ##wwwww##    ",
    "  #wwwwwwwww#   ",
    "  #wwwwbwwww#   ",
    " #wwwwwbwwwww#  ",
    " #wwwwwbwwwww#  ",
    " #wwbbbbbbbww#  ",
    " #wwwwwbwwwww#  ",
    " #wwwwwbwwwww#  ",
    "  #wwwwbwwww#   ",
    "  #wwwwwwwww##  ",
    "   ##wwwww##### ",
    "     #####  ####",
    "             ###",
    "              # ",
    "                ",
];
const ZOOM_OUT: [&str; 16] = [
    "     #####      ",
    "   ##wwwww##    ",
    "  #wwwwwwwww#   ",
    "  #wwwwwwwww#   ",
    " #wwwwwwwwwww#  ",
    " #wwwwwwwwwww#  ",
    " #wwbbbbbbbww#  ",
    " #wwwwwwwwwww#  ",
    " #wwwwwwwwwww#  ",
    "  #wwwwwwwww#   ",
    "  #wwwwwwwww##  ",
    "   ##wwwww##### ",
    "     #####  ####",
    "             ###",
    "              # ",
    "                ",
];
const ACTUAL: [&str; 16] = [
    "                ",
    "################",
    "#wwwwwwwwwwwwww#",
    "#wwwwwwwwwwwwww#",
    "#wwwbwwwwwwbwww#",
    "#wwbbwwwwwbbwww#",
    "#wbwbwwwwbwbwww#",
    "#wwwbwwwwwwbwww#",
    "#wwwbwwbwwwbwww#",
    "#wwwbwwwwwwbwww#",
    "#wwwbwwbwwwbwww#",
    "#wbbbbbwwbbbbbw#",
    "#wwwwwwwwwwwwww#",
    "#wwwwwwwwwwwwww#",
    "################",
    "                ",
];
const FIT: [&str; 16] = [
    "                ",
    "################",
    "#bbbwwwwwwwwbbb#",
    "#bbwwwwwwwwwwbb#",
    "#bwbwwwwwwwwbwb#",
    "#wwwttttttttwww#",
    "#wwwttttttttwww#",
    "#wwwttttttttwww#",
    "#wwwttttttttwww#",
    "#wwwttttttttwww#",
    "#bwbwwwwwwwwbwb#",
    "#bbwwwwwwwwwwbb#",
    "#bbbwwwwwwwwbbb#",
    "################",
    "                ",
    "                ",
];
const ROTATE_LEFT: [&str; 16] = [
    "                ",
    "   b  bbbb      ",
    "   bbb    bb    ",
    "   bb       b   ",
    "   bbb          ",
    "                ",
    "     #########  ",
    "    ##wwwwwww#  ",
    "   #wwwwwwwww#  ",
    "   #wwwwwwgww#  ",
    "   #wwgwwgggw#  ",
    "   #wgggggggg#  ",
    "   #ggggggggg#  ",
    "   ###########  ",
    "                ",
    "                ",
];
const ROTATE_RIGHT: [&str; 16] = [
    "                ",
    "      bbbb  b   ",
    "    bb    bbb   ",
    "   b       bb   ",
    "          bbb   ",
    "                ",
    "  #########     ",
    "  #wwwwwww##    ",
    "  #wwwwwwwww#   ",
    "  #wwgwwwwww#   ",
    "  #wgggwwgww#   ",
    "  #ggggggggw#   ",
    "  #ggggggggg#   ",
    "  ###########   ",
    "                ",
    "                ",
];
const SLIDE_SHOW: [&str; 16] = [
    "################",
    " #wwwwwwwwwwww# ",
    " #wwwwwwwwwwww# ",
    " #wwwwbwwwwwww# ",
    " #wwwwbbwwwwww# ",
    " #wwwwbbbbwwww# ",
    " #wwwwbbbbbwww# ",
    " #wwwwbbbbwwww# ",
    " #wwwwbbwwwwww# ",
    " #wwwwbwwwwwww# ",
    " #wwwwwwwwwwww# ",
    "################",
    "       ##       ",
    "      #  #      ",
    "     #    #     ",
    "    #      #    ",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_square() {
        let icons = [
            APP, OPEN, PREVIOUS, NEXT, ZOOM_IN, ZOOM_OUT, ACTUAL, FIT, ROTATE_LEFT, ROTATE_RIGHT, SLIDE_SHOW,
        ];
        assert!(icons.iter().flatten().all(|row| row.len() == 16));
        assert_eq!(app_icon().len(), 2 + 256 + 2 + 1024);
    }
}
