pub use muscx_core::model::*;

pub enum MediaAction {
    Play,
    Pause,
    Stop,
    Next,
    Previous,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum SearchCategory {
    #[default]
    All,
    Songs,
    Albums,
    Artists,
    Playlists,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Albums,
    Playlists,
    Songs,
    Album(String),
    Artists,
    Playlist(String),
    Search,
    Favorites,
    Discover,
    Playing,
    Lyrics,
    Connect,
    Settings,
}

impl Page {
    pub fn path(&self) -> &'static str {
        match self {
            Self::Home => "/home",
            Self::Albums => "/albums",
            Self::Playlists => "/playlists/index",
            Self::Songs => "/songs",
            Self::Album(_) => "/albums/detail",
            Self::Artists => "/artists",
            Self::Playlist(_) => "/playlists",
            Self::Search => "/search",
            Self::Favorites => "/favorites",
            Self::Discover => "/discover",
            Self::Playing => "/queue",
            Self::Lyrics => "/lyrics",
            Self::Connect => "/connect",
            Self::Settings => "/settings",
        }
    }
}
