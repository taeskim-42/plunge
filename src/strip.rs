use crate::ax;
use crate::cf::{self, Cf};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const CHOSEN_WITHIN: Duration = Duration::from_millis(1500);
const LOOK_EVERY: Duration = Duration::from_millis(40);
const BESIDE_THE_TABS: usize = 60;
const MENUS_AFTER_THE_TABS: usize = 2;
const CHOOSES_A_TAB: &str = "activateTab:";
const EMPTY_TABS: [&str; 2] = ["chrome://newtab", "chrome://new-tab-page"];
const BUBBLES: [&str; 2] = ["AXApplicationDialog", "AXApplicationAlertDialog"];

#[derive(Clone)]
pub struct Tab {
    pub el: Cf,
    pub title: String,
    pub on: bool,
}

pub struct Looks {
    pub tabs: Vec<Tab>,
    pub page: Option<Cf>,
    pages: usize,
    front: Option<usize>,
    many: bool,
    whole: bool,
    empty_tab: bool,
}

impl Looks {
    pub fn front(&self) -> Option<&Tab> {
        self.front.and_then(|i| self.tabs.get(i))
    }

    pub fn front_or_a_chosen_one(&self) -> Option<&Tab> {
        let chosen = || self.tabs.iter().find(|t| t.on);
        self.front().or_else(chosen)
    }

    pub fn shows_a_strip(&self) -> bool {
        !self.tabs.is_empty()
    }

    pub fn shows_more_than_one_page(&self) -> bool {
        self.pages > 1
    }

    pub fn many_are_chosen(&self) -> bool {
        self.many
    }

    pub fn is_whole(&self) -> bool {
        self.whole
    }

    pub fn shows_an_empty_tab(&self) -> bool {
        self.empty_tab
    }

    fn has_in_front(&self, tab: &Cf) -> bool {
        match self.front() {
            Some(front) => cf::same(&front.el, tab),
            None => !self.many && ax::is_on(tab),
        }
    }
}

pub struct Patience {
    parts: usize,
    time: Duration,
}

pub const AT_A_GLANCE: Patience = Patience {
    parts: 600,
    time: Duration::from_millis(250),
};
pub const EVERY_TAB: Patience = Patience {
    parts: 3000,
    time: Duration::from_millis(1500),
};

fn title_of(el: &Cf) -> String {
    let words = ["AXTitle", "AXDescription"].map(|a| ax::text(el, a));
    words
        .into_iter()
        .find(|w| !w.is_empty())
        .unwrap_or_default()
}

fn the_one_in_front(chosen: &[(usize, &str)], pages: &[&str]) -> Option<usize> {
    if let [(only, _)] = chosen {
        return Some(*only);
    }
    let shows = |title: &str| pages.iter().any(|p| !p.is_empty() && title.starts_with(p));
    let mut shown = chosen.iter().filter(|(_, title)| shows(title));
    let first = shown.next().map(|(i, _)| *i);
    first.filter(|_| shown.next().is_none())
}

pub fn look(window: &Cf) -> Looks {
    look_with(window, AT_A_GLANCE)
}

pub fn look_with(window: &Cf, patience: Patience) -> Looks {
    let start = Instant::now();
    let mut pages: Vec<(Cf, String)> = Vec::new();
    let mut tabs = Vec::new();
    let mut waiting = VecDeque::from([window.clone()]);
    let mut met = cf::Met::default();
    let mut empty_tab = false;
    let (mut read, mut whole) = (0, ax::text(window, "AXRole") == "AXWindow");
    while let Some(el) = waiting.pop_front() {
        if !met.for_the_first_time(&el) {
            continue;
        }
        read += 1;
        if read > patience.parts || start.elapsed() > patience.time {
            whole = false;
            break;
        }
        let is_a_bubble = || BUBBLES.contains(&ax::text(&el, "AXSubrole").as_str());
        match ax::text(&el, "AXRole").as_str() {
            "AXWebArea" => {
                let url = ax::url(&el).unwrap_or_default();
                empty_tab |= EMPTY_TABS.iter().any(|t| url.starts_with(t));
                if !crate::guard::page_of_the_browser(&url) {
                    pages.push((el.clone(), title_of(&el)));
                }
            }
            "AXRadioButton" if ax::text(&el, "AXSubrole") == "AXTabButton" => tabs.push(Tab {
                title: title_of(&el),
                on: ax::is_on(&el),
                el,
            }),
            "AXGroup" if is_a_bubble() => {}
            _ => waiting.extend(ax::children(&el)),
        }
    }
    let on = tabs.iter().enumerate().filter(|(_, t)| t.on);
    let chosen: Vec<(usize, &str)> = on.map(|(i, t)| (i, t.title.as_str())).collect();
    let titles: Vec<&str> = pages.iter().map(|(_, title)| title.as_str()).collect();
    let (front, many) = (the_one_in_front(&chosen, &titles), chosen.len() > 1);
    let name = front.map(|i| tabs[i].title.as_str());
    let titled = |(_, title): &&(Cf, String)| {
        !title.is_empty() && name.is_some_and(|n| n.starts_with(title.as_str()))
    };
    let page = pages.iter().find(titled).or(pages.first());
    Looks {
        page: page.map(|(el, _)| el.clone()),
        pages: pages.len(),
        front,
        many,
        whole,
        empty_tab,
        tabs,
    }
}

const TOO_LONG: char = '…';
const PLAYS_SOUND: [char; 2] = ['\u{1F50A}', '\u{1F507}'];

fn is_named_like(item: &str, tab: &str) -> bool {
    let item = item.trim_end_matches(|c: char| PLAYS_SOUND.contains(&c) || c.is_whitespace());
    let ends = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    let stands_there = |name: &str, cut: bool| {
        let mut places = tab.match_indices(name).map(|(at, _)| at);
        let is_a_whole_word = |at: usize| {
            let (before, after) = (&tab[..at], &tab[at + name.len()..]);
            ends(before.chars().next_back()) && (cut || ends(after.chars().next()))
        };
        let is_dots = name.chars().all(|c| c == TOO_LONG || c.is_whitespace());
        !is_dots && places.any(is_a_whole_word)
    };
    let shortened = item.split_once(TOO_LONG).map(|(start, _)| start.trim_end());
    stands_there(item, false) || shortened.is_some_and(|start| stands_there(start, true))
}

fn found_in_order(items: &[String], tabs: &[String]) -> usize {
    let mut end = items.len();
    let mut found = 0;
    for tab in tabs.iter().rev() {
        let at = items[..end].iter().rposition(|i| is_named_like(i, tab));
        found += usize::from(at.is_some());
        end = at.unwrap_or(end);
    }
    found
}

fn place_in_the_menu(items: &[String], tabs: &[String], wanted: usize) -> Option<usize> {
    if found_in_order(items, tabs) * 2 <= tabs.len() {
        return None;
    }
    let fits = |item: usize, tab: usize| {
        let item = items.get(item);
        item.is_some_and(|i| is_named_like(i, &tabs[tab]))
    };
    let named: Vec<usize> = (0..items.len()).filter(|i| fits(*i, wanted)).collect();
    if let [one] = named.as_slice() {
        return Some(*one);
    }
    let first = items.len().checked_sub(tabs.len())?;
    let all_after_it = (wanted..tabs.len()).all(|i| fits(first + i, i));
    all_after_it.then_some(first + wanted)
}

fn menu_item_of(pid: i32, tabs: &[Tab], wanted: usize) -> Option<Cf> {
    let bar = ax::menu_bar(pid)?;
    let entry = ax::children(&bar)
        .into_iter()
        .nth_back(MENUS_AFTER_THE_TABS)?;
    let menu = ax::children(&entry).into_iter().next()?;
    let mut items = ax::children(&menu);
    if items.len() > tabs.len() + BESIDE_THE_TABS {
        return None;
    }
    items.retain(|item| ax::text(item, "AXIdentifier") == CHOOSES_A_TAB);
    let names: Vec<String> = items.iter().map(title_of).collect();
    let titles: Vec<String> = tabs.iter().map(|t| t.title.clone()).collect();
    place_in_the_menu(&names, &titles, wanted).map(|at| items[at].clone())
}

fn press_in_the_menu(pid: i32, window: &Cf, tab: &Cf) -> bool {
    let start = Instant::now();
    let mut pressed = false;
    loop {
        let looks = look_with(window, EVERY_TAB);
        if looks.has_in_front(tab) {
            return true;
        }
        if start.elapsed() > CHOSEN_WITHIN {
            return false;
        }
        if !pressed {
            let wanted = looks.tabs.iter().position(|t| cf::same(&t.el, tab));
            let item = wanted.and_then(|at| menu_item_of(pid, &looks.tabs, at));
            pressed = item.is_some_and(|i| ax::press(&i));
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

pub fn choose(pid: i32, window: &Cf, tab: &Cf) -> bool {
    let in_front = ax::frontmost_pid() == Some(pid);
    let used = ax::browser_window_in_use(pid).filter(|w| !cf::same(w, window));
    if in_front && used.is_some() {
        return look(window).has_in_front(tab);
    }
    if used.is_some() {
        ax::make_main(window);
    }
    let chosen = press_in_the_menu(pid, window, tab);
    if let Some(theirs) = used {
        ax::make_main(&theirs);
    }
    chosen
}

pub fn close_button(tab: &Cf) -> Option<Cf> {
    let parts = ax::children(tab).into_iter();
    let mut buttons = parts.filter(|p| ax::text(p, "AXRole") == "AXButton");
    buttons.next_back()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn of_many_chosen_tabs_the_one_whose_page_shows_is_in_front() {
        let chosen = [(1, "Docs"), (4, "Mail - 메모리 사용량 200MB")];
        assert_eq!(the_one_in_front(&chosen, &["Mail"]), Some(4));
        assert_eq!(the_one_in_front(&chosen, &["News"]), None);
        assert_eq!(the_one_in_front(&chosen, &["Mail", "Docs"]), None);
        assert_eq!(the_one_in_front(&chosen[..1], &[]), Some(1));
        assert_eq!(the_one_in_front(&[], &["Mail"]), None);
    }

    #[test]
    fn a_tab_is_found_in_the_menu_by_its_place_and_its_name() {
        let menu = of(&[
            "New Tab to the Right",
            "Select Next Tab",
            "",
            "Mail",
            "Docs",
            "Mail",
        ]);
        let tabs = of(&["Mail", "Docs", "Mail - 메모리 사용량 200MB"]);
        assert_eq!(place_in_the_menu(&menu, &tabs, 0), Some(3));
        assert_eq!(place_in_the_menu(&menu, &tabs, 2), Some(5));
    }

    #[test]
    fn a_title_with_three_dots_of_its_own_is_found_whole() {
        let menu = of(&["Mail", "… Close Other Tabs", "Wait… what"]);
        let tabs = of(&["Mail", "… Close Other Tabs", "Wait… what - 20MB"]);
        for at in 0..3 {
            assert_eq!(place_in_the_menu(&menu, &tabs, at), Some(at));
        }
        assert!(!is_named_like("…", "… Close Other Tabs"));
        assert!(!is_named_like("Close Other", "Close Others…"));
        assert!(is_named_like(
            "A long title that is…",
            "A long title that is cut"
        ));
    }

    #[test]
    fn tabs_of_a_closed_group_stand_only_in_the_menu() {
        let menu = of(&["Select Next Tab", "", "Mail", "One", "Two", "Three", "Docs"]);
        let tabs = of(&["Mail", "Docs"]);
        assert_eq!(place_in_the_menu(&menu, &tabs, 0), Some(2));
        assert_eq!(place_in_the_menu(&menu, &tabs, 1), Some(6));
        let twice = of(&["Mail", "One", "Mail", "Docs", "News"]);
        let tabs = of(&["Mail", "Docs", "News"]);
        assert_eq!(place_in_the_menu(&twice, &tabs, 0), Some(2));
        let unclear = of(&["Mail", "Mail", "One", "Docs", "News"]);
        assert_eq!(place_in_the_menu(&unclear, &tabs, 0), None);
    }

    #[test]
    fn an_old_list_or_another_menu_is_not_used() {
        let tabs = of(&["Mail", "Docs", "New page"]);
        let old = of(&["Select Next Tab", "", "Mail", "Docs"]);
        assert_eq!(place_in_the_menu(&old, &tabs, 2), None);
        let other = of(&["Cut", "Copy", "Paste", "Find"]);
        assert_eq!(place_in_the_menu(&other, &tabs, 0), None);
        assert_eq!(place_in_the_menu(&[], &tabs, 0), None);
    }

    #[test]
    fn a_tab_says_more_than_its_title_in_every_language() {
        for tab in [
            "Mail",
            "Mail - 메모리 사용량 200MB",
            "Pestaña Mail fijada",
            "Guia \"Mail\" com som",
            "Вкладка: Mail, воспроизводится звук",
        ] {
            assert!(is_named_like("Mail", tab), "{tab}");
        }
        assert!(is_named_like(
            "A very long ti…",
            "A very long title of a page"
        ));
        assert!(is_named_like("Music \u{1F50A}", "Music - 오디오 재생 중"));
        for (item, tab) in [
            ("Mail", "Mailbox"),
            ("ail", "Mail"),
            ("…", "Mail"),
            ("", "Mail"),
        ] {
            assert!(!is_named_like(item, tab), "{item} {tab}");
        }
    }
}
