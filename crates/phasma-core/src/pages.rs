//! Pages d'accueil (LNX-32) : comme sur Android, plusieurs pages, chacune avec ses propres apps
//! (et plus tard ses widgets). Distinct des bureaux virtuels de COSMIC, qui regroupent des
//! fenêtres : une page change ce qui est posé sur le fond.
//!
//! Pur : le modèle et ses opérations. Le fichier (`~/.config/phasma/pages.toml`) est lu et écrit
//! par `phasma-shell`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Applications mises sur la première page quand rien n'est encore réglé, si elles sont
/// installées (dans cet ordre).
pub const DEFAULT_FAVORITES: [&str; 8] = [
    "org.mozilla.firefox",
    "firefox",
    "com.system76.CosmicFiles",
    "com.system76.CosmicTerm",
    "com.system76.CosmicEdit",
    "com.system76.CosmicStore",
    "com.system76.CosmicSettings",
    "org.gnome.Nautilus",
];

#[derive(Debug, Error, PartialEq)]
pub enum PageError {
    #[error("page {0} inexistante")]
    NoPage(usize),
    #[error("l'app {0} est déjà sur la page {1}")]
    AlreadyThere(String, usize),
    #[error("l'app {0} n'est pas sur la page {1}")]
    NotThere(String, usize),
    #[error("il faut garder au moins une page")]
    LastPage,
    #[error("au plus {0} pages")]
    TooManyPages(usize),
    #[error("le widget {0} est déjà sur la page {1}")]
    WidgetAlreadyThere(String, usize),
    #[error("le widget {0} n'est pas sur la page {1}")]
    WidgetNotThere(String, usize),
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    /// Nom affiché (facultatif).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Identifiants des apps (voir `apps::DesktopEntry::id`), dans l'ordre d'affichage.
    pub apps: Vec<String>,
    /// Identifiants des widgets (`widget::WidgetDefinition::id`) posés sur la page.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub widgets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Home {
    /// Page montrée à l'ouverture (index dans `pages`).
    pub home: usize,
    #[serde(rename = "page")]
    pub pages: Vec<Page>,
}

impl Default for Home {
    fn default() -> Self {
        Self {
            home: 0,
            pages: vec![Page::default()],
        }
    }
}

impl Home {
    /// Nombre maximal de pages (le Android en accepte autant ; borne pour l'affichage des points).
    pub const MAX_PAGES: usize = 12;

    /// Première installation : les favoris installés sur la page d'accueil, et une deuxième page
    /// vide pour montrer qu'on peut en avoir plusieurs.
    pub fn first_run<'a>(installed: impl IntoIterator<Item = &'a str>) -> Self {
        let installed: HashSet<&str> = installed.into_iter().collect();
        let mut apps: Vec<String> = Vec::new();
        for id in DEFAULT_FAVORITES {
            // Firefox existe sous deux identifiants selon la distribution : un seul suffit.
            let firefox_twice = id == "firefox" && apps.iter().any(|a| a == "org.mozilla.firefox");
            if installed.contains(id) && !firefox_twice {
                apps.push(id.to_string());
            }
        }
        Self {
            home: 0,
            pages: vec![
                Page {
                    name: None,
                    apps,
                    widgets: Vec::new(),
                },
                Page::default(),
            ],
        }
    }

    /// Remet l'état dans les bornes après lecture d'un fichier édité à la main : au moins une
    /// page, `home` valide, pas de doublon d'app sur une même page.
    pub fn normalized(mut self) -> Self {
        if self.pages.is_empty() {
            self.pages.push(Page::default());
        }
        self.pages.truncate(Self::MAX_PAGES);
        if self.home >= self.pages.len() {
            self.home = 0;
        }
        for page in &mut self.pages {
            let mut seen = HashSet::new();
            page.apps.retain(|a| seen.insert(a.clone()));
            let mut seen = HashSet::new();
            page.widgets.retain(|w| seen.insert(w.clone()));
        }
        self
    }

    fn page_mut(&mut self, page: usize) -> Result<&mut Page, PageError> {
        self.pages.get_mut(page).ok_or(PageError::NoPage(page))
    }

    /// Ajoute une app sur une page (à la fin, ou à `position`). Une même app peut être sur
    /// plusieurs pages, mais une seule fois par page.
    pub fn add_app(
        &mut self,
        page: usize,
        app: &str,
        position: Option<usize>,
    ) -> Result<(), PageError> {
        let p = self.page_mut(page)?;
        if p.apps.iter().any(|a| a == app) {
            return Err(PageError::AlreadyThere(app.into(), page));
        }
        let at = position.unwrap_or(p.apps.len()).min(p.apps.len());
        p.apps.insert(at, app.to_string());
        Ok(())
    }

    pub fn remove_app(&mut self, page: usize, app: &str) -> Result<(), PageError> {
        let p = self.page_mut(page)?;
        let i = p
            .apps
            .iter()
            .position(|a| a == app)
            .ok_or_else(|| PageError::NotThere(app.into(), page))?;
        p.apps.remove(i);
        Ok(())
    }

    /// Pose un widget sur une page (à la fin). Un même widget peut être sur plusieurs pages.
    pub fn add_widget(&mut self, page: usize, widget: &str) -> Result<(), PageError> {
        let p = self.page_mut(page)?;
        if p.widgets.iter().any(|w| w == widget) {
            return Err(PageError::WidgetAlreadyThere(widget.into(), page));
        }
        p.widgets.push(widget.to_string());
        Ok(())
    }

    pub fn remove_widget(&mut self, page: usize, widget: &str) -> Result<(), PageError> {
        let p = self.page_mut(page)?;
        let i = p
            .widgets
            .iter()
            .position(|w| w == widget)
            .ok_or_else(|| PageError::WidgetNotThere(widget.into(), page))?;
        p.widgets.remove(i);
        Ok(())
    }

    /// Widgets montrés sur au moins une page (à rafraîchir).
    pub fn all_widgets(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for w in self.pages.iter().flat_map(|p| &p.widgets) {
            if !out.contains(&w.as_str()) {
                out.push(w);
            }
        }
        out
    }

    /// Déplace une app d'une page à l'autre (ou dans la même page, à `position`).
    pub fn move_app(
        &mut self,
        from: usize,
        app: &str,
        to: usize,
        position: Option<usize>,
    ) -> Result<(), PageError> {
        if to >= self.pages.len() {
            return Err(PageError::NoPage(to));
        }
        if from != to && self.pages[to].apps.iter().any(|a| a == app) {
            return Err(PageError::AlreadyThere(app.into(), to));
        }
        self.remove_app(from, app)?;
        self.add_app(to, app, position)
    }

    /// Ajoute une page vide après `after` (à la fin si `None`) ; renvoie son index.
    pub fn add_page(&mut self, after: Option<usize>) -> Result<usize, PageError> {
        if self.pages.len() >= Self::MAX_PAGES {
            return Err(PageError::TooManyPages(Self::MAX_PAGES));
        }
        let at = after.map_or(self.pages.len(), |a| (a + 1).min(self.pages.len()));
        self.pages.insert(at, Page::default());
        if at <= self.home {
            self.home += 1;
        }
        Ok(at)
    }

    /// Supprime une page et ses raccourcis (les apps restent installées).
    pub fn remove_page(&mut self, page: usize) -> Result<(), PageError> {
        if page >= self.pages.len() {
            return Err(PageError::NoPage(page));
        }
        if self.pages.len() == 1 {
            return Err(PageError::LastPage);
        }
        self.pages.remove(page);
        if self.home > page || self.home >= self.pages.len() {
            self.home = self.home.saturating_sub(1);
        }
        Ok(())
    }

    /// Apps d'une page encore installées (une app désinstallée reste dans le fichier, au cas où
    /// elle reviendrait, mais n'est pas affichée).
    pub fn visible_apps<'a>(&'a self, page: usize, installed: &HashSet<&str>) -> Vec<&'a str> {
        self.pages.get(page).map_or_else(Vec::new, |p| {
            p.apps
                .iter()
                .map(String::as_str)
                .filter(|a| installed.contains(a))
                .collect()
        })
    }

    /// Page suivante ou précédente, sans boucler (comme l'accueil Android).
    pub fn neighbour(&self, page: usize, forward: bool) -> usize {
        if forward {
            (page + 1).min(self.pages.len().saturating_sub(1))
        } else {
            page.saturating_sub(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home3() -> Home {
        Home {
            home: 1,
            pages: vec![
                Page {
                    name: Some("Travail".into()),
                    apps: vec!["a".into(), "b".into()],
                    widgets: vec![],
                },
                Page {
                    name: None,
                    apps: vec!["c".into()],
                    widgets: vec![],
                },
                Page::default(),
            ],
        }
    }

    #[test]
    fn first_run_uses_installed_favorites() {
        let h = Home::first_run([
            "firefox",
            "org.mozilla.firefox",
            "com.system76.CosmicTerm",
            "gimp",
        ]);
        assert_eq!(h.pages.len(), 2);
        assert_eq!(
            h.pages[0].apps,
            ["org.mozilla.firefox", "com.system76.CosmicTerm"]
        );
        assert!(h.pages[1].apps.is_empty());
        // Seul « firefox » installé : il est pris.
        let h = Home::first_run(["firefox"]);
        assert_eq!(h.pages[0].apps, ["firefox"]);
    }

    #[test]
    fn different_apps_on_each_page() {
        let mut h = home3();
        h.add_app(2, "d", None).unwrap();
        h.add_app(2, "a", Some(0)).unwrap();
        assert_eq!(h.pages[2].apps, ["a", "d"]);
        assert_eq!(
            h.add_app(2, "d", None),
            Err(PageError::AlreadyThere("d".into(), 2))
        );
        h.move_app(0, "b", 1, Some(0)).unwrap();
        assert_eq!(h.pages[0].apps, ["a"]);
        assert_eq!(h.pages[1].apps, ["b", "c"]);
        // Réordonner dans la même page.
        h.move_app(1, "c", 1, Some(0)).unwrap();
        assert_eq!(h.pages[1].apps, ["c", "b"]);
        assert_eq!(
            h.move_app(0, "a", 2, None),
            Err(PageError::AlreadyThere("a".into(), 2))
        );
        assert_eq!(h.pages[0].apps, ["a"], "rien ne bouge en cas de refus");
        assert_eq!(
            h.remove_app(0, "zz"),
            Err(PageError::NotThere("zz".into(), 0))
        );
        assert_eq!(h.add_app(9, "x", None), Err(PageError::NoPage(9)));
    }

    #[test]
    fn pages_added_and_removed_keep_home_on_the_same_page() {
        let mut h = home3();
        assert_eq!(h.add_page(Some(0)).unwrap(), 1);
        assert_eq!(h.home, 2, "la page d'accueil a glissé d'un cran");
        assert_eq!(h.pages[2].apps, ["c"]);
        h.remove_page(0).unwrap();
        assert_eq!(h.home, 1);
        assert_eq!(h.pages[h.home].apps, ["c"]);
        // Supprimer la page d'accueil : la suivante prend sa place.
        h.remove_page(1).unwrap();
        assert_eq!(h.home, 1);
        h.remove_page(1).unwrap();
        assert_eq!(h.home, 0, "plus de page suivante : la précédente");
        assert_eq!(h.remove_page(0), Err(PageError::LastPage));
        assert_eq!(h.add_page(None).unwrap(), 1);
        assert_eq!(h.home, 0);
        let mut full = Home::default();
        for _ in 1..Home::MAX_PAGES {
            full.add_page(None).unwrap();
        }
        assert_eq!(
            full.add_page(None),
            Err(PageError::TooManyPages(Home::MAX_PAGES))
        );
    }

    #[test]
    fn uninstalled_apps_are_hidden_not_forgotten() {
        let h = home3();
        let installed: HashSet<&str> = ["b", "c"].into_iter().collect();
        assert_eq!(h.visible_apps(0, &installed), ["b"]);
        assert_eq!(h.pages[0].apps.len(), 2);
        assert!(h.visible_apps(7, &installed).is_empty());
    }

    #[test]
    fn hand_edited_files_are_repaired() {
        let h = Home {
            home: 5,
            pages: vec![Page {
                name: None,
                apps: vec!["a".into(), "a".into(), "b".into()],
                widgets: vec![],
            }],
        }
        .normalized();
        assert_eq!(h.home, 0);
        assert_eq!(h.pages[0].apps, ["a", "b"]);
        let empty = Home {
            home: 0,
            pages: vec![],
        }
        .normalized();
        assert_eq!(empty.pages.len(), 1);
    }

    #[test]
    fn widgets_per_page() {
        let mut h = home3();
        h.add_widget(0, "meteo").unwrap();
        h.add_widget(2, "meteo").unwrap();
        h.add_widget(2, "f1").unwrap();
        assert_eq!(
            h.add_widget(0, "meteo"),
            Err(PageError::WidgetAlreadyThere("meteo".into(), 0))
        );
        assert_eq!(h.all_widgets(), ["meteo", "f1"]);
        h.remove_widget(2, "meteo").unwrap();
        assert_eq!(h.pages[2].widgets, ["f1"]);
        assert_eq!(
            h.remove_widget(1, "f1"),
            Err(PageError::WidgetNotThere("f1".into(), 1))
        );
        assert_eq!(h.add_widget(5, "x"), Err(PageError::NoPage(5)));
    }

    #[test]
    fn neighbours_do_not_wrap() {
        let h = home3();
        assert_eq!(h.neighbour(0, false), 0);
        assert_eq!(h.neighbour(0, true), 1);
        assert_eq!(h.neighbour(2, true), 2);
    }
}
