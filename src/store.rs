//! The Store screen: categories, the app list and the selected app's details,
//! with search, keys and clicks. The same layout as tetron-wm's built-in
//! Store; render and hit-test share the geometry functions at the bottom.
//! The sidebar lists All, TetronOS, the collections (ASSTO-003), then the
//! other categories.

use crate::menu::Links;
use crate::screen::{Cell, Screen};
use crate::theme::Palette;
use tetron_catalog::{self as catalog, CatalogApp};

const SIDEBAR_W: i32 = 19;
const LIST_W: i32 = 30;
const CLI_BADGE: &str = "CLI";
const UPDATE_BTN: &str = "[ Update list ]";
const HELP_BTN: &str = "[ Help ]";
/// The mark before a collection in the sidebar.
const COLL_MARK: &str = "\u{25C6} ";

/// A sidebar entry: a category (All included) or a collection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Category(String),
    Collection(String),
}

impl Side {
    fn label(&self) -> String {
        match self {
            Side::Category(c) => c.clone(),
            Side::Collection(n) => format!("{COLL_MARK}{n}"),
        }
    }
}

/// What a click asks the program to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    None,
    /// Install or launch the selected app.
    Activate,
    /// Fetch the catalog.
    UpdateList,
    /// Open the menu of the selected app with these links.
    Menu(Links),
    /// Show the help view.
    Help,
}

pub struct Store {
    categories: Vec<Side>,
    cat_index: usize,
    query: String,
    selected: usize,
    scroll: usize,
    status: String,
    /// The top row for the selected collection: chosen, apps missing.
    coll_line: String,
    /// The list for the current sidebar entry and search: the screen asks for it several
    /// times a frame, and filtering the whole catalog is the Store's main cost. Dropped
    /// when the category, the search, the catalog or the collection state changes.
    list: std::cell::RefCell<Option<(usize, String, Vec<&'static CatalogApp>)>>,
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

impl Store {
    pub fn new() -> Self {
        Store { categories: sides(), cat_index: 0, query: String::new(), selected: 0, scroll: 0, status: String::new(), coll_line: String::new(), list: Default::default() }
    }

    /// Show `msg` on row 0 instead of the app count.
    pub fn set_status(&mut self, msg: &str) {
        self.status = msg.to_string();
    }

    /// The catalog in use changed (Update list): re-read the categories,
    /// keeping the selected one when it still exists.
    pub fn catalog_changed(&mut self) {
        let cat = self.categories.get(self.cat_index).cloned();
        self.categories = sides();
        self.cat_index = cat.and_then(|c| self.categories.iter().position(|x| *x == c)).unwrap_or(0);
        self.side_changed();
    }

    /// The selected collection, when the sidebar shows one.
    pub fn collection(&self) -> Option<&str> {
        match &self.categories[self.cat_index] {
            Side::Collection(n) => Some(n),
            Side::Category(_) => None,
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    /// Re-read the selected collection's state (after an install or remove).
    pub fn refresh_collection(&mut self) {
        self.coll_line = self.collection().map(crate::collection::summary).unwrap_or_default();
        self.list_changed();
    }

    fn side_changed(&mut self) {
        self.status.clear();
        self.refresh_collection();
        self.reset_list();
    }

    /// Apps of the category matching the search. A `from:NAME` word keeps
    /// apps whose shown lists match NAME (WMCAT-010); the other words search
    /// names and descriptions.
    pub fn filtered(&self) -> Vec<&'static CatalogApp> {
        let mut l = self.list.borrow_mut();
        // Keyed by what the list depends on, so a change of either always shows.
        if !l.as_ref().is_some_and(|(i, q, _)| *i == self.cat_index && *q == self.query) {
            *l = Some((self.cat_index, self.query.clone(), filter(&self.categories[self.cat_index], &self.query)));
        }
        l.as_ref().map(|(_, _, v)| v.clone()).unwrap_or_default()
    }

    fn list_changed(&self) {
        *self.list.borrow_mut() = None;
    }

    pub fn selected_app(&self) -> Option<&'static CatalogApp> {
        self.filtered().into_iter().nth(self.selected)
    }

    pub fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }
    pub fn move_down(&mut self) {
        if self.selected + 1 < self.filtered().len() {
            self.selected += 1;
        }
    }
    pub fn page(&mut self, rows: i32, down: bool) {
        let n = (rows - 3).max(1) as usize;
        if down {
            self.selected = (self.selected + n).min(self.filtered().len().saturating_sub(1));
        } else {
            self.selected = self.selected.saturating_sub(n);
        }
    }
    pub fn prev_category(&mut self) {
        if self.cat_index > 0 {
            self.cat_index -= 1;
            self.side_changed();
        }
    }
    pub fn next_category(&mut self) {
        if self.cat_index + 1 < self.categories.len() {
            self.cat_index += 1;
            self.side_changed();
        }
    }
    pub fn type_char(&mut self, c: char) {
        self.query.push(c);
        self.reset_list();
    }
    pub fn backspace(&mut self) {
        self.query.pop();
        self.reset_list();
    }
    /// Show the apps matching `q` in All (opened for one app).
    pub fn set_query(&mut self, q: &str) {
        self.cat_index = 0;
        self.query = q.to_string();
        self.side_changed();
    }

    fn reset_list(&mut self) {
        self.list_changed();
        self.selected = 0;
        self.scroll = 0;
    }

    /// Keep the selection visible in `rows` rows (call before drawing).
    pub fn settle_scroll(&mut self, h: i32) {
        self.scroll = self.scroll_for(list_rows(h));
    }

    fn scroll_for(&self, rows: usize) -> usize {
        if rows == 0 {
            0
        } else if self.selected < self.scroll {
            self.selected
        } else if self.selected >= self.scroll + rows {
            self.selected + 1 - rows
        } else {
            self.scroll
        }
    }

    pub fn render(&self, s: &mut Screen, p: &Palette) {
        let (w, h) = (s.w, s.h);
        s.fill(0, 0, w, h, p.fg, p.bg);
        s.text(1, 0, &format!("Search: {}\u{2588}", self.query), p.accent, p.bg);
        let bx = help_btn_x(w);
        s.text(bx, 0, HELP_BTN, p.accent, p.bg);
        s.text(update_btn_x(w), 0, UPDATE_BTN, p.accent, p.bg);
        let meta = match (self.status.is_empty(), self.coll_line.is_empty()) {
            (false, _) => self.status.clone(),
            (true, false) => self.coll_line.clone(),
            (true, true) => format!("{} apps", self.filtered().len()),
        };
        let room = (bx - 2 - SIDEBAR_W - 10).max(0) as usize;
        let meta = truncate(&meta, room);
        s.text((bx - 2 - meta.chars().count() as i32).max(0), 0, meta, p.dim, p.bg);
        for x in 0..w {
            s.set(x, 1, Cell { ch: '\u{2500}', fg: p.dim, bg: p.bg });
        }

        for (i, cat) in self.categories.iter().enumerate() {
            let y = 2 + i as i32;
            if y >= h {
                break;
            }
            let (fg, bg) = if i == self.cat_index { (p.accent, p.sel) } else { (p.dim, p.bg) };
            s.fill(0, y, SIDEBAR_W, 1, fg, bg);
            s.text(1, y, truncate(&cat.label(), SIDEBAR_W as usize - 2), fg, bg);
        }
        vline(s, SIDEBAR_W, h, p);

        let list_x = SIDEBAR_W + 1;
        let apps = self.filtered();
        let scroll = self.scroll_for(list_rows(h));
        for (row, app) in apps.iter().skip(scroll).take(list_rows(h)).enumerate() {
            let y = 2 + row as i32;
            let sel = scroll + row == self.selected;
            let bg = if sel { p.sel } else { p.bg };
            s.fill(list_x, y, LIST_W, 1, p.fg, bg);
            if catalog::app_installed(app) {
                s.text(list_x, y, &p.check, p.success, bg);
            }
            let badge = if app.cli { CLI_BADGE.len() as i32 + 1 } else { 0 };
            s.text(list_x + 2, y, truncate(&app.name, (LIST_W - 3 - badge).max(1) as usize), p.fg, bg);
            if app.cli {
                s.text(list_x + LIST_W - CLI_BADGE.len() as i32, y, CLI_BADGE, p.accent, bg);
            }
        }
        vline(s, list_x + LIST_W, h, p);

        let dx = details_x();
        let dw = (w - dx - 1).max(2) as usize - 2;
        let Some(app) = self.selected_app() else { return };
        s.fill(dx, 2, w - dx, h - 2, p.fg, p.panel);
        s.text(dx + 1, 3, truncate(&app.name, dw), p.accent, p.panel);
        let cat = truncate(&app.category, dw);
        s.text(dx + 1, 4, cat, p.dim, p.panel);
        if app.cli {
            s.text(dx + 3 + cat.chars().count() as i32, 4, CLI_BADGE, p.accent, p.panel);
        }
        if let Some(set) = &app.set {
            s.text(dx + 1, 5, truncate(&format!("In the tetron {set} set"), dw), p.dim, p.panel);
        }
        let mut y = 6;
        for line in wrap(&app.description, dw) {
            if y >= listed_row(h) {
                break;
            }
            s.text(dx + 1, y, &line, p.fg, p.panel);
            y += 1;
        }
        if let Some(r) = catalog::recipe(&app.name).filter(|r| !r.tip.is_empty()) {
            y += 1;
            for line in wrap(&format!("Setup: {}", r.tip), dw) {
                if y >= listed_row(h) {
                    break;
                }
                s.text(dx + 1, y, &line, p.accent, p.panel);
                y += 1;
            }
        }
        let lists = catalog::listed_by(app);
        if !lists.is_empty() {
            s.text(dx + 1, listed_row(h), truncate(&format!("Listed by: {}", lists.join(", ")), dw), p.dim, p.panel);
        }
        if let Some(url) = catalog::releases_url(app) {
            s.text(dx + 1, prebuilt_row(h), truncate(&format!("Prebuilt: {url}"), dw), p.dim, p.panel);
        }
        s.text(dx + 1, homepage_row(h), truncate(&app.homepage, dw), p.dim, p.panel);
        if let Some(line) = tested_line(app) {
            let (mark, fg) = if line.starts_with("Install test failed") { ("!", p.accent) } else { (p.check.as_str(), p.success) };
            s.text(dx + 1, h - 3, truncate(&format!("{mark} {line}"), dw), fg, p.panel);
        }
        let installed = catalog::app_installed(app);
        let action = match (installed, app.launchable()) {
            (true, true) => "[ Enter: Launch ]  Alt+O: more",
            (true, false) => "Installed  Alt+O: more",
            (false, _) => "[ Enter: Install ]  Alt+O: more",
        };
        s.text(dx + 1, h - 2, action, if installed { p.success } else { p.accent }, p.panel);
    }

    /// A left click at `p` on a `w × h` screen.
    pub fn click(&mut self, p: (i32, i32), w: i32, h: i32) -> Click {
        let (x, y) = p;
        if y == 0 && x >= update_btn_x(w) && x < update_btn_x(w) + UPDATE_BTN.len() as i32 {
            return Click::UpdateList;
        }
        if y == 0 && x >= help_btn_x(w) && x < help_btn_x(w) + HELP_BTN.len() as i32 {
            return Click::Help;
        }
        if y < 2 {
            return Click::None;
        }
        if x < SIDEBAR_W {
            let i = (y - 2) as usize;
            if i < self.categories.len() && i != self.cat_index {
                self.cat_index = i;
                self.side_changed();
            }
            return Click::None;
        }
        let list_x = SIDEBAR_W + 1;
        if x >= list_x && x < list_x + LIST_W {
            let idx = self.scroll_for(list_rows(h)) + (y - 2) as usize;
            if idx < self.filtered().len() {
                if idx == self.selected {
                    return Click::Activate;
                }
                self.selected = idx;
            }
            return Click::None;
        }
        if x >= details_x() {
            if y == h - 2 {
                return Click::Activate;
            }
            if y == prebuilt_row(h) && self.selected_app().and_then(catalog::releases_url).is_some() {
                return Click::Menu(Links::Releases);
            }
            if y == homepage_row(h) && self.selected_app().is_some() {
                return Click::Menu(Links::Project);
            }
        }
        Click::None
    }

    /// A right click at `p`: on an app row it selects that app; on a row or
    /// the details the app menu opens (true).
    pub fn right_click(&mut self, p: (i32, i32), h: i32) -> bool {
        let (x, y) = p;
        let list_x = SIDEBAR_W + 1;
        if y < 2 || x < list_x {
            return false;
        }
        if x < list_x + LIST_W {
            let idx = self.scroll_for(list_rows(h)) + (y - 2) as usize;
            if idx >= self.filtered().len() {
                return false;
            }
            self.selected = idx;
        }
        self.selected_app().is_some()
    }
}

/// The sidebar: "All", then the TetronOS suite when it has apps here
/// (ASCAT-031), then the collections (ASSTO-003), then the other categories
/// A to Z. An app's `also_in` categories count too.
pub fn sides() -> Vec<Side> {
    let mut cats: Vec<String> = Vec::new();
    for c in catalog::catalog().iter().filter(|c| catalog::runs_here(c)) {
        for cat in std::iter::once(&c.category).chain(&c.also_in) {
            if !cats.contains(cat) {
                cats.push(cat.clone());
            }
        }
    }
    cats.sort();
    let mut v = vec![Side::Category("All".into())];
    if let Some(i) = cats.iter().position(|c| c == catalog::TETRONOS_CATEGORY) {
        v.push(Side::Category(cats.remove(i)));
    }
    v.extend(catalog::collections().iter().map(|c| Side::Collection(c.name.clone())));
    v.extend(cats.into_iter().map(Side::Category));
    v
}

/// The apps of sidebar entry `side` matching search `query`, as the Store
/// and `tetron-appstore search` list them. A `from:NAME` word keeps apps
/// whose shown lists match NAME (WMCAT-010); the other words search names
/// and descriptions.
pub fn filter(side: &Side, query: &str) -> Vec<&'static CatalogApp> {
    let q = query.to_lowercase();
    let (from, words): (Vec<&str>, Vec<&str>) = q.split(' ').partition(|w| w.starts_with("from:"));
    let from: Vec<&str> = from.iter().map(|w| &w[5..]).filter(|w| !w.is_empty()).collect();
    let text = words.join(" ");
    let text = text.trim();
    let members = match side {
        Side::Collection(n) => catalog::collection_apps(n),
        Side::Category(_) => Vec::new(),
    };
    catalog::catalog()
        .iter()
        .filter(|c| {
            catalog::runs_here(c)
                && match side {
                    Side::Category(cat) => cat == "All" || c.in_category(cat),
                    Side::Collection(_) => members.iter().any(|m| *m == c.id || *m == c.name),
                }
                && (text.is_empty() || c.name.to_lowercase().contains(text) || c.description.to_lowercase().contains(text))
                && from.iter().all(|f| catalog::listed_by(c).iter().any(|l| l.to_lowercase().replace(' ', "").contains(f)))
        })
        .collect()
}

fn list_rows(h: i32) -> usize {
    (h - 2).max(0) as usize
}
fn update_btn_x(w: i32) -> i32 {
    (w - UPDATE_BTN.len() as i32 - 1).max(0)
}
fn help_btn_x(w: i32) -> i32 {
    (update_btn_x(w) - HELP_BTN.len() as i32 - 1).max(0)
}
/// The column where the details start.
pub fn details_x() -> i32 {
    SIDEBAR_W + 1 + LIST_W + 1
}
fn listed_row(h: i32) -> i32 {
    h - 6
}
fn prebuilt_row(h: i32) -> i32 {
    h - 5
}
fn homepage_row(h: i32) -> i32 {
    h - 4
}

fn vline(s: &mut Screen, x: i32, h: i32, p: &Palette) {
    for y in 2..h {
        s.set(x, y, Cell { ch: '\u{2502}', fg: p.dim, bg: p.bg });
    }
}

fn truncate(s: &str, max: usize) -> &str {
    match s.char_indices().nth(max) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in s.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The detail pane's tested line: the install test results when the
/// catalog has them (ASCAT-016), else the recipe's hand-written verified.
pub fn tested_line(app: &CatalogApp) -> Option<String> {
    let method = app.recipe.as_ref().map(|r| r.method.as_str()).filter(|m| !m.is_empty());
    let with = |s: String| match method {
        Some(m) => format!("{s} \u{00B7} {m}"),
        None => s,
    };
    if let Some(st) = &app.status {
        let (ok, fail) = (st.passed(), st.failed());
        if !fail.is_empty() {
            return Some(format!("Install test failed on {}", fail.join(", ")));
        }
        if !ok.is_empty() {
            return Some(with(format!("tested on {}", ok.join(", "))));
        }
    }
    app.recipe.as_ref().filter(|r| r.verified).map(|_| with("verified".into()))
}

#[cfg(test)]
mod tests {
    /// Tests that set TETRON_CATALOG_TETRONOS, or compare lists across calls, take this
    /// so the variable does not change under them.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn env_guard() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    use super::*;

    /// ASCAT-031: TetronOS follows All; the metapackages show only on TetronOS;
    /// tetron-browser is in TetronOS and Web.
    #[test]
    fn tetronos_category_follows_all() {
        let _env = env_guard();
        let in_cat = |st: &mut Store, cat: &str| -> Vec<String> {
            st.cat_index = st.categories.iter().position(|c| *c == Side::Category(cat.into())).expect(cat);
            st.filtered().iter().map(|a| a.name.clone()).collect()
        };
        std::env::set_var("TETRON_CATALOG_TETRONOS", "1");
        let mut st = Store::new();
        assert_eq!(&st.categories[..2], [Side::Category("All".into()), Side::Category("TetronOS".into())]);
        assert_eq!(st.categories[2], Side::Collection(catalog::collections()[0].name.clone()), "the collections follow");
        let suite = in_cat(&mut st, "TetronOS");
        for n in ["casttui", "tetron", "tetron-tui", "tetron-bmctui", "tetron-amttui", "tetron-netboot", "tetron-camera", "tetron-appstore", "tetron-browser", "tetron-stt", "tetronos-firmware",
                  "tetronos-desktop"] {
            assert!(suite.iter().any(|x| x == n), "{n} in TetronOS");
        }
        assert!(in_cat(&mut st, "Web").iter().any(|x| x == "tetron-browser"));
        std::env::set_var("TETRON_CATALOG_TETRONOS", "0");
        let mut st = Store::new();
        let suite = in_cat(&mut st, "TetronOS");
        assert!(suite.iter().any(|x| x == "tetron") && !suite.iter().any(|x| x.starts_with("tetronos-")), "{suite:?}");
        std::env::remove_var("TETRON_CATALOG_TETRONOS");
    }

    fn with_releases() -> &'static CatalogApp {
        catalog::catalog().iter().find(|a| catalog::releases_url(a).is_some() && a.name.len() > 5).unwrap()
    }

    #[test]
    fn the_cached_list_follows_the_search_and_the_category() {
        // Another test sets TETRON_CATALOG_TETRONOS, which changes what is listed: hold off.
        let _env = env_guard();
        let all = Side::Category("All".into());
        let mut st = Store::new();
        assert_eq!(st.filtered().len(), filter(&all, "").len());
        for c in "terminal".chars() {
            st.type_char(c);
        }
        let narrowed = st.filtered().len();
        assert!(narrowed > 0 && narrowed < filter(&all, "").len(), "typing narrows the list");
        assert_eq!(narrowed, filter(&all, "terminal").len(), "same as an uncached filter");
        for _ in 0.."terminal".len() {
            st.backspace();
        }
        assert_eq!(st.filtered().len(), filter(&all, "").len(), "deleting the search brings the list back");
        // A category chosen without going through a Store method (as the tests below do) is seen.
        let cat = st.categories.iter().position(|c| *c != all && matches!(c, Side::Category(_))).unwrap();
        st.cat_index = cat;
        assert_eq!(st.filtered().len(), filter(&st.categories[cat], "").len());
    }

    #[test]
    fn search_filters_and_clicks_hit_what_is_drawn() {
        let (w, h) = (110, 30);
        let app = with_releases();
        let mut st = Store::new();
        assert!(st.filtered().len() > 600);
        for c in app.name.chars() {
            st.type_char(c);
        }
        assert_eq!(st.selected_app().map(|a| a.name.as_str()), Some(app.name.as_str()));
        let mut s = Screen::new(w, h);
        st.render(&mut s, &Palette::default());
        let dx = details_x() + 2;
        let y = (0..h).find(|&y| s.row(y).contains("Prebuilt: https://github.com/")).expect("prebuilt line");
        assert_eq!(st.click((dx, y), w, h), Click::Menu(Links::Releases));
        let y = (0..h).find(|&y| s.row(y).trim_end().ends_with(&app.homepage)).expect("homepage line");
        assert_eq!(st.click((dx, y), w, h), Click::Menu(Links::Project));
        assert!(s.row(h - 2).contains("Alt+O: more"));
        assert_eq!(st.click((w - 5, 0), w, h), Click::UpdateList);
    }

    #[test]
    fn rows_select_then_activate_and_right_click_selects() {
        let (w, h) = (110, 30);
        let mut st = Store::new();
        assert_eq!(st.click((20, 3), w, h), Click::None);
        assert_eq!(st.click((20, 3), w, h), Click::Activate, "second click on the selected row");
        assert!(st.right_click((20, 4), h));
        assert_eq!(st.selected_app().map(|a| a.name.clone()), st.filtered().get(2).map(|a| a.name.clone()));
        assert!(!st.right_click((2, 4), h), "the sidebar has no menu");
        st.click((2, 3), w, h);
        assert!(st.filtered().len() < Store::new().filtered().len(), "a category narrows the list");
    }

    /// WMCAT-010: the details name the lists, and from: narrows to one list,
    /// combined with the other words.
    #[test]
    fn listed_by_line_and_from_filter() {
        let mut st = Store::new();
        let all = st.filtered().len();
        for c in "from:trove".chars() {
            st.type_char(c);
        }
        let trove = st.filtered();
        assert!(!trove.is_empty() && trove.len() < all);
        assert!(trove.iter().all(|a| catalog::listed_by(a).contains(&"Terminal Trove")));
        let mut s = Screen::new(110, 30);
        st.render(&mut s, &Palette::default());
        assert!((0..30).any(|y| s.row(y).contains("Listed by: ") && s.row(y).contains("Terminal Trove")));
        for c in " git".chars() {
            st.type_char(c);
        }
        let both = st.filtered();
        assert!(!both.is_empty() && both.len() < trove.len());
        assert!(both.iter().all(|a| (a.name.to_lowercase() + &a.description.to_lowercase()).contains("git")));
        st.set_query("from:tetron");
        assert!(st.filtered().iter().all(|a| catalog::listed_by(a) == ["tetron"]));
    }

    /// ASSTO-003: a collection in the sidebar lists its own apps, and the top
    /// row says whether it is chosen and how many apps are missing.
    #[test]
    fn collection_sidebar_entry_lists_its_apps() {
        let mut st = Store::new();
        st.cat_index = st.categories.iter().position(|c| *c == Side::Collection("recommended".into())).unwrap();
        st.side_changed();
        assert_eq!(st.collection(), Some("recommended"));
        let apps = st.filtered();
        let members = catalog::collection_apps("recommended");
        assert!(!apps.is_empty() && apps.iter().all(|a| members.contains(&a.id.as_str()) || members.contains(&a.name.as_str())));
        let mut s = Screen::new(120, 30);
        st.render(&mut s, &Palette::default());
        assert!(s.row(0).contains("recommended: ") && s.row(0).contains(" missing"), "{}", s.row(0));
        assert!(s.row(0).contains(HELP_BTN));
        assert!((2..30).any(|y| s.row(y).contains("\u{25C6} tetron-wm-tools")), "the full name fits the sidebar");
        assert_eq!(st.click((help_btn_x(120) + 1, 0), 120, 30), Click::Help);
        while st.collection().is_some() {
            st.prev_category();
        }
        assert!(st.coll_line.is_empty(), "a category has no collection line");
    }

    #[test]
    fn tested_line_prefers_install_tests_over_verified() {
        let app = |extra: &str| -> CatalogApp {
            serde_json::from_str(&format!(r#"{{"name":"x","bin":"x","category":"c","description":"d","homepage":"h","recipe":{{"install":"cargo install x","method":"cargo","verified":true}}{extra}}}"#)).unwrap()
        };
        assert_eq!(tested_line(&app("")).as_deref(), Some("verified \u{00B7} cargo"));
        assert_eq!(tested_line(&app(r#","status":{"debian-13":"ok","ubuntu-24.04":"ok"}"#)).as_deref(), Some("tested on debian-13, ubuntu-24.04 \u{00B7} cargo"));
        assert_eq!(tested_line(&app(r#","status":{"debian-13":"ok","ubuntu-24.04":"fail"}"#)).as_deref(), Some("Install test failed on ubuntu-24.04"));
    }
}
