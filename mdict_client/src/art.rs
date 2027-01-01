use gpui::{prelude::*, *};
#[derive(Copy, Clone)]
pub enum Icon {
    Book,
    Back,
    Next,
    Up,
    Down,
    Check,
    More,
    Search,
    Close,
    Speaker,
    Stop,
    Clock,
    Bookmark,
    Bookmarked,
    Collection,
    Gear,
    Key,
    Server,
    Copy,
    Return,
}

impl Icon {
    pub fn draw(self, size: f32, color: u32) -> Svg {
        let path = match self {
            Self::Book => "M12 6Q8 3 2 4v15q6-1 10 2 4-3 10-2V4Q16 3 12 6v15M5 8l4 1m-4 3 4 1",
            Self::Back => "M20 12H4m7-7-7 7 7 7",
            Self::Next => "M4 12h16m-7-7 7 7-7 7",
            Self::Up => "M12 20V4m-7 7 7-7 7 7",
            Self::Down => "M12 4v16m-7-7 7 7 7-7",
            Self::Check => "m4 12 5 5 11-11",
            Self::More => "M5 6l6 6-6 6m8-12 6 6-6 6",
            Self::Close => "M6 6l12 12M6 18 18 6",
            Self::Speaker => "M11 4 5 9H2v6h3l6 5ZM16 8a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14",
            Self::Stop => "M6 6h12v12H6Z",
            Self::Clock => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2",
            Self::Bookmark | Self::Bookmarked => "M5 5q0-2 2-2h10q2 0 2 2v16l-7-5-7 5Z",
            Self::Collection => "M4 6q0-2 2-2h10M8 9q0-2 2-2h8q2 0 2 2v12l-6-4-6 4Z",
            Self::Search => "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 6 6",
            Self::Gear => {
                "M3 7h5m4 0h9M3 17h10m4 0h4M12 7a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Zm5 10a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Z"
            }
            Self::Key => "M21 8a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 12 3 21m5-5 3 3m-6 0 2 2",
            Self::Server => {
                "M2 12h20M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Zm-9-9q-8 9 0 18 8-9 0-18Z"
            }
            Self::Copy => {
                "M8 10a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2ZM4 16a2 2 0 0 1-1-2V5a2 2 0 0 1 2-2h9a2 2 0 0 1 2 1"
            }
            Self::Return => "M20 18v-4q0-6-6-6H4m5-5L4 8l5 5",
        };
        let fill = if matches!(self, Self::Bookmarked) {
            "black"
        } else {
            "none"
        };
        let data = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path d="{path}" fill="{fill}" stroke="black" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
        );
        svg()
            .data(data.as_bytes())
            .size(px(size))
            .text_color(rgb(color))
            .flex_none()
    }
}
