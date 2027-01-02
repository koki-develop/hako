//! What the launcher lists, whatever kind each item is: finding them by what
//! was typed, in one order, and running the one picked. The apps are one
//! source of items; each source says what its items are and how one is run.
//!
//! An item is known by its id, "<kind>:<key>": the kind names its source and
//! the key tells it apart there (an app's key is its path). The page passes
//! ids back as they came and reads nothing in them. Sources record the keys of
//! the items they run, and the ids of the items opened are kept to order items
//! by use (usage.rs), so a key never holds what the user typed or the content
//! they work with (the text on the clipboard, say).

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::base::permissions::{self, Permission};
use crate::base::{ai, hotkey, launcher};
use crate::support::calculation::{self, Reading};
use crate::support::keyboard;
use crate::support::search::{self, Rank, Searchable};
use crate::support::system::on_main_thread;
use crate::support::usage::{self, Usage};

/// Tells the webview the items of a source have changed, or the hotkey of one, so it
/// searches again with what is typed.
const CHANGED_EVENT: &str = "items-changed";

/// Where items of one kind come from, and what running one does.
pub trait Source: Send + Sync {
    /// The kind of its items, the part of their ids before the first ':'.
    fn kind(&self) -> &'static str;

    /// Its items as they are now, and whether it has listed them yet.
    fn listed(&self) -> Listed;

    /// Whether all its items are listed when nothing is typed, after the ones
    /// used lately. A source whose items are not leaves this out: then only
    /// its items used lately are.
    fn listed_when_empty(&self) -> bool {
        false
    }

    /// Whether the launcher waits to show at all until this source has listed its
    /// items. One that takes long and that few people start Hako for says no: its
    /// items then join the others later, but never among rows the user looks at
    /// and typed nothing new for, which would move under their hands.
    fn is_waited_for(&self) -> bool {
        true
    }

    /// Brings its items up to date, which the launcher asks for each time it
    /// is shown and each time the look of the Mac changes (light or dark, the
    /// icon style), and calls [`changed`] when they have changed. Called on
    /// the main thread. A source whose items do not change on their own
    /// leaves this out.
    fn refresh(&self, _app: &AppHandle) {}

    /// Runs its item with `key`. The source records its own failures; the
    /// outcome goes to the page as it is.
    fn run(&self, app: &AppHandle, key: &str) -> Outcome;

    /// Whether anything else can be done with its items, which the page shows
    /// before it asks what, or they can have a hotkey. It is asked with each search, for
    /// the kind and not for each item. A source whose items can only be run leaves this out.
    fn has_actions(&self) -> bool {
        false
    }

    /// What else can be done with its item with `key` now, in the order the
    /// page lists it. Called on the main thread, where [`Source::has_actions`] says
    /// that there is anything.
    fn actions(&self, _key: &str) -> Vec<Action> {
        Vec::new()
    }

    /// Does `action` with its item with `key`, one that [`Source::actions`]
    /// gave a moment ago. The source records its own failures, and opens the window
    /// with what the action needs of the user where that is not given.
    fn act(&self, _app: &AppHandle, _key: &str, action: Action) -> Outcome {
        Outcome::now(Err(format!(
            "items of kind {} have no {action:?}",
            self.kind()
        )))
    }
}

/// What can be done with an item besides running it. The page has the names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Quit,
    ForceQuit,
    /// Asks first, on a screen of its own.
    Uninstall,
    /// The same, for an extension, which is a folder of the user's own.
    UninstallExtension,
    /// Opens the settings of Hako at the page of what the item is of.
    OpenSettings,
}

impl Action {
    /// What the user has to give Hako for it.
    pub fn needs(self) -> &'static [Permission] {
        match self {
            Action::Quit
            | Action::ForceQuit
            | Action::UninstallExtension
            | Action::OpenSettings => &[],
            Action::Uninstall => &[Permission::ControlFinder],
        }
    }
}

/// An action as the page lists it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Offer {
    action: Action,
    /// Whether the user gave what it needs, as macOS said last.
    permitted: bool,
}

/// The items of a source as they are now, and whether the source has listed
/// them at least once: a source that finds its items in the background has
/// none until then, which is not the same as having none to list. Both come
/// from one reading, so they cannot disagree.
pub struct Listed {
    pub items: Arc<[Item]>,
    pub complete: bool,
}

impl Listed {
    /// Items the source has listed.
    pub fn complete(items: Arc<[Item]>) -> Listed {
        Listed {
            items,
            complete: true,
        }
    }

    /// What the source has before it has listed its items: none.
    pub fn not_yet() -> Listed {
        Listed {
            items: Arc::new([]),
            complete: false,
        }
    }
}

/// How running an item ended: known at once, or reported by its source once
/// the run is over, which for an app is when macOS says.
pub struct Outcome(Receiver<Result<Ran, String>>);

/// Where a source reports how a run it started ended.
pub struct Report(Sender<Result<Ran, String>>);

/// What came of a run that did not fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ran {
    Done,
    /// Nothing, which the user was told or saw. It is no use of the item.
    Nothing,
}

impl Outcome {
    /// An outcome known at once.
    pub fn now(result: Result<(), String>) -> Outcome {
        let (outcome, report) = Outcome::later();
        report.send(result);
        outcome
    }

    /// An outcome its source reports later, through the report.
    pub fn later() -> (Outcome, Report) {
        let (report, outcome) = mpsc::channel();
        (Outcome(outcome), Report(report))
    }

    /// Waits for the outcome on a thread kept for waiting, so neither the
    /// main thread nor the async runtime's threads are held up. A run whose
    /// report is dropped unsent has failed.
    async fn wait(self) -> Result<Ran, String> {
        let Outcome(outcome) = self;
        tauri::async_runtime::spawn_blocking(move || outcome.recv())
            .await
            .map_err(|error| format!("waiting for a run failed: {error}"))?
            .map_err(|_| "the run ended without saying how".to_owned())?
    }
}

impl Report {
    pub fn send(self, result: Result<(), String>) {
        self.end(result.map(|()| Ran::Done));
    }

    /// Nothing came of the run, though nothing failed.
    pub fn send_nothing(self) {
        self.end(Ok(Ran::Nothing));
    }

    fn end(self, ran: Result<Ran, String>) {
        // Nobody may be waiting any more, and nothing else needs it.
        let _ = self.0.send(ran);
    }
}

/// Something the launcher lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    id: String,
    /// The name shown for it.
    name: String,
    /// Where it is, shown after its name, when the name alone does not say.
    place: Option<String>,
    /// The names it is found by, made with [`search::key`].
    keys: Vec<String>,
    /// The words it is found by besides, made the same way.
    words: Vec<String>,
    rank: Rank,
    /// The address the page asks for its icon at.
    icon: String,
    /// The permissions it cannot run without.
    needed: &'static [Permission],
    /// Whether it is of an AI feature, and cannot run while they are off.
    of_ai: bool,
    /// Whether it opens as it is run, or something is done at once.
    opens: bool,
}

impl Item {
    /// The item of `kind` that its source knows by `key`, shown as `name` and
    /// also found by `other_names`.
    pub fn new(kind: &str, key: &str, name: String, other_names: &[String], icon: String) -> Item {
        let mut keys = Vec::new();
        for found_by in std::iter::once(&name)
            .chain(other_names)
            .map(|name| search::key(name))
        {
            if !keys.contains(&found_by) {
                keys.push(found_by);
            }
        }
        Item {
            id: id(kind, key),
            name,
            place: None,
            keys,
            words: Vec::new(),
            rank: Rank::First,
            icon,
            needed: &[],
            of_ai: false,
            opens: true,
        }
    }

    /// The same item, shown as `name`, which it is not found by.
    pub fn shown_as(self, name: String) -> Item {
        Item { name, ..self }
    }

    /// The same item, shown with where it is.
    pub fn at(self, place: String) -> Item {
        Item {
            place: Some(place),
            ..self
        }
    }

    /// The same item, also found by words it is not called by.
    pub fn found_by(self, words: &[String]) -> Item {
        Item {
            words: words.iter().map(|word| search::key(word)).collect(),
            ..self
        }
    }

    /// The same item, further down the list.
    pub fn ranked(self, rank: Rank) -> Item {
        Item { rank, ..self }
    }

    /// The same item, which cannot run without these permissions. While one is
    /// missing the list says so, and running it leads to where they are given.
    pub fn needing(self, needed: &'static [Permission]) -> Item {
        Item { needed, ..self }
    }

    /// The same item, of an AI feature ([`ai`]). While they are off the list says so, and
    /// running it has the user asked.
    pub fn of_ai(self) -> Item {
        Item {
            of_ai: true,
            ..self
        }
    }

    /// The same item, which does something at once and does not open.
    pub fn done_at_once(self) -> Item {
        Item {
            opens: false,
            ..self
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// What its source knows it by.
    pub fn key(&self) -> &str {
        self.id.split_once(':').map_or("", |(_, key)| key)
    }

    pub fn icon(&self) -> &str {
        &self.icon
    }

    #[cfg(test)]
    pub fn place(&self) -> Option<&str> {
        self.place.as_deref()
    }
}

impl Searchable for Item {
    fn name(&self) -> &str {
        &self.name
    }
    fn keys(&self) -> &[String] {
        &self.keys
    }
    fn words(&self) -> &[String] {
        &self.words
    }
    fn rank(&self) -> Rank {
        self.rank
    }
}

/// What the webview gets for a search: the items found, and whether every
/// source had listed its items, so that the list is the one Hako has and not
/// the one it has while it starts. While nothing is typed, the sources that are
/// not waited for do not count. What was typed as a calculation is beside the
/// items and not one of them: it has no id, as an id is kept and recorded.
#[derive(Debug, Serialize)]
pub struct Answer {
    hits: Vec<Hit>,
    complete: bool,
    calculation: Reading,
}

/// An item as the webview gets it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    id: String,
    name: String,
    place: Option<String>,
    /// Whether it is inside something that is listed too, which the page draws a
    /// little smaller.
    inside: bool,
    icon: String,
    /// What the user has to do before it can run.
    lacks: Option<Lack>,
    /// Whether it opens as it is run, which is what the page says that Enter does.
    opens: bool,
    /// Whether the page lists what can be done with it ([`Source::has_actions`]).
    has_actions: bool,
    /// What the hotkey reads as that does the same, if one does.
    hotkey: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Lack {
    /// Turn the AI features on.
    Ai,
    /// Give a permission.
    Permission,
}

impl Hit {
    fn of(item: &Item, lacks: Option<Lack>, has_actions: bool, hotkey: Option<String>) -> Hit {
        Hit {
            id: item.id.clone(),
            name: item.name.clone(),
            place: item.place.clone(),
            inside: item.rank.is_inside(),
            icon: item.icon.clone(),
            lacks,
            opens: item.opens,
            has_actions,
            hotkey,
        }
    }
}

/// The id of the item of `kind` that its source knows by `key`.
pub fn id(kind: &str, key: &str) -> String {
    format!("{kind}:{key}")
}

/// The kind and the key in an item's id. The key may hold ':' itself.
pub fn parse(id: &str) -> Result<(&str, &str), String> {
    let Some((kind, key)) = id.split_once(':') else {
        return Err("an item id with no kind".to_owned());
    };
    if key.is_empty() {
        return Err(format!("an item id of kind {kind} with no key"));
    }
    Ok((kind, key))
}

/// Every source of items, in the order lib.rs registers them, and how much
/// each item was used.
pub struct Items {
    sources: Vec<Box<dyn Source>>,
    usage: Arc<Usage>,
    joined: Mutex<Joined>,
    /// What the items of the last answer need, and whether they had it.
    answered: Mutex<Vec<(&'static [Permission], bool)>>,
}

/// Which of the sources that are not waited for have joined the others, by kind,
/// and the last search: its text, and whether it found nothing.
#[derive(Default)]
struct Joined {
    kinds: Vec<&'static str>,
    query: String,
    found_nothing: bool,
}

impl Items {
    pub fn new(sources: Vec<Box<dyn Source>>, usage: Arc<Usage>) -> Items {
        Items {
            sources,
            usage,
            joined: Mutex::default(),
            answered: Mutex::default(),
        }
    }

    fn joined(&self) -> MutexGuard<'_, Joined> {
        self.joined.lock().expect("what joined is never poisoned")
    }

    /// Whether the items of `source`, as `listed` has them, are in the list yet.
    /// They are from the first time it has them that `can_join`.
    fn has_joined(&self, source: &dyn Source, listed: &Listed, can_join: bool) -> bool {
        let mut joined = self.joined();
        let kind = source.kind();
        if source.is_waited_for() || joined.kinds.contains(&kind) {
            return true;
        }
        let joins = can_join && listed.complete;
        if joins {
            joined.kinds.push(kind);
        }
        joins
    }

    /// The items of every source that `query` finds at `now`, in one order,
    /// best first, and whether they were looked for among all there are (see
    /// [`Answer`]). `seen` says whether the user sees the list, and `are_given`
    /// whether Hako has the permissions, which is asked only for items that need any, and
    /// `is_ai_on` whether the AI features are on.
    /// `hotkey_of` gives what the hotkey of the item with an id reads as.
    fn search(
        &self,
        query: &str,
        now: i64,
        seen: bool,
        are_given: impl Fn(&[Permission]) -> bool,
        is_ai_on: bool,
        hotkey_of: impl Fn(&str) -> Option<String>,
    ) -> Answer {
        let can_join = {
            let last = self.joined();
            last.query != query || last.found_nothing || !seen
        };
        let weights = self.usage.weights(now);
        let weight = |item: &Item| weights.of(&item.id);
        let empty = search::is_blank(query);
        let lists: Vec<_> = self
            .sources
            .iter()
            .map(|source| (source, source.listed()))
            .collect();
        let complete = lists
            .iter()
            .all(|(source, listed)| listed.complete || (empty && !source.is_waited_for()));
        let lists: Vec<(bool, Listed)> = lists
            .into_iter()
            .filter(|(source, listed)| self.has_joined(source.as_ref(), listed, can_join))
            .map(|(source, listed)| (!empty || source.listed_when_empty(), listed))
            .collect();
        let candidates = lists.iter().map(|(all, listed)| {
            listed
                .items
                .iter()
                .filter(move |item| *all || weight(item) >= search::FREQUENT)
        });
        let mut answered = self.answered();
        answered.clear();
        let hits: Vec<Hit> = search::search(candidates, query, weight)
            .into_iter()
            .map(|item| {
                let allowed = item.needed.is_empty() || are_given(item.needed);
                if !item.needed.is_empty() {
                    answered.push((item.needed, allowed));
                }
                let has_actions = parse(&item.id)
                    .ok()
                    .and_then(|(kind, _)| self.source(kind))
                    .is_some_and(Source::has_actions);
                let lacks = if item.of_ai && !is_ai_on {
                    Some(Lack::Ai)
                } else {
                    (!allowed).then_some(Lack::Permission)
                };
                Hit::of(item, lacks, has_actions, hotkey_of(&item.id))
            })
            .collect();
        let calculation = calculation::read(query);
        let mut last = self.joined();
        query.clone_into(&mut last.query);
        last.found_nothing = hits.is_empty();
        Answer {
            hits,
            complete,
            calculation,
        }
    }

    /// The items of `kind` as they are now, for a page that lists them alone.
    pub fn of_kind(&self, kind: &str) -> Listed {
        self.source(kind)
            .map_or_else(Listed::not_yet, |source| source.listed())
    }

    fn source(&self, kind: &str) -> Option<&dyn Source> {
        self.sources
            .iter()
            .find(|source| source.kind() == kind)
            .map(AsRef::as_ref)
    }

    /// Whether the last answer says something else of the permissions than
    /// `are_given` does.
    fn is_outdated(&self, are_given: impl Fn(&[Permission]) -> bool) -> bool {
        self.answered()
            .iter()
            .any(|&(needed, allowed)| are_given(needed) != allowed)
    }

    fn answered(&self) -> MutexGuard<'_, Vec<(&'static [Permission], bool)>> {
        self.answered.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The permissions there are items that need, each once.
    fn need(&self) -> Vec<Permission> {
        let mut need = Vec::new();
        for source in &self.sources {
            for permission in source.listed().items.iter().flat_map(|item| item.needed) {
                if !need.contains(permission) {
                    need.push(*permission);
                }
            }
        }
        need
    }

    /// The permissions the item with `id` needs, and whether it is of an AI feature.
    fn needed(&self, id: &str) -> Result<(&'static [Permission], bool), String> {
        let listed = self.route(id)?.0.listed();
        let item = listed.items.iter().find(|item| item.id == id);
        Ok(item.map_or((&[], false), |item| (item.needed, item.of_ai)))
    }

    /// The source that runs the item with `id`, and its key there.
    fn route<'a>(&self, id: &'a str) -> Result<(&dyn Source, &'a str), String> {
        let (kind, key) = parse(id)?;
        let Some(source) = self.source(kind) else {
            return Err(format!("no source runs items of kind {kind}"));
        };
        Ok((source, key))
    }
}

/// Has every source bring its items up to date. macOS does not tell when the user
/// gives a permission or takes it back, so it is asked here as well.
pub fn refresh(app: &AppHandle) {
    let items = app.state::<Items>();
    for source in &items.sources {
        source.refresh(app);
    }
    permissions::once_read(app, items.need(), |_| {});
}

/// The permissions were read. Where one is not as the page has it, the page lists
/// the items again, also while the launcher is hidden: the right ones show then.
/// Called on the main thread.
pub fn permissions_read(app: &AppHandle) {
    let items = app.state::<Items>();
    if items.is_outdated(|needed| permissions::are_given(app, needed)) {
        changed(app);
    }
}

/// Has every source bring its items up to date, for a page that shows some of them.
#[tauri::command]
pub fn refresh_items(app: AppHandle) {
    refresh(&app);
}

/// Tells the webview the items of a source have changed, or the hotkey of one.
pub fn changed(app: &AppHandle) {
    if let Err(error) = app.emit(CHANGED_EVENT, ()) {
        log::error!("failed to tell the webview the items changed: {error}");
    }
}

/// The items `query` finds, best first, whether they were looked for among all
/// there are, and what it comes to as a calculation.
#[tauri::command]
pub fn search_items(app: AppHandle, items: State<Items>, query: String) -> Answer {
    launcher::asked_for_items(&app);
    let hotkeys = hotkey::names_by_item(&app);
    let answer = items.search(
        &query,
        usage::now(),
        launcher::is_seen(&app),
        |needed| permissions::are_given(&app, needed),
        ai::is_on(&app),
        |id| hotkeys.get(id).cloned(),
    );
    if answer.complete {
        launcher::given_every_item(&app);
    }
    answer
}

/// Runs the item with `id`, which has to be one a search returned, and
/// answers once the run is over. It is async so that waiting holds up neither
/// the launcher nor the main thread. An item that ran is recorded as used,
/// and the webview hears the items changed once it is. One that lacks something does
/// not run, and is not used: the window with what the user has to do opens. One of an AI
/// feature runs after all once they turned these on there.
#[tauri::command]
pub async fn run_item(app: AppHandle, id: String) -> Result<(), String> {
    let items = app.state::<Items>();
    let (source, key) = items.route(&id).inspect_err(|error| {
        log::error!("failed to run an item: {error}");
    })?;
    let (needed, of_ai) = items.needed(&id)?;
    if of_ai && !ai::is_on(&app) {
        lead_on(&app, move |app| {
            ai::ask(app, move |app| {
                // The source records its own failures.
                let _ = tauri::async_runtime::block_on(run_item(app.clone(), id));
            });
        })
        .await;
        return Ok(());
    }
    if !needed.is_empty() && !is_allowed(&app, needed).await {
        return Ok(());
    }
    let outcome = source.run(&app, key).wait().await;
    let usage = Arc::clone(&items.usage);
    let ran = outcome.clone();
    // Off the async runtime's threads: it writes to the disk.
    let recorded =
        tauri::async_runtime::spawn_blocking(move || record_use(&usage, &id, &ran, usage::now()))
            .await;
    if matches!(recorded, Ok(true)) {
        changed(&app);
    }
    outcome.map(drop)
}

/// What else can be done with the item with `id`, which has to be one a search
/// returned.
#[tauri::command]
pub fn item_actions(app: AppHandle, items: State<Items>, id: String) -> Result<Vec<Offer>, String> {
    let (source, key) = items.route(&id).inspect_err(|error| {
        log::error!("failed to list what can be done with an item: {error}");
    })?;
    let offer = |action: Action| Offer {
        action,
        permitted: permissions::are_given(&app, action.needs()),
    };
    Ok(source.actions(key).into_iter().map(offer).collect())
}

/// Does `action` with the item with `id`, and answers once it is over. It is no
/// use of the item: quitting an app does not list it sooner.
#[tauri::command]
pub async fn act_on_item(
    app: AppHandle,
    items: State<'_, Items>,
    id: String,
    action: Action,
) -> Result<(), String> {
    let (source, key) = items.route(&id).inspect_err(|error| {
        log::error!("failed to act on an item: {error}");
    })?;
    source.act(&app, key, action).wait().await.map(drop)
}

/// Whether Hako has the permissions something needs, which the user is asked for
/// where it has not.
async fn is_allowed(app: &AppHandle, needed: &'static [Permission]) -> bool {
    let asking = app.clone();
    let asked = tauri::async_runtime::spawn_blocking(move || {
        permissions::look(needed);
        let handle = asking.clone();
        on_main_thread(&asking, move || permissions::are_given(&handle, needed))
    });
    // Nothing runs any more when Hako is quitting.
    let given = asked.await.ok().flatten();
    if given == Some(false) {
        lead_on(app, move |app| permissions::open(app, needed)).await;
    }
    given == Some(true)
}

/// Has `open` open the window with what the user has to do before an item can run.
async fn lead_on(app: &AppHandle, open: impl FnOnce(&AppHandle) + Send + 'static) {
    let app = app.clone();
    let asked = tauri::async_runtime::spawn_blocking(move || {
        // The app before has the keyboard until the window shows.
        keyboard::wait_for_enter_to_be_up(|| true);
        let handle = app.clone();
        on_main_thread(&app, move || {
            // The user may have left the launcher meanwhile.
            if launcher::shows(&handle, launcher::Screen::Items) {
                open(&handle);
            }
        });
    });
    // It fails only when Hako is quitting.
    let _ = asked.await;
}

/// Records that the item with `id` was used, when its run did what it is for, and says
/// whether it did. Its use is remembered even when it cannot be kept.
fn record_use(usage: &Usage, id: &str, outcome: &Result<Ran, String>, now: i64) -> bool {
    if *outcome != Ok(Ran::Done) {
        return false;
    }
    if let Err(error) = usage.record(id, now) {
        log::error!("failed to keep that an item was opened: {error}");
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    use super::*;

    /// A source of fixed items, which runs nothing.
    struct Fixed {
        kind: &'static str,
        items: Arc<[Item]>,
        listed_when_empty: bool,
        /// How many times it is asked before it has listed its items.
        starting: AtomicUsize,
        waited_for: bool,
    }

    impl Source for Fixed {
        fn kind(&self) -> &'static str {
            self.kind
        }
        fn listed(&self) -> Listed {
            let starting = self
                .starting
                .try_update(Relaxed, Relaxed, |left| left.checked_sub(1));
            if starting.is_ok() {
                Listed::not_yet()
            } else {
                Listed::complete(Arc::clone(&self.items))
            }
        }
        fn is_waited_for(&self) -> bool {
            self.waited_for
        }
        fn listed_when_empty(&self) -> bool {
            self.listed_when_empty
        }
        fn run(&self, _app: &AppHandle, _key: &str) -> Outcome {
            Outcome::now(Ok(()))
        }
    }

    /// A source of `kind` whose items are named `names`, each keyed by its
    /// name, all listed when nothing is typed.
    fn fixed(kind: &'static str, names: &[&str]) -> Box<dyn Source> {
        source(kind, names, true)
    }

    fn source(kind: &'static str, names: &[&str], listed_when_empty: bool) -> Box<dyn Source> {
        Box::new(Fixed {
            kind,
            items: named(kind, names),
            listed_when_empty,
            starting: AtomicUsize::new(0),
            waited_for: true,
        })
    }

    /// Items of `kind`, each keyed by its name.
    fn named(kind: &str, names: &[&str]) -> Arc<[Item]> {
        names
            .iter()
            .map(|name| {
                Item::new(
                    kind,
                    name,
                    (*name).to_owned(),
                    &[],
                    format!("icon://{name}"),
                )
            })
            .collect()
    }

    /// A source of `kind` that has not listed its items yet.
    fn not_listed_yet(kind: &'static str) -> Box<dyn Source> {
        Box::new(Fixed {
            kind,
            items: Arc::new([]),
            listed_when_empty: true,
            starting: AtomicUsize::new(usize::MAX),
            waited_for: true,
        })
    }

    /// A source of `kind` nobody waits for, which has not listed `names` the
    /// first `starting` times it is asked.
    fn joins_later(kind: &'static str, names: &[&str], starting: usize) -> Box<dyn Source> {
        Box::new(Fixed {
            kind,
            items: named(kind, names),
            listed_when_empty: false,
            starting: AtomicUsize::new(starting),
            waited_for: false,
        })
    }

    /// Some time in December 2026.
    const NOW: i64 = 1_797_000_000_000;

    /// The sources, with nothing used yet.
    fn sources(sources: Vec<Box<dyn Source>>) -> Items {
        Items::new(sources, Arc::default())
    }

    fn ids(items: &Items, query: &str) -> Vec<String> {
        items
            .search(query, NOW, true, |_| true, true, |_| None)
            .hits
            .into_iter()
            .map(|hit| hit.id)
            .collect()
    }

    fn routed<'a>(items: &Items, id: &'a str) -> Result<(&'static str, &'a str), String> {
        items.route(id).map(|(source, key)| (source.kind(), key))
    }

    #[test]
    fn orders_the_items_of_every_source_as_one_list() {
        let items = sources(vec![
            fixed("app", &["Sol", "Xylophone"]),
            fixed("command", &["Slack", "Sleep"]),
        ]);
        // Slack and Sleep match better than Sol, though their source comes
        // second.
        assert_eq!(
            ids(&items, "sl"),
            ["command:Slack", "command:Sleep", "app:Sol"]
        );
    }

    #[test]
    fn keeps_the_order_sources_were_registered_in_for_equal_items() {
        let items = sources(vec![fixed("b", &["Notes"]), fixed("a", &["Notes"])]);
        assert_eq!(ids(&items, "notes"), ["b:Notes", "a:Notes"]);
    }

    #[test]
    fn finds_the_items_of_other_sources_beside_an_empty_one() {
        let items = sources(vec![fixed("empty", &[]), fixed("app", &["Notes"])]);
        assert_eq!(ids(&items, "notes"), ["app:Notes"]);
    }

    #[test]
    fn gives_the_page_the_id_name_and_icon_of_an_item() {
        let item = Item::new(
            "app",
            "/Applications/メモ.app",
            "メモ".to_owned(),
            &["Notes".to_owned()],
            "icon://localhost/1".to_owned(),
        );
        let json = serde_json::to_value(Hit::of(&item, None, true, None)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "id": "app:/Applications/メモ.app",
                "name": "メモ",
                "place": null,
                "inside": false,
                "icon": "icon://localhost/1",
                "lacks": null,
                "opens": true,
                "hasActions": true,
                "hotkey": null,
            })
        );
    }

    #[test]
    fn gives_the_page_the_hotkey_of_an_item_that_has_one() {
        let items = sources(vec![fixed("app", &["Slack"]), fixed("command", &["Slack"])]);
        let hotkey_of = |id: &str| (id == "command:Slack").then(|| "⌥ S".to_owned());
        let hits = items
            .search("slack", NOW, true, |_| true, true, hotkey_of)
            .hits;
        let hotkeys: Vec<_> = hits
            .iter()
            .map(|hit| (hit.id.as_str(), hit.hotkey.as_deref()))
            .collect();
        assert_eq!(
            hotkeys,
            [("app:Slack", None), ("command:Slack", Some("⌥ S"))]
        );
    }

    #[test]
    fn gives_the_page_where_an_item_is_and_whether_it_is_inside_another() {
        let item = |rank| {
            Item::new("setting", "a", "消音".to_owned(), &[], String::new())
                .at("システム設定 › サウンド".to_owned())
                .ranked(rank)
        };
        for (rank, inside) in [
            (Rank::First, false),
            (Rank::AsTyped, false),
            (Rank::Inside, true),
            (Rank::FarInside, true),
        ] {
            let json = serde_json::to_value(Hit::of(&item(rank), None, false, None)).unwrap();
            assert_eq!(json["place"], "システム設定 › サウンド");
            assert_eq!(json["inside"], inside);
        }
    }

    #[test]
    fn finds_an_item_by_any_of_its_names() {
        let item = Item::new(
            "app",
            "/a",
            "メモ".to_owned(),
            &["Notes".to_owned()],
            String::new(),
        );
        assert_eq!(search::search([[&item]], "notes", |_| 0.0).len(), 1);
        assert_eq!(search::search([[&item]], "めも", |_| 0.0).len(), 1);
    }

    #[test]
    fn hands_the_key_to_the_source_of_the_kind() {
        let items = sources(vec![fixed("app", &[]), fixed("command", &[])]);
        assert_eq!(routed(&items, "command:sleep"), Ok(("command", "sleep")));
        // Only the first ':' ends the kind: a path can hold more.
        assert_eq!(
            routed(&items, "app:/Applications/A:B.app"),
            Ok(("app", "/Applications/A:B.app"))
        );
    }

    fn waited(outcome: Outcome) -> Result<Ran, String> {
        tauri::async_runtime::block_on(outcome.wait())
    }

    #[test]
    fn hands_on_a_result_known_at_once() {
        assert_eq!(waited(Outcome::now(Ok(()))), Ok(Ran::Done));
        assert_eq!(
            waited(Outcome::now(Err("no".to_owned()))),
            Err("no".to_owned())
        );
    }

    #[test]
    fn waits_for_a_result_reported_later_from_another_thread() {
        let (outcome, report) = Outcome::later();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            report.send(Err("macOS could not open /a".to_owned()));
        });
        assert_eq!(waited(outcome), Err("macOS could not open /a".to_owned()));
    }

    #[test]
    fn tells_a_run_that_came_to_nothing_from_one_that_failed() {
        let (outcome, report) = Outcome::later();
        report.send_nothing();
        assert_eq!(waited(outcome), Ok(Ran::Nothing));
    }

    #[test]
    fn fails_a_run_whose_source_never_reports() {
        let (outcome, report) = Outcome::later();
        drop(report);
        assert!(waited(outcome).is_err());
    }

    #[test]
    fn refuses_an_id_no_source_runs() {
        let items = sources(vec![fixed("app", &[])]);
        for id in ["window:left", "/Applications/Slack.app", "app:", ""] {
            assert!(routed(&items, id).is_err(), "{id}");
        }
    }

    #[test]
    fn gives_the_page_an_action_by_the_name_it_says_back() {
        for (action, name) in [
            (Action::Quit, "quit"),
            (Action::ForceQuit, "forceQuit"),
            (Action::Uninstall, "uninstall"),
            (Action::UninstallExtension, "uninstallExtension"),
        ] {
            assert_eq!(serde_json::to_value(action).unwrap(), name);
            assert_eq!(
                serde_json::from_value::<Action>(name.into()).unwrap(),
                action
            );
        }
    }

    #[test]
    fn needs_the_finder_for_an_app_alone() {
        assert_eq!(Action::Uninstall.needs(), [Permission::ControlFinder]);
        for action in [Action::Quit, Action::ForceQuit, Action::UninstallExtension] {
            assert!(action.needs().is_empty(), "{action:?}");
        }
    }

    #[test]
    fn tells_the_page_whether_an_action_is_permitted() {
        let offer = Offer {
            action: Action::Uninstall,
            permitted: false,
        };
        assert_eq!(
            serde_json::to_value(offer).unwrap(),
            serde_json::json!({ "action": "uninstall", "permitted": false })
        );
    }

    #[test]
    fn has_nothing_to_do_with_the_items_of_a_source_that_only_runs_them() {
        assert!(fixed("command", &["sleep"]).actions("sleep").is_empty());
    }

    #[test]
    fn lists_every_item_of_a_source_that_lists_them_when_nothing_is_typed() {
        let items = sources(vec![
            source("app", &["Safari", "Notes"], true),
            source("clip", &["copied"], false),
        ]);
        assert_eq!(ids(&items, ""), ["app:Notes", "app:Safari"]);
        assert_eq!(ids(&items, "  "), ["app:Notes", "app:Safari"]);
    }

    #[test]
    fn lists_the_items_used_lately_of_any_source_first_when_nothing_is_typed() {
        let items = sources(vec![
            source("app", &["Safari", "Notes"], true),
            source("clip", &["copied", "old"], false),
        ]);
        items.usage.record("clip:copied", NOW).unwrap();
        items.usage.record("app:Safari", NOW).unwrap();
        items.usage.record("app:Safari", NOW).unwrap();
        // Too long ago to be listed when nothing is typed.
        items
            .usage
            .record("clip:old", NOW - 90 * 24 * 60 * 60 * 1000)
            .unwrap();
        assert_eq!(ids(&items, ""), ["app:Safari", "clip:copied", "app:Notes"]);
        // Typed, every item of every source can be found.
        assert_eq!(ids(&items, "old"), ["clip:old"]);
    }

    #[test]
    fn puts_an_item_used_lately_first_among_items_that_match_as_well() {
        let items = sources(vec![fixed("app", &["Notes"]), fixed("command", &["Notes"])]);
        items.usage.record("command:Notes", NOW).unwrap();
        assert_eq!(ids(&items, "notes"), ["command:Notes", "app:Notes"]);
    }

    #[test]
    fn answers_complete_once_every_source_has_listed_its_items() {
        let listed = sources(vec![fixed("app", &["Safari"]), fixed("clip", &[])]);
        assert!(
            listed
                .search("", NOW, true, |_| true, true, |_| None)
                .complete
        );
        assert!(
            listed
                .search("saf", NOW, true, |_| true, true, |_| None)
                .complete
        );

        let starting = sources(vec![fixed("app", &["Safari"]), not_listed_yet("clip")]);
        let answer = starting.search("", NOW, true, |_| true, true, |_| None);
        assert!(!answer.complete);
        // What the others have listed is still found.
        assert_eq!(answer.hits.len(), 1);
    }

    const TO_PASTE: &[Permission] = &[Permission::ControlApps, Permission::ReadClipboard];
    const TO_MOVE: &[Permission] = &[Permission::ControlApps];

    /// Items that need permissions beside one that needs none.
    fn needing() -> Items {
        let item = |name: &str, needed| {
            Item::new("command", name, name.to_owned(), &[], String::new()).needing(needed)
        };
        sources(vec![Box::new(Fixed {
            kind: "command",
            items: Arc::new([
                item("history", TO_PASTE),
                item("left half", TO_MOVE),
                item("settings", &[]),
            ]),
            listed_when_empty: true,
            starting: AtomicUsize::new(0),
            waited_for: true,
        })])
    }

    /// Only this permission is given.
    fn only(given: Permission) -> impl Fn(&[Permission]) -> bool {
        move |needed| needed.iter().all(|&permission| permission == given)
    }

    #[test]
    fn tells_the_permissions_the_items_need_once_each() {
        assert_eq!(
            needing().need(),
            [Permission::ControlApps, Permission::ReadClipboard]
        );
    }

    #[test]
    fn says_what_running_an_item_does_and_whether_there_is_more_to_do_with_it() {
        /// Apps, with which more can be done.
        struct Apps;
        impl Source for Apps {
            fn kind(&self) -> &'static str {
                "app"
            }
            fn listed(&self) -> Listed {
                Listed::complete(named("app", &["Slack"]))
            }
            fn listed_when_empty(&self) -> bool {
                true
            }
            fn has_actions(&self) -> bool {
                true
            }
            fn run(&self, _app: &AppHandle, _key: &str) -> Outcome {
                Outcome::now(Ok(()))
            }
        }
        let log = named("command", &["log"])[0].clone().done_at_once();
        let commands = Fixed {
            kind: "command",
            items: Arc::new([log]),
            listed_when_empty: true,
            starting: AtomicUsize::new(0),
            waited_for: true,
        };
        let items = sources(vec![Box::new(Apps), Box::new(commands)]);

        let hits = items.search("", NOW, true, |_| true, true, |_| None).hits;
        let mut said: Vec<_> = hits
            .iter()
            .map(|hit| (hit.id.as_str(), hit.opens, hit.has_actions))
            .collect();
        said.sort_unstable();
        assert_eq!(
            said,
            [("app:Slack", true, true), ("command:log", false, false)]
        );
    }

    #[test]
    fn says_which_items_lack_a_permission() {
        let items = needing();
        let allowed = |are_given: &dyn Fn(&[Permission]) -> bool| -> Vec<bool> {
            let hits = items.search("", NOW, true, are_given, true, |_| None).hits;
            hits.iter().map(|hit| hit.lacks.is_none()).collect()
        };
        assert_eq!(allowed(&|_| false), [false, false, true]);
        assert_eq!(allowed(&only(Permission::ControlApps)), [false, true, true]);
        assert_eq!(allowed(&|_| true), [true, true, true]);
    }

    #[test]
    fn only_the_items_of_ai_features_wait_for_these_to_be_turned_on() {
        let item = |name: &str| Item::new("command", name, name.into(), &[], String::new());
        let items: Vec<_> = [
            item("a").of_ai(),
            item("b").of_ai().needing(TO_PASTE),
            item("c").needing(TO_PASTE),
            item("d"),
        ]
        .into();
        let items = sources(vec![Box::new(Fixed {
            kind: "command",
            items: items.into(),
            listed_when_empty: true,
            starting: AtomicUsize::new(0),
            waited_for: true,
        })]);
        let lacks = |is_ai_on| -> Vec<_> {
            let hits = items
                .search("", NOW, true, |_| false, is_ai_on, |_| None)
                .hits;
            hits.iter().map(|hit| hit.lacks).collect()
        };
        let (ai, permission) = (Some(Lack::Ai), Some(Lack::Permission));
        assert_eq!(lacks(false), [ai, ai, permission, None]);
        assert_eq!(lacks(true), [None, permission, permission, None]);
        assert_eq!(items.needed("command:b"), Ok((TO_PASTE, true)));
        assert_eq!(serde_json::to_value(ai).unwrap(), "ai");
        assert_eq!(serde_json::to_value(permission).unwrap(), "permission");
    }

    #[test]
    fn an_answer_is_outdated_once_what_its_items_need_is_given_or_taken_back() {
        let items = needing();
        assert!(!items.is_outdated(|_| true));

        items.search("", NOW, true, |_| false, true, |_| None);
        assert!(!items.is_outdated(|_| false));
        assert!(items.is_outdated(only(Permission::ControlApps)));

        items.search("history", NOW, true, |_| true, true, |_| None);
        assert!(!items.is_outdated(|_| true));
        assert!(items.is_outdated(only(Permission::ControlApps)));

        // Nothing in it needs any.
        items.search("settings", NOW, true, |_| true, true, |_| None);
        assert!(!items.is_outdated(|_| false));
    }

    #[test]
    fn knows_what_an_item_needs_by_its_id() {
        let items = needing();
        assert_eq!(items.needed("command:history"), Ok((TO_PASTE, false)));
        assert_eq!(items.needed("command:settings"), Ok((&[][..], false)));
        // Its source says that it is gone.
        assert_eq!(items.needed("command:gone"), Ok((&[][..], false)));
        assert!(items.needed("window:left").is_err());
    }

    #[test]
    fn answers_what_a_calculation_comes_to_beside_the_items_it_finds() {
        let items = sources(vec![fixed("app", &["2*3 Studio"])]);
        let answer = |query| {
            serde_json::to_value(items.search(query, NOW, true, |_| true, true, |_| None)).unwrap()
        };

        let calculated = answer("2*3");
        assert_eq!(calculated["hits"][0]["name"], "2*3 Studio");
        assert_eq!(
            calculated["calculation"],
            serde_json::json!({ "state": "answer", "shown": "6", "copied": "6" })
        );
        for (query, state) in [("2*", "unfinished"), ("studio", "other"), ("", "other")] {
            assert_eq!(
                answer(query)["calculation"],
                serde_json::json!({ "state": state })
            );
        }
    }

    #[test]
    fn does_not_wait_for_a_source_that_joins_later() {
        let items = sources(vec![
            fixed("app", &["Safari"]),
            joins_later("setting", &["Sound"], 1),
        ]);
        let answer = items.search("", NOW, true, |_| true, true, |_| None);
        assert!(answer.complete);
        assert_eq!(answer.hits.len(), 1);
    }

    #[test]
    fn has_the_items_of_a_source_join_where_nothing_was_found() {
        let items = sources(vec![
            fixed("app", &["Safari"]),
            joins_later("setting", &["Sound"], 1),
        ]);
        // Nothing yet, which is not to say that there is nothing.
        let answer = items.search("sound", NOW, true, |_| true, true, |_| None);
        assert!(answer.hits.is_empty());
        assert!(!answer.complete);

        let answer = items.search("sound", NOW, true, |_| true, true, |_| None);
        assert_eq!(answer.hits.len(), 1);
        assert!(answer.complete);
    }

    #[test]
    fn has_the_items_of_a_source_join_as_the_text_changes_and_not_before() {
        let items = sources(vec![
            fixed("app", &["Safari"]),
            joins_later("setting", &["Sound"], 1),
        ]);
        assert_eq!(ids(&items, "s"), ["app:Safari"]);
        // It has listed them by now. The apps changed, and the page asks again.
        assert_eq!(ids(&items, "s"), ["app:Safari"]);
        assert_eq!(ids(&items, "so"), ["setting:Sound"]);
        // Joined once, they stay.
        assert_eq!(ids(&items, "s"), ["app:Safari", "setting:Sound"]);
        assert_eq!(ids(&items, "s"), ["app:Safari", "setting:Sound"]);
    }

    #[test]
    fn has_the_items_of_a_source_join_while_nobody_sees_the_list() {
        let items = sources(vec![
            fixed("app", &["Safari"]),
            joins_later("setting", &["Sound"], 1),
        ]);
        items.usage.record("setting:Sound", NOW).unwrap();
        // Nothing typed since Hako started.
        assert_eq!(
            items
                .search("", NOW, false, |_| true, true, |_| None)
                .hits
                .len(),
            1
        );
        assert_eq!(
            items
                .search("", NOW, true, |_| true, true, |_| None)
                .hits
                .len(),
            1
        );
        assert_eq!(
            items
                .search("", NOW, false, |_| true, true, |_| None)
                .hits
                .len(),
            2
        );
        assert_eq!(ids(&items, ""), ["setting:Sound", "app:Safari"]);
    }

    #[test]
    fn records_an_item_that_ran() {
        let usage = Usage::default();
        assert!(record_use(&usage, "command:sleep", &Ok(Ran::Done), NOW));
        assert!(usage.weights(NOW).of("command:sleep") > 0.0);
    }

    #[test]
    fn records_nothing_for_an_item_that_failed_to_run() {
        let usage = Usage::default();
        assert!(!record_use(
            &usage,
            "app:/Applications/Gone.app",
            &Err("macOS could not open it".to_owned()),
            NOW
        ));
        assert_eq!(usage.weights(NOW).of("app:/Applications/Gone.app"), 0.0);
    }

    #[test]
    fn records_nothing_for_an_item_whose_run_came_to_nothing() {
        let usage = Usage::default();
        assert!(!record_use(&usage, "window:left", &Ok(Ran::Nothing), NOW));
        assert_eq!(usage.weights(NOW).of("window:left"), 0.0);
    }
}
