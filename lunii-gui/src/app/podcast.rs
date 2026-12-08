//! The Podcasts view: the followed podcasts (their feeds loaded in the
//! background), the episodes of the selected one and their import.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use std::rc::Rc;

use lunii_core::Level;
use lunii_core::podcast::{self, Podcast, SavedPodcast, SearchResult};
use slint::{Model as _, ModelRc, VecModel};
use uuid::Uuid;

use super::{App, decode_image, format_duration, sink};
use crate::i18n::{tr, trf};
use crate::tickets::{Ticket, Topic};
use crate::worker::{self, Task};
use crate::{DialogKind, EpisodeRow, FollowedRow, PodcastResult};

/// No device opened: no followed podcasts.
const NO_DEVICE: &str = "Connect a storyteller: the followed podcasts are kept on it.";

/// Setting: the search shows all podcasts, not only children's ones.
const SEARCH_ALL_SETTING: &str = "podcast_search_all";

/// The podcast displayed, with what is already on the device.
pub struct PodcastView {
    pub podcast: Podcast,
    /// episodes already in the album
    pub imported: HashSet<String>,
    /// episodes already on the device as stories of their own
    pub stories: HashSet<String>,
    /// episodes of the album whose track is known (`album.json` on the
    /// device: by episode, or by title for albums imported before): they can
    /// be removed
    pub album_removable: HashSet<String>,
    /// episodes on the device unchecked: to remove
    pub removed: HashSet<usize>,
}

#[derive(Default)]
pub(super) struct Podcasts {
    followed: Vec<SavedPodcast>,
    /// feeds by address: `None` while loading
    feeds: HashMap<String, Option<Result<Podcast, String>>>,
    /// "Add a podcast" dialog
    add: AddDialog,
    /// podcast being unfollowed, with its album or stories on the device
    unfollow: Option<(SavedPodcast, Vec<String>)>,
    /// podcast of the selection dialog, and its selected episodes
    pub(super) selection: Option<(Box<PodcastView>, HashSet<usize>)>,
    /// the removal confirmed is the one of podcast episodes, not of the
    /// selected stories
    pub(super) confirm_removal: bool,
    /// import running: its podcast (address) and the episode being
    /// imported (guid)
    importing: Option<(String, Option<String>)>,
}

/// "Add a podcast" dialog: a search (several results) or an address (one).
#[derive(Default)]
struct AddDialog {
    /// search results (empty for an address); their covers keep coming once
    /// one is chosen (`Topic::PodcastSearch`, while a feed is checked with
    /// `Topic::PodcastCheck`)
    results: Vec<SearchResult>,
    /// rows displayed
    rows: Rc<VecModel<PodcastResult>>,
    /// feed checked, followed by "Follow"
    podcast: Option<Podcast>,
}

impl App {
    /// The Podcasts view is shown: followed podcasts reloaded, their feeds
    /// loaded once.
    pub(super) fn podcasts_show(&self) {
        let followed = self
            .podcast_root()
            .map(|root| podcast::saved_podcasts(&root))
            .unwrap_or_default();
        let to_load: Vec<String> = {
            let mut st = self.state.borrow_mut();
            let p = &mut st.podcasts;
            let urls: Vec<String> = followed
                .iter()
                .map(|f| f.feed_url.clone())
                .filter(|u| !p.feeds.contains_key(u))
                .collect();
            for u in &urls {
                p.feeds.insert(u.clone(), None);
            }
            p.followed = followed;
            urls
        };
        for url in to_load {
            worker::fetch_feed(url, sink());
        }
        let current = self.ui().get_podcast_current();
        if current >= self.state.borrow().podcasts.followed.len() as i32 {
            self.ui().set_podcast_current(-1);
        }
        self.rebuild_followed();
        self.podcast_show_current();
    }

    /// Ctrl+P: the Podcasts view, with the dialog adding a podcast.
    pub(super) fn podcasts_add_from_menu(&self) {
        let ui = self.ui();
        if ui.get_view() != 1 {
            ui.set_view(1);
            self.podcasts_show();
        }
        self.podcast_add_open();
    }

    /// Root of the opened device, where the followed podcasts are kept.
    fn podcast_root(&self) -> Option<PathBuf> {
        let st = self.state.borrow();
        st.devices.info.as_ref().map(|d| d.mount.clone())
    }

    /// The followed podcast selected in the list.
    fn podcast_current(&self) -> Option<SavedPodcast> {
        let index = usize::try_from(self.ui().get_podcast_current()).ok()?;
        self.state.borrow().podcasts.followed.get(index).cloned()
    }

    fn album_on_device(&self, uuid: &Uuid) -> bool {
        self.state
            .borrow()
            .list
            .stories
            .iter()
            .any(|s| s.uuid == *uuid && s.album)
    }

    /// Episodes in the album of `podcast` on the device: as its `album.json`
    /// records them, or as the `podcasts.json` of the device remembers them
    /// (albums imported before); and those whose track is known on the
    /// device, that can be removed.
    fn album_episodes(&self, podcast: &Podcast) -> (HashSet<String>, HashSet<String>) {
        let uuid = podcast.album_uuid();
        let info = self
            .state
            .borrow()
            .list
            .stories
            .iter()
            .find(|s| s.uuid == uuid)
            .and_then(|s| s.album_info.clone());
        let recorded = || {
            self.podcast_root()
                .map(|root| podcast::imported_episodes(&root, &uuid))
                .unwrap_or_default()
        };
        let Some(info) = info else {
            return (recorded(), HashSet::new());
        };
        if let Some(episodes) = podcast::album_episodes(&info) {
            return (episodes.clone(), episodes);
        }
        // imported before the episodes were recorded on the device: their
        // tracks found by title
        let by_title: HashSet<String> = podcast
            .episodes
            .iter()
            .filter(|e| info.tracks.contains(&e.title))
            .map(|e| e.guid.clone())
            .collect();
        let mut imported = recorded();
        imported.extend(by_title.iter().cloned());
        (imported, by_title)
    }

    /// The device just opened: the podcasts of its albums followed if they
    /// are not known yet, and the Podcasts view brought up to date.
    pub(super) fn follow_device_podcasts(&self) {
        let Some(root) = self.podcast_root() else {
            return;
        };
        let found: Vec<(lunii_core::album::meta::PodcastSource, String)> = self
            .state
            .borrow()
            .list
            .stories
            .iter()
            .filter_map(|s| Some((s.album_info.as_ref()?.podcast.clone()?, s.name.clone())))
            .collect();
        for (source, title) in found {
            match podcast::follow_album(&root, &source, &title) {
                Ok(true) => {
                    self.log(
                        lunii_core::Level::Info,
                        &trf("Podcast found on the device, followed: {}", &[&title]),
                    );
                }
                Ok(false) => {}
                Err(e) => self.log(lunii_core::Level::Warn, &format!("{e:#}")),
            }
        }
        self.podcasts_refresh_device();
    }

    /// Episodes of `podcast` on the device as stories of their own.
    fn episodes_as_stories(&self, podcast: &Podcast) -> HashSet<String> {
        let st = self.state.borrow();
        let on_device: HashSet<Uuid> = st.list.stories.iter().map(|s| s.uuid).collect();
        podcast
            .episodes
            .iter()
            .filter(|e| on_device.contains(&podcast.episode_uuid(e)))
            .map(|e| e.guid.clone())
            .collect()
    }

    fn rebuild_followed(&self) {
        let rows: Vec<FollowedRow> = {
            let st = self.state.borrow();
            st.podcasts
                .followed
                .iter()
                .map(|f| {
                    let info = match st.podcasts.feeds.get(&f.feed_url) {
                        Some(Some(Ok(p))) => self.feed_info(p),
                        Some(Some(Err(_))) => format!("⚠ {}", tr("Unavailable")),
                        _ => tr("Loading..."),
                    };
                    FollowedRow {
                        title: f.title.as_str().into(),
                        info: info.into(),
                    }
                })
                .collect()
        };
        self.ui()
            .set_podcast_followed(ModelRc::new(slint::VecModel::from(rows)));
    }

    /// Line under a followed podcast: its number of episodes, and how many
    /// are on the device (in its album, or as stories).
    fn feed_info(&self, p: &Podcast) -> String {
        let count = trf("{} episodes", &[&p.episodes.len().to_string()]);
        let in_album = if self.album_on_device(&p.album_uuid()) {
            self.album_episodes(p).0.len()
        } else {
            0
        };
        match in_album + self.episodes_as_stories(p).len() {
            0 => count,
            n => format!("{} · {count}", trf("{} on the device", &[&n.to_string()])),
        }
    }

    pub(super) fn podcast_select(&self, index: i32) {
        self.ui().set_podcast_current(index);
        self.podcast_show_current();
    }

    /// Displays the episodes of the selected podcast (or its state).
    fn podcast_show_current(&self) {
        let ui = self.ui();
        // set again with the header, once the feed is loaded
        ui.set_podcast_page("".into());
        let entry = self.podcast_current();
        let feed = entry.as_ref().and_then(|entry| {
            let st = self.state.borrow();
            st.podcasts.feeds.get(&entry.feed_url).cloned().flatten()
        });
        ui.set_podcast_loading(entry.is_some() && feed.is_none());
        match (entry, feed) {
            (None, _) => self.state.borrow_mut().podcasts.selection = None,
            (Some(entry), None) => {
                ui.set_podcast_header(entry.title.into());
                self.state.borrow_mut().podcasts.selection = None;
            }
            (Some(entry), Some(Err(e))) => {
                ui.set_podcast_header(format!("🛑 {} : {e}", entry.title).into());
                self.state.borrow_mut().podcasts.selection = None;
            }
            (Some(_), Some(Ok(p))) => {
                let mut view = self.podcast_view(p);
                let mut st = self.state.borrow_mut();
                // same podcast: the selection is kept
                let selected = match st.podcasts.selection.take() {
                    Some((old, selected)) if old.podcast.feed_url == view.podcast.feed_url => {
                        view.removed = old.removed;
                        selected
                    }
                    _ => {
                        ui.set_podcast_mode(0);
                        ui.set_podcast_filter("".into());
                        HashSet::new()
                    }
                };
                st.podcasts.selection = Some((Box::new(view), selected));
                drop(st);
                self.podcast_mode_changed();
                return;
            }
        }
        self.rebuild_podcast_rows();
    }

    /// What of `podcast` is on the device.
    fn podcast_view(&self, podcast: Podcast) -> PodcastView {
        let uuid = podcast.album_uuid();
        let stories = self.episodes_as_stories(&podcast);
        let (imported, album_removable) = if self.album_on_device(&uuid) {
            self.album_episodes(&podcast)
        } else {
            (HashSet::new(), HashSet::new())
        };
        PodcastView {
            imported,
            stories,
            album_removable,
            removed: HashSet::new(),
            podcast,
        }
    }

    /// ↻: the feed of the selected podcast loaded again.
    pub(super) fn podcast_refresh(&self) {
        let Some(entry) = self.podcast_current() else {
            return;
        };
        let url = entry.feed_url;
        self.state
            .borrow_mut()
            .podcasts
            .feeds
            .insert(url.clone(), None);
        worker::fetch_feed(url, sink());
        self.rebuild_followed();
        self.podcast_show_current();
    }

    pub(super) fn feed_loaded(&self, url: String, result: Result<Box<Podcast>, String>) {
        self.state
            .borrow_mut()
            .podcasts
            .feeds
            .insert(url.clone(), Some(result.map(|p| *p)));
        self.rebuild_followed();
        if self.podcast_current().is_some_and(|f| f.feed_url == url) {
            self.podcast_show_current();
        }
    }

    // ------------------------------------------------------------ add dialog

    /// "+": the dialog adding a podcast, empty.
    pub(super) fn podcast_add_open(&self) {
        let ui = self.ui();
        if self.podcast_root().is_none() {
            self.status(&format!("🛑 {}", tr(NO_DEVICE)));
            return;
        }
        let rows = {
            let mut st = self.state.borrow_mut();
            st.tickets.issue(Topic::PodcastSearch);
            st.tickets.issue(Topic::PodcastCheck);
            let add = &mut st.podcasts.add;
            add.results.clear();
            add.podcast = None;
            add.rows.set_vec(Vec::new());
            add.rows.clone()
        };
        ui.set_podcast_add_results(ModelRc::from(rows));
        ui.set_podcast_add_query("".into());
        ui.set_podcast_add_kids_only(!lunii_core::settings::get_bool(SEARCH_ALL_SETTING));
        ui.set_podcast_add_selected(-1);
        ui.set_podcast_add_working(false);
        ui.set_podcast_add_can_follow(false);
        self.podcast_add_message("", false);
        ui.set_dialog(DialogKind::AddPodcast);
    }

    fn podcast_add_message(&self, message: &str, error: bool) {
        let ui = self.ui();
        ui.set_podcast_add_message(message.into());
        ui.set_podcast_add_error(error);
    }

    /// A new request of `topic`: the answers of the previous ones will be
    /// ignored, and so will be those of a feed being checked.
    fn podcast_add_request(&self, topic: Topic) -> Ticket {
        let mut st = self.state.borrow_mut();
        st.podcasts.add.podcast = None;
        let check = st.tickets.issue(Topic::PodcastCheck);
        if topic == Topic::PodcastCheck {
            check
        } else {
            st.tickets.issue(topic)
        }
    }

    /// Enter / 🔍: an address is loaded, words are searched.
    pub(super) fn podcast_add_submit(&self) {
        let ui = self.ui();
        let query = ui.get_podcast_add_query().trim().to_string();
        if query.is_empty() {
            return;
        }
        // the results shown are replaced (their covers no longer wanted)
        let search = self.podcast_add_request(Topic::PodcastSearch);
        {
            let mut st = self.state.borrow_mut();
            st.podcasts.add.results.clear();
            st.podcasts.add.rows.set_vec(Vec::new());
        }
        ui.set_podcast_add_selected(-1);
        ui.set_podcast_add_can_follow(false);
        ui.set_podcast_add_working(true);
        if podcast::is_address(&query) {
            self.podcast_add_message(&tr("Checking the address..."), false);
            let check = self.state.borrow().tickets.current(Topic::PodcastCheck);
            worker::check_feed(check, query, true, self.podcast_root(), sink());
        } else {
            self.podcast_add_message(&tr("Searching..."), false);
            let kids_only = ui.get_podcast_add_kids_only();
            worker::search_podcasts(search, query, store_country(), kids_only, sink());
        }
    }

    /// "Children's podcasts only" toggled: kept, and the search done again.
    pub(super) fn podcast_add_kids_toggled(&self) {
        let ui = self.ui();
        let all = !ui.get_podcast_add_kids_only();
        if let Err(e) = lunii_core::settings::set_bool(SEARCH_ALL_SETTING, all) {
            self.log(Level::Warn, &format!("{e:#}"));
        }
        let query = ui.get_podcast_add_query();
        if !query.trim().is_empty() && !podcast::is_address(&query) {
            self.podcast_add_submit();
        }
    }

    pub(super) fn podcast_add_found(
        &self,
        ticket: Ticket,
        results: Result<Vec<SearchResult>, String>,
    ) {
        if !self.is_current(ticket) {
            return;
        }
        self.ui().set_podcast_add_working(false);
        let results = match results {
            Ok(results) => results,
            Err(e) => {
                self.podcast_add_message(&format!("🛑 {e}"), true);
                return;
            }
        };
        if results.is_empty() {
            self.podcast_add_message(&tr("No podcast found"), true);
        } else {
            self.podcast_add_message(&tr("Choose a podcast in the list."), false);
        }
        let rows: Vec<PodcastResult> = results
            .iter()
            .map(|r| {
                let mut info: Vec<String> = r.author.iter().cloned().collect();
                if let Some(n) = r.episodes {
                    info.push(trf("{} episodes", &[&n.to_string()]));
                }
                if r.feed_url.is_none() && r.apple_url.is_none() {
                    info.push(tr("feed not public"));
                }
                PodcastResult {
                    title: r.title.as_str().into(),
                    info: info.join(" · ").into(),
                    image: Default::default(),
                    // no feed in the answer: found from the Apple Podcasts page
                    available: r.feed_url.is_some() || r.apple_url.is_some(),
                }
            })
            .collect();
        let mut st = self.state.borrow_mut();
        st.podcasts.add.rows.set_vec(rows);
        st.podcasts.add.results = results;
    }

    /// A search result clicked: its feed is checked.
    pub(super) fn podcast_add_choose(&self, index: i32) {
        let Some((address, page)) = usize::try_from(index).ok().and_then(|i| {
            self.state
                .borrow()
                .podcasts
                .add
                .results
                .get(i)
                .and_then(|r| {
                    // (address, may be a page or an Apple Podcasts link)
                    r.feed_url
                        .clone()
                        .map(|f| (f, false))
                        .or_else(|| r.apple_url.clone().map(|a| (a, true)))
                })
        }) else {
            return;
        };
        let check = self.podcast_add_request(Topic::PodcastCheck);
        let ui = self.ui();
        ui.set_podcast_add_selected(index);
        ui.set_podcast_add_can_follow(false);
        ui.set_podcast_add_working(true);
        self.podcast_add_message(&tr("Loading..."), false);
        worker::check_feed(check, address, page, self.podcast_root(), sink());
    }

    pub(super) fn podcast_add_checked(&self, ticket: Ticket, result: Result<Box<Podcast>, String>) {
        if !self.is_current(ticket) {
            return;
        }
        let ui = self.ui();
        ui.set_podcast_add_working(false);
        let p = match result {
            Ok(p) => *p,
            Err(e) => {
                self.podcast_add_message(&format!("🛑 {e}"), true);
                return;
            }
        };
        let mut st = self.state.borrow_mut();
        let followed = st
            .podcasts
            .followed
            .iter()
            .any(|f| f.feed_url == p.feed_url);
        let add = &mut st.podcasts.add;
        // an address: the podcast found is the only row
        if add.results.is_empty() {
            let info: Vec<String> = p
                .author
                .iter()
                .cloned()
                .chain([trf("{} episodes", &[&p.episodes.len().to_string()])])
                .collect();
            add.rows.set_vec(vec![PodcastResult {
                title: p.title.as_str().into(),
                info: info.join(" · ").into(),
                image: Default::default(),
                available: true,
            }]);
            ui.set_podcast_add_selected(0);
        }
        let (message, error) = if p.episodes.is_empty() {
            (tr("This feed has no episode with audio"), true)
        } else {
            let mut m = trf(
                "{} : {} episodes",
                &[&p.title, &p.episodes.len().to_string()],
            );
            if followed {
                m.push_str(" · ");
                m.push_str(&tr("already followed"));
            }
            (m, false)
        };
        ui.set_podcast_add_can_follow(!error);
        add.podcast = (!error).then_some(p);
        drop(st);
        self.podcast_add_message(&message, error);
    }

    pub(super) fn podcast_add_artwork(&self, ticket: Ticket, index: usize, data: &[u8]) {
        let st = self.state.borrow();
        let add = &st.podcasts.add;
        // the covers of the results shown, or the one of the podcast at an
        // address (its only row; not the one of a result being checked)
        let wanted = st.tickets.is_current(ticket)
            && match ticket.topic {
                Topic::PodcastSearch => true,
                _ => add.results.is_empty(),
            };
        if !wanted {
            return;
        }
        if let (Some(mut row), Some(image)) = (add.rows.row_data(index), decode_image(data)) {
            row.image = image;
            add.rows.set_row_data(index, row);
        }
    }

    /// "Follow": the podcast checked is followed and selected.
    pub(super) fn podcast_add_follow(&self) {
        let Some(p) = self.state.borrow_mut().podcasts.add.podcast.take() else {
            return;
        };
        let ui = self.ui();
        ui.set_dialog(DialogKind::None);
        let Some(root) = self.podcast_root() else {
            self.status(&format!("🛑 {}", tr(NO_DEVICE)));
            return;
        };
        if let Err(e) = podcast::follow(&root, &p) {
            self.status(&format!("🛑 {e:#}"));
            return;
        }
        let feed_url = p.feed_url.clone();
        self.state
            .borrow_mut()
            .podcasts
            .feeds
            .insert(feed_url.clone(), Some(Ok(p)));
        self.podcasts_show();
        let index = self
            .state
            .borrow()
            .podcasts
            .followed
            .iter()
            .position(|f| f.feed_url == feed_url);
        self.podcast_select(index.map_or(-1, |i| i as i32));
    }

    /// "Unfollow": what of the podcast is on the device is removed or kept,
    /// as asked; nothing on it, the podcast is unfollowed right away.
    pub(super) fn podcast_unfollow(&self) {
        let Some(entry) = self.podcast_current() else {
            return;
        };
        let on_device = self.podcast_stories_on_device(&entry);
        if on_device.is_empty() {
            self.podcast_unfollow_done(&entry);
            return;
        }
        let (uuids, names): (Vec<String>, Vec<String>) = on_device.into_iter().unzip();
        let head = trf("'{}' is on the device :\n", &[&entry.title]);
        self.state.borrow_mut().podcasts.unfollow = Some((entry, uuids));
        self.confirm(
            DialogKind::UnfollowPodcast,
            head,
            &names,
            &tr("\nRemove it from the device too ?"),
        );
    }

    /// The podcast unfollowed after the dialog: its album or stories removed
    /// from the device if `remove`.
    pub(super) fn podcast_unfollow_accepted(&self, remove: bool) {
        let Some((entry, uuids)) = self.state.borrow_mut().podcasts.unfollow.take() else {
            return;
        };
        if !self.podcast_unfollow_done(&entry) {
            return;
        }
        if remove {
            self.launch(Task::Remove { uuids });
        }
    }

    /// Album and stories of `entry` on the device (uuid, name): the stories
    /// of its episodes known once its feed is loaded.
    fn podcast_stories_on_device(&self, entry: &SavedPodcast) -> Vec<(String, String)> {
        let st = self.state.borrow();
        let episodes: HashSet<Uuid> = match st.podcasts.feeds.get(&entry.feed_url) {
            Some(Some(Ok(p))) => p.episodes.iter().map(|e| p.episode_uuid(e)).collect(),
            _ => HashSet::new(),
        };
        st.list
            .stories
            .iter()
            .filter(|s| s.uuid == entry.album || episodes.contains(&s.uuid))
            .map(|s| (s.str_uuid.clone(), s.name.clone()))
            .collect()
    }

    /// `entry` no longer followed: false if it could not be recorded.
    fn podcast_unfollow_done(&self, entry: &SavedPodcast) -> bool {
        let result = match self.podcast_root() {
            Some(root) => podcast::unfollow(&root, &entry.album),
            None => Err(anyhow::anyhow!(tr(NO_DEVICE))),
        };
        if let Err(e) = result {
            self.status(&format!("🛑 {e:#}"));
            return false;
        }
        self.status(&trf("'{}' is no longer followed", &[&entry.title]));
        self.ui().set_podcast_current(-1);
        self.ui().set_podcast_header("".into());
        self.ui().set_podcast_page("".into());
        self.podcasts_show();
        true
    }

    /// The Podcasts view, if it is the one shown, is brought up to date
    /// (view chosen, or what is on the device changed: import, update).
    pub(super) fn podcasts_refresh_device(&self) {
        if self.ui().get_view() == 1 {
            self.podcasts_show();
        }
    }

    pub(super) fn update_podcast_header(&self) {
        let ui = self.ui();
        let st = self.state.borrow();
        let Some((view, _)) = st.podcasts.selection.as_ref() else {
            return;
        };
        let p = &view.podcast;
        ui.set_podcast_header(p.title.as_str().into());
        ui.set_podcast_page(p.page_url.clone().unwrap_or_default().into());
        // on the device, for the import mode chosen
        let present = self.podcast_present(view).len();
        ui.set_podcast_count(
            trf(
                "{} / {} episodes imported",
                &[&present.to_string(), &p.episodes.len().to_string()],
            )
            .into(),
        );
    }

    /// The address of the page of the podcast copied to the clipboard.
    pub(super) fn podcast_copy_page(&self) {
        let page = self.ui().get_podcast_page();
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            let _ = clipboard.set_text(page.as_str());
            self.ui()
                .set_status(tr("Address sent to clipboard.").into());
        }
    }

    /// Episodes already on the device, for the import mode chosen.
    pub(super) fn podcast_present(&self, view: &PodcastView) -> HashSet<String> {
        if self.ui().get_podcast_mode() == 1 {
            view.stories.clone()
        } else {
            view.imported.clone()
        }
    }

    /// The episode `index` on the device can be unchecked, to remove it.
    fn podcast_removable(&self, view: &PodcastView, index: usize) -> bool {
        self.ui().get_podcast_mode() == 1
            || view
                .album_removable
                .contains(&view.podcast.episodes[index].guid)
    }

    pub(super) fn podcast_mode_changed(&self) {
        if let Some((view, selected)) = self.state.borrow_mut().podcasts.selection.as_mut() {
            let present = self.podcast_present(view);
            let episodes = &view.podcast.episodes;
            selected.retain(|&i| !present.contains(&episodes[i].guid));
            let removed: HashSet<usize> = view
                .removed
                .iter()
                .copied()
                .filter(|&i| present.contains(&episodes[i].guid) && self.podcast_removable(view, i))
                .collect();
            view.removed = removed;
        }
        self.update_podcast_header();
        self.rebuild_podcast_rows();
    }

    /// Indexes of the episodes whose title contains the filter, in the order
    /// of the column chosen (newest first by default).
    pub(super) fn podcast_visible(&self) -> Vec<usize> {
        let ui = self.ui();
        let st = self.state.borrow();
        let Some((view, _)) = st.podcasts.selection.as_ref() else {
            return Vec::new();
        };
        let episodes = &view.podcast.episodes;
        let filter = ui.get_podcast_filter().trim().to_lowercase();
        let mut visible: Vec<usize> = (0..episodes.len())
            .rev()
            .filter(|&i| episodes[i].title.to_lowercase().contains(&filter))
            .collect();
        let present = self.podcast_present(view);
        let column = SortColumn::from(ui.get_podcast_sort_column());
        // stable: the same keys stay newest first
        visible.sort_by(|&a, &b| {
            let (ea, eb) = (&episodes[a], &episodes[b]);
            let order = match column {
                SortColumn::Title => ea.title.to_lowercase().cmp(&eb.title.to_lowercase()),
                SortColumn::Duration => ea.duration.cmp(&eb.duration),
                SortColumn::Date => ea.date.cmp(&eb.date).then(a.cmp(&b)),
                SortColumn::Device => present.contains(&ea.guid).cmp(&present.contains(&eb.guid)),
            };
            if ui.get_podcast_sort_ascending() {
                order
            } else {
                order.reverse()
            }
        });
        visible
    }

    pub(super) fn rebuild_podcast_rows(&self) {
        let visible = self.podcast_visible();
        let (rows, count) = {
            let st = self.state.borrow();
            match st.podcasts.selection.as_ref() {
                Some((view, selected)) => {
                    let present = self.podcast_present(view);
                    // the episode being imported, if of this podcast
                    let importing = st
                        .podcasts
                        .importing
                        .as_ref()
                        .filter(|(url, _)| *url == view.podcast.feed_url)
                        .and_then(|(_, guid)| guid.as_deref());
                    (
                        visible
                            .iter()
                            .map(|&i| {
                                let e = &view.podcast.episodes[i];
                                EpisodeRow {
                                    index: i as i32,
                                    title: e.title.clone().into(),
                                    duration: e
                                        .duration
                                        .map(format_duration)
                                        .unwrap_or_default()
                                        .into(),
                                    date: podcast::display_date(&e.date).into(),
                                    checked: selected.contains(&i),
                                    present: present.contains(&e.guid),
                                    removable: self.podcast_removable(view, i),
                                    remove: view.removed.contains(&i),
                                    importing: importing == Some(e.guid.as_str()),
                                }
                            })
                            .collect(),
                        (selected.len(), view.removed.len()),
                    )
                }
                None => (Vec::new(), (0, 0)),
            }
        };
        self.podcast_rows.set_vec(rows);
        self.ui().set_podcast_selected_count(count.0 as i32);
        self.ui().set_podcast_remove_count(count.1 as i32);
    }

    /// An episode checked or unchecked: to import if it is not on the
    /// device, to remove (unchecked) if it is.
    pub(super) fn podcast_toggle(&self, index: usize) {
        if let Some((view, selected)) = self.state.borrow_mut().podcasts.selection.as_mut()
            && let Some(e) = view.podcast.episodes.get(index)
        {
            let set = if !self.podcast_present(view).contains(&e.guid) {
                selected
            } else if self.podcast_removable(view, index) {
                &mut view.removed
            } else {
                return;
            };
            if !set.remove(&index) {
                set.insert(index);
            }
        }
        self.rebuild_podcast_rows();
    }

    /// Selects (or unselects) the displayed episodes not imported yet.
    pub(super) fn podcast_select_all(&self, all: bool) {
        let visible = self.podcast_visible();
        if let Some((view, selected)) = self.state.borrow_mut().podcasts.selection.as_mut() {
            let present = self.podcast_present(view);
            for i in visible {
                if present.contains(&view.podcast.episodes[i].guid) {
                    continue;
                }
                if all {
                    selected.insert(i);
                } else {
                    selected.remove(&i);
                }
            }
        }
        self.rebuild_podcast_rows();
    }

    /// "Import": the episodes unchecked removed after a confirmation, then
    /// the checked ones imported.
    pub(super) fn podcast_apply(&self) {
        let titles: Vec<String> = {
            let st = self.state.borrow();
            let Some((view, _)) = st.podcasts.selection.as_ref() else {
                return;
            };
            let mut indexes: Vec<usize> = view.removed.iter().copied().collect();
            indexes.sort();
            indexes
                .iter()
                .map(|&i| view.podcast.episodes[i].title.clone())
                .collect()
        };
        if titles.is_empty() {
            self.podcast_import();
            return;
        }
        self.state.borrow_mut().podcasts.confirm_removal = true;
        self.confirm(
            DialogKind::ConfirmRemove,
            trf(
                "You are requesting to remove from the device {} episode(s) :\n",
                &[&titles.len().to_string()],
            ),
            &titles,
            &tr("\nDo you want to proceed ?"),
        );
    }

    pub(super) fn podcast_import(&self) {
        let Some((podcast, episodes, remove)) = self
            .state
            .borrow_mut()
            .podcasts
            .selection
            .as_mut()
            .map(|(view, selected)| {
                // chronological order in the album; the episodes stay
                // checked, until imported (or removed)
                let pick = |set: &HashSet<usize>| {
                    let mut indexes: Vec<usize> = set.iter().copied().collect();
                    indexes.sort();
                    indexes
                        .iter()
                        .map(|&i| view.podcast.episodes[i].clone())
                        .collect::<Vec<_>>()
                };
                let episodes = pick(selected);
                let remove = pick(&view.removed);
                (view.podcast.clone(), episodes, remove)
            })
        else {
            return;
        };
        if episodes.is_empty() && remove.is_empty() {
            return;
        }
        // followed from now on (imported as stories: not recorded otherwise)
        if let Some(root) = self.podcast_root() {
            let _ = podcast::follow(&root, &podcast);
        }
        self.state.borrow_mut().podcasts.importing = Some((podcast.feed_url.clone(), None));
        self.status(&if episodes.is_empty() {
            tr("Removing episodes...")
        } else {
            tr("Importing podcast...")
        });
        self.show_log();
        let update_size = self.ui().get_show_size();
        let as_stories = self.ui().get_podcast_mode() == 1;
        self.launch(Task::ImportPodcast {
            podcast: Box::new(podcast),
            episodes,
            remove,
            as_stories,
            update_size,
        });
    }

    /// The episode being imported (`None`: the import is over).
    pub(super) fn podcast_importing(&self, guid: Option<String>) {
        {
            let mut st = self.state.borrow_mut();
            match (st.podcasts.importing.as_mut(), guid) {
                (Some((_, current)), Some(guid)) => *current = Some(guid),
                (_, None) => st.podcasts.importing = None,
                (None, Some(_)) => return,
            }
        }
        self.rebuild_podcast_rows();
    }

    /// An episode imported: on the device from now on, no longer checked.
    pub(super) fn podcast_episode_imported(&self, guid: &str) {
        {
            let mut st = self.state.borrow_mut();
            let podcasts = &mut st.podcasts;
            let Some((url, current)) = podcasts.importing.as_mut() else {
                return;
            };
            *current = None;
            let Some((view, selected)) = podcasts.selection.as_mut() else {
                return;
            };
            if view.podcast.feed_url != *url {
                return;
            }
            let Some(index) = view.podcast.episodes.iter().position(|e| e.guid == guid) else {
                return;
            };
            selected.remove(&index);
            if self.ui().get_podcast_mode() == 1 {
                view.stories.insert(guid.to_owned());
            } else {
                view.imported.insert(guid.to_owned());
                view.album_removable.insert(guid.to_owned());
            }
        }
        self.update_podcast_header();
        self.rebuild_podcast_rows();
    }
}

/// Column the episodes are sorted by (`sort-column` of the view).
enum SortColumn {
    Title,
    Duration,
    Date,
    Device,
}

impl From<i32> for SortColumn {
    fn from(column: i32) -> Self {
        match column {
            0 => Self::Title,
            1 => Self::Duration,
            3 => Self::Device,
            _ => Self::Date,
        }
    }
}

/// Apple Podcasts catalog searched: the region of the user locale (`fr_FR`,
/// `fr-CA`), or `fr` / `us` from the language.
fn store_country() -> String {
    country_of(&crate::i18n::system_language())
}

fn country_of(locale: &str) -> String {
    let mut parts = locale.split(['-', '_', '.', '@']);
    let language = parts.next().unwrap_or("").to_ascii_lowercase();
    match parts.next() {
        Some(region) if region.len() == 2 && region.bytes().all(|b| b.is_ascii_alphabetic()) => {
            region.to_ascii_lowercase()
        }
        _ if language == "fr" => "fr".into(),
        _ => "us".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_store_country() {
        assert_eq!(country_of("fr_FR.UTF-8"), "fr");
        assert_eq!(country_of("fr-CA"), "ca");
        assert_eq!(country_of("fr"), "fr");
        assert_eq!(country_of("en_GB"), "gb");
        assert_eq!(country_of("en"), "us");
        assert_eq!(country_of("C"), "us");
    }

    #[test]
    fn durations() {
        assert_eq!(format_duration(10), "1 min");
        assert_eq!(format_duration(200), "3 min");
        assert_eq!(format_duration(8 * 60), "8 min");
        assert_eq!(format_duration(3723), "1 h 02");
        assert_eq!(format_duration(3600 + 30 * 60), "1 h 30");
    }
}
