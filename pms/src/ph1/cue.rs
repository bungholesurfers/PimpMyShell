//! What a picture of the channel's goes by: what's heard of the song at that moment (`Cue`), and which video's on (`Scene`).

use pms_ears::BANDS;

/// What a picture's drawn for.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cue {
    /// Seconds, on a clock that only goes on.
    pub t: f64,
    pub loud: f32,
    pub bands: [f32; BANDS],
    /// 1 as a kick or a snare falls, and down to 0 before the next.
    pub kick: f32,
    pub snap: f32,
    pub kicks: u32,
    /// Which beat it is, and how far into it.
    pub beat: u32,
    pub far: f32,
    pub scene: Scene,
    /// How full the station's tank is, in percent, if it's been heard.
    pub tank: Option<f32>,
}

/// Which video's on: three that are drawn, and fourteen places in three dimensions, with mice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Scene {
    Tunnel,
    Litmus,
    Tank,
    /// The disco; the coal mine, at noon; the country hall, which is a guitar.
    Rave,
    Mine,
    Country,
    /// A stadium in a washing-up bowl; a ring in space; a wall of amplifiers that's a mouse; the inside of a refrigerator; under a living room's
    /// floor; under a sink.
    Dish,
    Wheel,
    Backline,
    Fridge,
    Downstairs,
    Ubend,
    /// A field at night, in the rain; and an opera's last act.
    Mud,
    Opera,
    /// A podcaster's den; a room with two chairs and two pills in it; and a freeway, with a lorry to stand on.
    Podcast,
    Green,
    Freeway,
}

impl Scene {
    pub const DRAWN: [Scene; 3] = [Scene::Tunnel, Scene::Litmus, Scene::Tank];
    pub const PLACES: [Scene; 14] = [Scene::Rave, Scene::Mine, Scene::Country, Scene::Dish, Scene::Wheel, Scene::Backline, Scene::Fridge, Scene::Downstairs, Scene::Ubend, Scene::Mud, Scene::Opera, Scene::Podcast, Scene::Green, Scene::Freeway];
    #[cfg(test)]
    pub const ALL: [Scene; 17] = [Scene::Tunnel, Scene::Litmus, Scene::Tank, Scene::Rave, Scene::Mine, Scene::Country, Scene::Dish, Scene::Wheel, Scene::Backline, Scene::Fridge, Scene::Downstairs, Scene::Ubend, Scene::Mud, Scene::Opera, Scene::Podcast, Scene::Green, Scene::Freeway];

    pub fn drawn(self) -> bool {
        Scene::DRAWN.contains(&self)
    }

    /// What the card beside the remote calls it.
    pub fn name(self) -> &'static str {
        use crate::lang::ph1 as t;
        match self {
            Scene::Tunnel => t::PLACE_TUNNEL,
            Scene::Litmus => t::PLACE_LITMUS,
            Scene::Tank => t::PLACE_TANK,
            Scene::Rave => t::PLACE_RAVE,
            Scene::Mine => t::PLACE_MINE,
            Scene::Country => t::PLACE_COUNTRY,
            Scene::Dish => t::PLACE_DISH,
            Scene::Wheel => t::PLACE_WHEEL,
            Scene::Backline => t::PLACE_BACKLINE,
            Scene::Fridge => t::PLACE_FRIDGE,
            Scene::Downstairs => t::PLACE_DOWNSTAIRS,
            Scene::Ubend => t::PLACE_UBEND,
            Scene::Mud => t::PLACE_MUD,
            Scene::Opera => t::PLACE_OPERA,
            Scene::Podcast => t::PLACE_PODCAST,
            Scene::Green => t::PLACE_GREEN,
            Scene::Freeway => t::PLACE_FREEWAY,
        }
        .t()
    }
}
