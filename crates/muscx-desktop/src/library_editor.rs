//! Playlist details and occurrence-safe track removal. Rejected writes keep the
//! visible server state unchanged and report the failure.
use crate::model::{Playlist, Track};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    AlbumSort,
    TrackSort,
    Gain,
    Format,
}
impl Choice {
    pub fn labels(self) -> &'static [&'static str] {
        match self {
            Self::AlbumSort => &["Recently added", "Title", "Artist", "Year"],
            Self::TrackSort => &["Custom order", "Title", "Artist", "Duration"],
            Self::Gain => &["Album gain", "Track gain", "Off"],
            Self::Format => &["Original format", "Opus 192 kbps", "MP3 320 kbps"],
        }
    }
}

pub enum PlaylistDialog {
    New(Vec<Track>),
    Add(Vec<Track>),
    Edit(Box<Playlist>),
}

#[derive(Clone)]
pub enum MenuAction {
    Next(Box<Track>),
    Queue(Vec<Track>),
    Add(Vec<Track>),
    Favorite(String),
    Album(String),
    Artist(String),
    ShareAlbum(String, String),
    ShareArtist(String),
    Choose(Choice, u8),
    EditDetails(Box<Playlist>),
    RemoveFromPlaylist(PlaylistRemoval),
}

#[derive(Clone)]
pub struct PlaylistRemoval {
    pub playlist_id: String,
    pub index: usize,
    pub expected_order: Arc<Vec<String>>,
}
impl PlaylistRemoval {
    pub fn new(playlist: &Playlist, index: usize) -> Option<Self> {
        playlist.tracks.get(index)?;
        Some(Self {
            playlist_id: playlist.id.clone(),
            index,
            expected_order: Arc::new(playlist.tracks.iter().map(|t| t.id.clone()).collect()),
        })
    }
    pub fn matches(&self, playlist: &Playlist) -> bool {
        playlist.id == self.playlist_id
            && self.index < playlist.tracks.len()
            && playlist
                .tracks
                .iter()
                .map(|t| &t.id)
                .eq(self.expected_order.iter())
    }
    pub fn apply(&self, playlist: &mut Playlist) -> bool {
        if !self.matches(playlist) {
            return false;
        }
        playlist.tracks.remove(self.index);
        playlist.song_count = playlist.tracks.len() as u32;
        playlist.duration = playlist.tracks.iter().map(|t| t.duration).sum();
        true
    }
}

pub fn collection_duration(seconds: u32) -> String {
    if seconds >= 3600 {
        format!("{} hr {} min", seconds / 3600, seconds % 3600 / 60)
    } else {
        format!("{} min", seconds / 60)
    }
}
pub fn counted(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

pub fn collection_rows(tracks: &[Track], query: &str, sort: u8) -> Vec<(usize, Track)> {
    let query = query.to_lowercase();
    let mut rows: Vec<_> = tracks
        .iter()
        .cloned()
        .enumerate()
        .filter(|(_, track)| {
            format!("{} {} {}", track.title, track.artist, track.album)
                .to_lowercase()
                .contains(&query)
        })
        .collect();
    match sort {
        1 => rows.sort_by_cached_key(|(_, track)| track.title.to_lowercase()),
        2 => rows.sort_by_cached_key(|(_, track)| track.artist.to_lowercase()),
        3 => rows.sort_by_key(|(_, track)| track.duration),
        _ => {}
    }
    rows
}

use crate::{
    app::{Muscx, Reply},
    model::Page,
    server::PlaylistUpdate,
};
use gpui::{Bounds, Context, Focusable, Pixels, Window};

impl Muscx {
    fn playlist_work(&mut self, work: impl FnOnce() -> Reply + Send + 'static) {
        if !self.work(work) {
            self.playlist_write_pending = false;
            self.playlist_error = Some(
                "The request queue is full. Your draft is retained; retry the playlist change."
                    .into(),
            );
            self.message(
                "Playlist change was not queued. Wait briefly and retry.",
                true,
            );
        }
    }
    pub fn select_tracks(&mut self, tracks: &[Track], index: usize, range: bool) {
        if index >= tracks.len() {
            return;
        }
        let anchor = if range {
            self.track_selection_anchor
                .unwrap_or(index)
                .min(tracks.len() - 1)
        } else {
            index
        };
        if !range
            && self
                .selected_tracks
                .iter()
                .any(|t| t.id == tracks[index].id)
        {
            self.selected_tracks.retain(|t| t.id != tracks[index].id);
        } else {
            for t in &tracks[anchor.min(index)..=anchor.max(index)] {
                if !self.selected_tracks.iter().any(|s| s.id == t.id) {
                    self.selected_tracks.push(t.clone());
                }
            }
        }
        if !range {
            self.track_selection_anchor = Some(index);
        }
    }
    pub fn menu_entries(&self) -> Vec<(String, MenuAction)> {
        if let Some(choice) = self.choice_menu {
            let current = match choice {
                Choice::AlbumSort => self.sort,
                Choice::TrackSort => self.detail_sort,
                Choice::Gain => self.gain,
                Choice::Format => self.transcode,
            };
            return choice
                .labels()
                .iter()
                .enumerate()
                .map(|(i, label)| {
                    (
                        format!("{} {label}", if i == current as usize { "✓" } else { " " }),
                        MenuAction::Choose(choice, i as u8),
                    )
                })
                .collect();
        }
        if let Some(track) = &self.context_track {
            let mut entries = vec![
                (
                    "Play next".into(),
                    MenuAction::Next(Box::new(track.clone())),
                ),
                (
                    "Add to queue".into(),
                    MenuAction::Queue(vec![track.clone()]),
                ),
                (
                    "Add to playlist…".into(),
                    MenuAction::Add(vec![track.clone()]),
                ),
                (
                    if self.favorites.contains(&track.id) {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    }
                    .into(),
                    MenuAction::Favorite(track.id.clone()),
                ),
            ];
            if !track.album_id.is_empty() {
                entries.push((
                    "Go to album".into(),
                    MenuAction::Album(track.album_id.clone()),
                ));
            }
            if !track.artist.is_empty() {
                entries.push((
                    "Go to artist".into(),
                    MenuAction::Artist(track.artist.clone()),
                ));
            }
            if let Page::Playlist(id) = &self.page
                && let Some(index) = self.context_track_row
                && let Some(playlist) = self.library.playlists.iter().find(|p| &p.id == id)
                && self.playlist_writable(playlist)
                && playlist.tracks.get(index).is_some_and(|t| t.id == track.id)
                && let Some(target) = PlaylistRemoval::new(playlist, index)
            {
                entries.push((
                    "Remove from this playlist".into(),
                    MenuAction::RemoveFromPlaylist(target),
                ));
            }
            entries.push((
                "Share album".into(),
                MenuAction::ShareAlbum(track.artist.clone(), track.album.clone()),
            ));
            entries.push((
                "Share artist".into(),
                MenuAction::ShareArtist(track.artist.clone()),
            ));
            return entries;
        }
        let tracks = match &self.page {
            Page::Album(id) => self
                .library
                .albums
                .iter()
                .find(|a| &a.id == id)
                .map(|a| a.tracks.clone()),
            Page::Playlist(id) => self
                .library
                .playlists
                .iter()
                .find(|p| &p.id == id)
                .map(|p| p.tracks.clone()),
            _ => None,
        }
        .unwrap_or_default();
        let mut entries = vec![
            ("Add all to queue".into(), MenuAction::Queue(tracks.clone())),
            (
                "Add all to playlist…".into(),
                MenuAction::Add(tracks.clone()),
            ),
        ];
        if let Page::Playlist(id) = &self.page
            && let Some(playlist) = self.library.playlists.iter().find(|p| &p.id == id)
            && self.playlist_writable(playlist)
        {
            entries.insert(
                0,
                (
                    "Edit details".into(),
                    MenuAction::EditDetails(Box::new(playlist.clone())),
                ),
            );
        }
        if let Some(track) = tracks.first() {
            entries.push((
                "Go to artist".into(),
                MenuAction::Artist(track.artist.clone()),
            ));
            entries.push((
                "Share album".into(),
                MenuAction::ShareAlbum(track.artist.clone(), track.album.clone()),
            ));
        }
        entries
    }
    pub fn run_menu_action(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        match action {
            MenuAction::Next(track) => {
                self.enqueue(vec![*track], true);
                self.message("Will play next", false);
            }
            MenuAction::Queue(tracks) => {
                self.enqueue(tracks, false);
                self.message("Added to queue", false);
            }
            MenuAction::Add(tracks) => {
                self.open_playlist_dialog(PlaylistDialog::Add(tracks), window, cx)
            }
            MenuAction::Favorite(id) => self.favorite(id),
            MenuAction::Album(id) => self.navigate(Page::Album(id), cx),
            MenuAction::Artist(name) => self.open_artist(name, cx),
            MenuAction::ShareAlbum(artist, album) => self.share(&artist, Some(&album), cx),
            MenuAction::ShareArtist(artist) => self.share(&artist, None, cx),
            MenuAction::EditDetails(playlist) => {
                self.open_playlist_dialog(PlaylistDialog::Edit(playlist), window, cx)
            }
            MenuAction::RemoveFromPlaylist(target) => self.remove_playlist_track(target, cx),
            MenuAction::Choose(choice, value) => match choice {
                Choice::AlbumSort => self.sort = value,
                Choice::TrackSort => self.detail_sort = value,
                Choice::Gain => {
                    self.gain = value;
                    self.apply_audio_settings();
                }
                Choice::Format => self.transcode = value,
            },
        }
    }
    pub fn set_queue_open(&mut self, open: bool) {
        self.queue_open = open;
        self.queue_preference = Some(open);
    }
    pub fn reset_layout(&mut self) {
        self.panel_layout = Default::default();
        self.compact_sidebar = false;
        self.queue_preference = None;
        self.queue_open = false;
    }
    pub fn prepare_popup(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.menu_prepared
            && (self.context_track.is_some() || self.choice_menu.is_some() || self.detail_menu_open)
        {
            self.menu_anchor = bounds.bottom_right();
            self.menu_return_focus = window.focused(cx);
            self.menu_index = 0;
            self.menu_prepared = true;
            window.focus(&self.menu_focus);
        }
    }
    pub fn close_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.context_track = None;
        self.context_track_row = None;
        self.choice_menu = None;
        self.detail_menu_open = false;
        self.menu_prepared = false;
        if let Some(focus) = self.menu_return_focus.take() {
            window.focus(&focus);
        } else {
            window.focus(&self.focus);
        }
        cx.notify();
    }
    pub fn playlist_writable(&self, playlist: &Playlist) -> bool {
        self.server
            .as_ref()
            .and_then(|s| s.username())
            .is_none_or(|user| playlist.owner.is_empty() || playlist.owner == user)
    }
    pub fn open_playlist_dialog(
        &mut self,
        dialog: PlaylistDialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.playlist_write_pending {
            self.message("A playlist update is still in progress. Please wait.", true);
            return;
        }
        self.close_popup(window, cx);
        self.menu_return_focus = window.focused(cx);
        self.playlist_error = None;
        if let PlaylistDialog::Edit(playlist) = &dialog {
            if !self.playlist_writable(playlist) {
                self.message(
                    "This playlist belongs to another listener and is read-only.",
                    true,
                );
                return;
            }
            self.playlist_name
                .update(cx, |i, cx| i.set(&playlist.name, cx));
            self.playlist_comment
                .update(cx, |i, cx| i.set(&playlist.comment, cx));
        } else {
            self.playlist_name.update(cx, |i, cx| i.set("", cx));
            self.playlist_comment.update(cx, |i, cx| i.set("", cx));
        }
        self.playlist_search.update(cx, |i, cx| i.set("", cx));
        let add = matches!(dialog, PlaylistDialog::Add(_));
        self.playlist_dialog = Some(dialog);
        window.focus(&if add {
            self.playlist_search.focus_handle(cx)
        } else {
            self.playlist_name.focus_handle(cx)
        });
    }
    pub fn close_playlist_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.playlist_write_pending {
            return;
        }
        self.playlist_dialog = None;
        self.playlist_error = None;
        self.close_popup(window, cx);
    }
    pub fn add_to_playlist(&mut self, playlist: Playlist) {
        if self.playlist_write_pending || !self.playlist_writable(&playlist) {
            return;
        }
        let Some(PlaylistDialog::Add(tracks)) = &self.playlist_dialog else {
            return;
        };
        let tracks = tracks.clone();
        if let Some(server) = self.server.clone() {
            self.playlist_write_pending = true;
            self.playlist_error = None;
            self.playlist_work(move || {
                let id = playlist.id;
                let result = server
                    .update_playlist(
                        &id,
                        &PlaylistUpdate {
                            song_ids_to_add: tracks.iter().map(|t| t.id.clone()).collect(),
                            ..Default::default()
                        },
                    )
                    .and_then(|_| server.playlist(&id))
                    .map(Some)
                    .map_err(|e| e.to_string());
                Reply::PlaylistWritten {
                    id: Some(id),
                    result,
                }
            });
        } else {
            if let Some(p) = self
                .library
                .playlists
                .iter_mut()
                .find(|p| p.id == playlist.id)
            {
                p.tracks.extend(tracks);
                p.song_count = p.tracks.len() as u32;
                p.duration = p.tracks.iter().map(|t| t.duration).sum();
            }
            self.playlist_dialog = None;
            self.message("Added to demo playlist", false);
        }
    }
    pub fn save_playlist_dialog(&mut self, cx: &mut Context<Self>) {
        if self.playlist_write_pending {
            return;
        }
        let name = self.playlist_name.read(cx).content.trim().to_owned();
        if name.is_empty() {
            self.playlist_error = Some("Enter a playlist name.".into());
            return;
        }
        let comment = self.playlist_comment.read(cx).content.to_string();
        let (id, tracks, original) = match &self.playlist_dialog {
            Some(PlaylistDialog::New(tracks)) => (None, tracks.clone(), None),
            Some(PlaylistDialog::Edit(playlist)) => (
                Some(playlist.id.clone()),
                playlist.tracks.clone(),
                Some((**playlist).clone()),
            ),
            _ => return,
        };
        if let Some(server) = self.server.clone() {
            self.playlist_write_pending = true;
            self.playlist_error = None;
            self.playlist_work(move || {
                let result = (|| -> anyhow::Result<Playlist> {
                    if let Some(id) = &id {
                        if let Some(original) = &original {
                            let current = server.playlist(id)?;
                            anyhow::ensure!(current.name == original.name && current.comment == original.comment, "This playlist changed on the server while you were editing. Close the draft, refresh the playlist, and reopen the editor");
                        }
                        server.update_playlist(
                            id,
                            &PlaylistUpdate {
                                name: Some(name),
                                comment: Some(comment),
                                ..Default::default()
                            },
                        )?;
                        server.playlist(id)
                    } else {
                        server.create_playlist(
                            &name,
                            &tracks.iter().map(|t| t.id.clone()).collect::<Vec<_>>(),
                        )
                    }
                })()
                .map(Some)
                .map_err(|e| e.to_string());
                Reply::PlaylistWritten { id, result }
            });
        } else {
            let id = id.unwrap_or_else(|| format!("demo-playlist-{}", crate::session::now()));
            let playlist = if let Some(original) = original {
                Playlist {
                    name,
                    comment,
                    ..original
                }
            } else {
                Playlist {
                    id: id.clone(),
                    name,
                    comment,
                    song_count: tracks.len() as u32,
                    duration: tracks.iter().map(|t| t.duration).sum(),
                    tracks,
                    ..Default::default()
                }
            };
            self.library.playlists.retain(|p| p.id != id);
            self.library.playlists.push(playlist);
            self.playlist_dialog = None;
            self.navigate(Page::Playlist(id), cx);
            self.message("Demo playlist saved for this session", false);
        }
    }
    pub fn remove_playlist_track(&mut self, target: PlaylistRemoval, cx: &mut Context<Self>) {
        if self.playlist_write_pending {
            self.message("A playlist update is still in progress. Please wait.", true);
            return;
        }
        let Some(playlist) = self
            .library
            .playlists
            .iter()
            .find(|p| p.id == target.playlist_id)
        else {
            return;
        };
        if !self.playlist_writable(playlist) {
            self.message("This playlist is read-only.", true);
            return;
        }
        if !target.matches(playlist) {
            self.message(
                "This playlist changed. Reopen the song menu and try again.",
                true,
            );
            return;
        }
        if let Some(server) = self.server.clone() {
            self.playlist_write_pending = true;
            self.playlist_work(move || {
                let id = target.playlist_id.clone();
                let result = (|| -> anyhow::Result<Playlist> {
                    let current = server.playlist(&id)?;
                    anyhow::ensure!(
                        target.matches(&current),
                        "This playlist changed on the server. Refresh it and reopen the song menu"
                    );
                    server.update_playlist(
                        &id,
                        &PlaylistUpdate {
                            song_indices_to_remove: vec![target.index],
                            ..Default::default()
                        },
                    )?;
                    server.playlist(&id)
                })()
                .map_err(|e| e.to_string());
                Reply::PlaylistTrackRemoved { id, result }
            });
        } else {
            if let Some(playlist) = self
                .library
                .playlists
                .iter_mut()
                .find(|p| p.id == target.playlist_id)
            {
                target.apply(playlist);
            }
            self.message("Removed from this demo playlist", false);
            cx.notify();
        }
    }
    pub fn move_queue_entry(&mut self, from: usize, to: usize) {
        if from >= self.queue.tracks.len() || to >= self.queue.tracks.len() || from == to {
            return;
        }
        let track = self.queue.tracks.remove(from);
        self.queue.tracks.insert(to, track);
        if let Some(current) = self.queue.current {
            self.queue.current = Some(if current == from {
                to
            } else if from < current && to >= current {
                current - 1
            } else if from > current && to <= current {
                current + 1
            } else {
                current
            });
        }
        self.queue_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn playlist() -> Playlist {
        Playlist {
            id: "p".into(),
            tracks: ["a", "b", "a", "c"]
                .into_iter()
                .map(|id| Track {
                    id: id.into(),
                    duration: 60,
                    ..Default::default()
                })
                .collect(),
            song_count: 4,
            duration: 240,
            ..Default::default()
        }
    }
    #[test]
    fn removing_one_duplicate_keeps_the_other_occurrence_and_updates_totals() {
        let mut p = playlist();
        let target = PlaylistRemoval::new(&p, 2).unwrap();
        assert!(target.apply(&mut p));
        assert_eq!(
            p.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(p.song_count, 3);
        assert_eq!(p.duration, 180);
    }
    #[test]
    fn stale_or_wrong_playlist_order_cannot_remove_a_different_occurrence() {
        let mut p = playlist();
        let target = PlaylistRemoval::new(&p, 2).unwrap();
        p.tracks.swap(1, 2);
        assert!(!target.apply(&mut p));
        assert_eq!(p.tracks.len(), 4);
        let mut other = playlist();
        other.id = "other".into();
        assert!(!target.apply(&mut other));
        assert!(PlaylistRemoval::new(&other, 100).is_none());
    }
    #[test]
    fn details_changes_do_not_invalidate_a_song_removal_snapshot() {
        let mut p = playlist();
        let target = PlaylistRemoval::new(&p, 1).unwrap();
        p.name = "Renamed".into();
        p.comment = "Updated description".into();
        assert!(target.apply(&mut p));
        assert_eq!(p.name, "Renamed");
        assert_eq!(p.comment, "Updated description");
    }
    #[test]
    fn natural_collection_labels() {
        assert_eq!(collection_duration(25023), "6 hr 57 min");
        assert_eq!(counted(1, "album"), "1 album");
        assert_eq!(counted(2, "song"), "2 songs");
    }
    #[test]
    fn filtering_and_sorting_keep_the_original_duplicate_positions() {
        let mut p = playlist();
        for (index, track) in p.tracks.iter_mut().enumerate() {
            track.title = ["Zulu", "Alpha", "Zulu", "Middle"][index].into();
            track.duration = [40, 10, 20, 30][index];
        }
        let rows = collection_rows(&p.tracks, "ZULU", 3);
        assert_eq!(
            rows.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            [2, 0]
        );
        let target = PlaylistRemoval::new(&p, rows[0].0).unwrap();
        assert!(target.apply(&mut p));
        assert_eq!(p.tracks[0].duration, 40);
        assert_eq!(
            p.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
    }
}
