//! Logique de la page d'accueil sans interface (testable sans Wayland).

/// Changement de page à la molette : on cumule les crans jusqu'à un seuil, puis on tourne une
/// page et on ignore la suite du même geste (un pavé tactile envoie des dizaines d'évènements).
#[derive(Debug, Default)]
pub struct WheelPager {
    accumulated: f32,
    /// Temps (s) du dernier changement de page, pour ignorer la fin du geste.
    last_turn: Option<f64>,
}

impl WheelPager {
    /// Seuil en « lignes » (un cran de molette vaut 1 ; un pavé tactile envoie des pixels,
    /// convertis par l'appelant à raison de 40 px par ligne).
    pub const THRESHOLD: f32 = 1.0;
    /// Pause minimale entre deux pages, en secondes.
    pub const COOLDOWN: f64 = 0.35;

    /// Ajoute un mouvement (positif = vers le bas ou la droite) au temps `now` ; renvoie
    /// `Some(true)` pour la page suivante, `Some(false)` pour la précédente.
    pub fn scroll(&mut self, delta: f32, now: f64) -> Option<bool> {
        if self.last_turn.is_some_and(|t| now - t < Self::COOLDOWN) {
            self.accumulated = 0.0;
            return None;
        }
        // Un changement de sens repart de zéro.
        if self.accumulated * delta < 0.0 {
            self.accumulated = 0.0;
        }
        self.accumulated += delta;
        if self.accumulated.abs() < Self::THRESHOLD {
            return None;
        }
        let forward = self.accumulated > 0.0;
        self.accumulated = 0.0;
        self.last_turn = Some(now);
        Some(forward)
    }
}

/// Faut-il rafraîchir un widget ? Jamais pendant un appel ; tout de suite s'il n'a jamais été
/// lu ; sinon après son intervalle, ou après une minute s'il a échoué (sans dépasser son
/// intervalle).
pub fn widget_due(
    last: Option<f64>,
    failed: bool,
    loading: bool,
    interval_s: f64,
    now: f64,
) -> bool {
    if loading {
        return false;
    }
    let Some(last) = last else { return true };
    let wait = if failed {
        interval_s.min(60.0)
    } else {
        interval_s
    };
    now - last >= wait
}

/// Page montrée par un autre écran après l'ajout d'une page à l'index `inserted` : les pages
/// suivantes glissent d'un cran, l'écran garde la même page.
pub fn page_after_insert(page: usize, inserted: usize) -> usize {
    if page >= inserted { page + 1 } else { page }
}

/// Page montrée par un écran après le retrait de la page `removed` (il en reste `remaining`) :
/// les pages suivantes reculent d'un cran ; l'écran qui montrait la page retirée passe à la
/// suivante, ou à la précédente si c'était la dernière.
pub fn page_after_remove(page: usize, removed: usize, remaining: usize) -> usize {
    let page = if page > removed { page - 1 } else { page };
    page.min(remaining.saturating_sub(1))
}

/// Molette avec des pages à gauche : `left` > 0 = page de gauche (1 la plus proche), sinon
/// `page` parmi `pages` pages d'accueil. Renvoie la nouvelle position, sans boucler.
pub fn scroll_position(
    left: usize,
    page: usize,
    forward: bool,
    left_count: usize,
    pages: usize,
) -> (usize, usize) {
    let last = pages.saturating_sub(1);
    let page = page.min(last);
    match (left, forward) {
        (0, true) => (0, (page + 1).min(last)),
        (0, false) if page > 0 => (0, page - 1),
        (0, false) => (usize::from(left_count > 0), 0),
        (k, true) => (k - 1, 0),
        (k, false) => ((k + 1).min(left_count), 0),
    }
}

/// Sens d'un geste de molette (ou de pavé tactile).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Navigation PX3 : à l'horizontale, on change de page de l'accueil (la page d'un Screen State
/// est seule, l'horizontale n'y fait rien) ; à la verticale, on passe de l'accueil (`left` = 0)
/// aux pages des états actifs ou en pause (1 = le plus proche), vers le bas si `forward`. La
/// page de l'accueil est gardée pour le retour.
pub fn spaces_position(
    left: usize,
    page: usize,
    axis: Axis,
    forward: bool,
    left_count: usize,
    pages: usize,
) -> (usize, usize) {
    let last = pages.saturating_sub(1);
    let page = page.min(last);
    match axis {
        Axis::Horizontal if left == 0 => {
            let page = if forward {
                (page + 1).min(last)
            } else {
                page.saturating_sub(1)
            };
            (0, page)
        }
        Axis::Horizontal => (left.min(left_count), page),
        Axis::Vertical if forward => ((left + 1).min(left_count), page),
        Axis::Vertical => (left.saturating_sub(1).min(left_count), page),
    }
}

/// Place de la page montrée, pour le glissement du fond (LNX-77) : de -1 à 1 sur chaque axe.
/// PX1 (`spaces` faux) : une seule file à l'horizontale, des pages d'états (à gauche) à la
/// dernière page de l'accueil. PX3 : les pages de l'accueil à l'horizontale, l'accueil puis les
/// états à la verticale. Une seule place sur un axe : 0 (centre).
pub fn view_fraction(
    left: usize,
    page: usize,
    left_count: usize,
    pages: usize,
    spaces: bool,
) -> (f64, f64) {
    let spread = |i: usize, n: usize| {
        if n <= 1 {
            0.0
        } else {
            (2.0 * i.min(n - 1) as f64 / (n - 1) as f64) - 1.0
        }
    };
    let pages = pages.max(1);
    let left = left.min(left_count);
    if spaces {
        (spread(page, pages), spread(left, left_count + 1))
    } else {
        let at = if left > 0 {
            left_count - left
        } else {
            left_count + page
        };
        (spread(at, left_count + pages), 0.0)
    }
}

/// Nombre de colonnes de la grille pour une largeur disponible (pixels logiques).
pub fn columns(width: f32, tile: f32, spacing: f32) -> usize {
    (((width + spacing) / (tile + spacing)).floor() as usize).clamp(1, 12)
}

/// Durée d'une annonce de bascule (SS2), en secondes.
pub const ANNOUNCE_SECS: f64 = 6.0;

/// État à annoncer (SS2) quand l'actif passe de `before` à `after` : seulement un état qui
/// démarre de lui-même (déclencheur). Un état activé par l'utilisateur, une reprise du même
/// état ou une fin ne s'annoncent pas.
pub fn announced(
    before: Option<&phasma_core::states::ActiveState>,
    after: Option<&phasma_core::states::ActiveState>,
) -> Option<String> {
    let a = after?;
    let started = before.is_none_or(|b| b.state_id != a.state_id);
    (started && a.source == phasma_core::states::ActivationSource::Trigger)
        .then(|| a.state_id.clone())
}
/// Pixels RGBA d'un masque en niveaux de gris (veille VR2) : couleur `rgb` (0 à 1) partout,
/// opacité = valeur du masque × `strength`. Le noir du masque devient transparent.
pub fn tint_mask(mask: &[u8], rgb: [f32; 3], strength: f32) -> Vec<u8> {
    let c = rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    let k = strength.clamp(0.0, 1.0);
    // Table des 256 opacités : la boucle reste rapide même compilée sans optimisation.
    let alpha: Vec<u8> = (0..=255u8).map(|m| (m as f32 * k).round() as u8).collect();
    let mut out = Vec::with_capacity(mask.len() * 4);
    for &m in mask {
        out.extend_from_slice(&[c[0], c[1], c[2], alpha[m as usize]]);
    }
    out
}

/// Une entrée du menu du clic droit sur l'accueil (LNX-92).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    /// Lancer l'app.
    Open,
    /// La retirer de la page (elle reste installée).
    Remove,
    /// La passer à la page voisine (pages activées seulement).
    MovePrevious,
    MoveNext,
    /// Ouvrir le lanceur pour y ajouter des apps (clic droit sur une app).
    AddApps,
    /// Mode « Modifier » : widgets à placer, pages à ajouter ou retirer.
    EditHome,
    NewPage,
    RemovePage,
    /// Activer (`true`) ou couper les pages (LNX-90).
    Paged(bool),
}

impl MenuItem {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Ouvrir",
            Self::Remove => "Retirer de l'accueil",
            Self::MovePrevious => "Vers la page précédente",
            Self::MoveNext => "Vers la page suivante",
            Self::AddApps => "Ajouter des apps…",
            Self::EditHome => "Modifier l'accueil",
            Self::NewPage => "Nouvelle page",
            Self::RemovePage => "Retirer cette page",
            Self::Paged(true) => "Utiliser plusieurs pages",
            Self::Paged(false) => "Une seule page",
        }
    }
}

/// Menu d'une app posée sur la page `page` (sur `pages` pages, `paged` : pages activées).
pub fn app_menu(paged: bool, page: usize, pages: usize) -> Vec<MenuItem> {
    let mut items = vec![MenuItem::Open, MenuItem::Remove];
    if paged && page > 0 {
        items.push(MenuItem::MovePrevious);
    }
    if paged && page + 1 < pages {
        items.push(MenuItem::MoveNext);
    }
    items
}

/// Menu du fond de l'accueil.
pub fn desk_menu(paged: bool, pages: usize) -> Vec<MenuItem> {
    let mut items = vec![MenuItem::AddApps, MenuItem::EditHome];
    if paged {
        items.push(MenuItem::NewPage);
        if pages > 1 {
            items.push(MenuItem::RemovePage);
        }
    }
    items.push(MenuItem::Paged(!paged));
    items
}

/// Coin haut-gauche d'un menu de taille `menu` ouvert en `at`, gardé dans l'écran `screen`.
pub fn menu_origin(at: (f32, f32), menu: (f32, f32), screen: (f32, f32)) -> (f32, f32) {
    let x = at.0.min(screen.0 - menu.0).max(0.0);
    let y = at.1.min(screen.1 - menu.1).max(0.0);
    (x, y)
}

/// Distance (px) qu'il faut parcourir, bouton tenu, pour qu'un clic sur une app devienne un
/// glisser (LNX-93) : en deçà, c'est une sélection.
pub const DRAG_START: f32 = 8.0;
/// Bande (px) du bord gauche ou droit de l'écran où une app glissée change de page.
pub const EDGE: f32 = 32.0;

/// Attente au bord avant de changer de page : plus longue avec plusieurs écrans, pour passer
/// d'un écran à l'autre sans tourner la page (retours de l'ISO).
pub fn edge_hold_secs(screens: usize) -> f64 {
    if screens > 1 { 1.0 } else { 0.6 }
}

/// Une app glissée tenue au bord de l'écran : tourne la page après `hold` secondes, puis de
/// nouveau toutes les `hold` secondes tant qu'elle y reste.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct EdgeHold {
    /// Bord tenu (`true` : à droite, page suivante) et depuis quand.
    held: Option<(bool, f64)>,
}

impl EdgeHold {
    /// Pointeur en `x` sur un écran de `width` px, au temps `now` (s). Renvoie le sens de la
    /// page à montrer quand l'attente est finie.
    pub fn update(&mut self, x: f32, width: f32, now: f64, hold: f64) -> Option<bool> {
        let side = if x <= EDGE {
            Some(false)
        } else if x >= width - EDGE {
            Some(true)
        } else {
            None
        };
        match (side, self.held) {
            (None, _) => {
                self.held = None;
                None
            }
            (Some(s), Some((h, since))) if s == h => {
                if now - since >= hold {
                    self.held = Some((s, now));
                    Some(s)
                } else {
                    None
                }
            }
            (Some(s), _) => {
                self.held = Some((s, now));
                None
            }
        }
    }
}

/// Place d'une app glissée lâchée sur `onto` dans une page qui contient `apps` (l'app glissée
/// comprise si elle vient de cette page). L'app passe après `onto` si elle était avant, sinon
/// avant. `None` : à la fin (lâchée sur le vide d'une autre page) ; `Some(place actuelle)` :
/// rien ne bouge.
pub fn drop_index(apps: &[String], dragged: &str, onto: Option<&str>) -> Option<usize> {
    let from = apps.iter().position(|a| a == dragged);
    let Some(onto) = onto.filter(|o| *o != dragged) else {
        // Sur elle-même, ou sur le vide de sa propre page : elle reste où elle est.
        return from;
    };
    let rest: Vec<&String> = apps.iter().filter(|a| *a != dragged).collect();
    let target = rest.iter().position(|a| *a == onto)?;
    let was_before =
        from.is_some_and(|f| apps.iter().position(|a| a == onto).is_some_and(|o| f < o));
    Some(if was_before { target + 1 } else { target })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_becomes_tinted_lines_on_transparent() {
        let px = tint_mask(&[0, 255, 128], [1.0, 0.5, 0.0], 0.5);
        assert_eq!(px.len(), 12);
        assert_eq!(
            &px[0..4],
            &[255, 128, 0, 0],
            "hors des traits : transparent"
        );
        assert_eq!(&px[4..8], &[255, 128, 0, 128]);
        assert_eq!(px[11], 64);
    }

    #[test]
    fn spaces_pages_across_states_down() {
        use Axis::{Horizontal as H, Vertical as V};
        // Deux pages d'accueil, deux états : l'horizontale tourne les pages, sans aller aux états.
        assert_eq!(spaces_position(0, 0, H, true, 2, 2), (0, 1));
        assert_eq!(spaces_position(0, 1, H, true, 2, 2), (0, 1));
        assert_eq!(spaces_position(0, 0, H, false, 2, 2), (0, 0));
        // La verticale descend vers les états en gardant la page, et remonte à l'accueil.
        assert_eq!(spaces_position(0, 1, V, true, 2, 2), (1, 1));
        assert_eq!(spaces_position(1, 1, V, true, 2, 2), (2, 1));
        assert_eq!(spaces_position(2, 1, V, true, 2, 2), (2, 1));
        assert_eq!(spaces_position(2, 1, V, false, 2, 2), (1, 1));
        assert_eq!(spaces_position(1, 1, V, false, 2, 2), (0, 1));
        // Sur la page d'un état, l'horizontale ne fait rien.
        assert_eq!(spaces_position(1, 0, H, true, 2, 2), (1, 0));
        // Aucun état : la verticale reste sur l'accueil ; un état disparu ramène à l'accueil.
        assert_eq!(spaces_position(0, 0, V, true, 0, 2), (0, 0));
        assert_eq!(spaces_position(2, 0, V, false, 0, 2), (0, 0));
    }

    #[test]
    fn view_follows_the_page_shown() {
        // Une seule page, sans état : centre.
        assert_eq!(view_fraction(0, 0, 0, 1, false), (0.0, 0.0));
        // PX1 : deux états à gauche, trois pages ; la file va de l'état le plus lointain (-1) à la
        // dernière page (1).
        assert_eq!(view_fraction(2, 0, 2, 3, false), (-1.0, 0.0));
        assert_eq!(view_fraction(0, 0, 2, 3, false), (0.0, 0.0));
        assert_eq!(view_fraction(0, 2, 2, 3, false), (1.0, 0.0));
        // PX3 : pages à l'horizontale, accueil (-1) puis états à la verticale.
        assert_eq!(view_fraction(0, 1, 2, 3, true), (0.0, -1.0));
        assert_eq!(view_fraction(2, 1, 2, 3, true), (0.0, 1.0));
        assert_eq!(view_fraction(1, 0, 2, 3, true), (-1.0, 0.0));
        // Sans état, la verticale reste au centre ; une place hors limites est ramenée.
        assert_eq!(view_fraction(0, 9, 0, 2, true), (1.0, 0.0));
        assert_eq!(view_fraction(5, 0, 1, 2, true), (-1.0, 1.0));
    }

    #[test]
    fn one_notch_turns_one_page() {
        let mut w = WheelPager::default();
        assert_eq!(w.scroll(1.0, 0.0), Some(true));
        // La suite du même geste est ignorée.
        assert_eq!(w.scroll(1.0, 0.1), None);
        assert_eq!(w.scroll(-1.0, 1.0), Some(false));
    }

    #[test]
    fn touchpad_needs_a_full_line() {
        let mut w = WheelPager::default();
        assert_eq!(w.scroll(0.4, 0.0), None);
        assert_eq!(w.scroll(0.4, 0.01), None);
        // Changement de sens : on repart de zéro.
        assert_eq!(w.scroll(-0.4, 0.02), None);
        assert_eq!(w.scroll(-0.7, 0.03), Some(false));
    }

    #[test]
    fn widget_refresh() {
        assert!(widget_due(None, false, false, 900.0, 0.0));
        assert!(!widget_due(None, false, true, 900.0, 0.0), "appel en cours");
        assert!(!widget_due(Some(0.0), false, false, 900.0, 899.0));
        assert!(widget_due(Some(0.0), false, false, 900.0, 900.0));
        // Après un échec, nouvel essai au bout d'une minute.
        assert!(widget_due(Some(0.0), true, false, 900.0, 60.0));
        assert!(!widget_due(Some(0.0), true, false, 900.0, 59.0));
    }

    #[test]
    fn screens_keep_their_page_when_pages_change() {
        // Trois pages, un écran sur la page 2 (index 1) ; ajout d'une page après la page 1.
        assert_eq!(page_after_insert(1, 1), 2);
        assert_eq!(page_after_insert(0, 1), 0);
        // Retrait de la page 1 (index 0) : l'écran sur l'index 2 passe à 1.
        assert_eq!(page_after_remove(2, 0, 2), 1);
        // Retrait de la page montrée : la suivante prend sa place…
        assert_eq!(page_after_remove(1, 1, 2), 1);
        // … ou la précédente si c'était la dernière.
        assert_eq!(page_after_remove(2, 2, 2), 1);
        assert_eq!(page_after_remove(0, 0, 1), 0);
    }

    #[test]
    fn scrolling_reaches_the_left_pages() {
        // Deux pages d'accueil, deux pages de gauche.
        assert_eq!(scroll_position(0, 1, false, 2, 2), (0, 0));
        assert_eq!(scroll_position(0, 0, false, 2, 2), (1, 0));
        assert_eq!(scroll_position(1, 0, false, 2, 2), (2, 0));
        assert_eq!(scroll_position(2, 0, false, 2, 2), (2, 0), "pas de boucle");
        assert_eq!(scroll_position(2, 0, true, 2, 2), (1, 0));
        assert_eq!(scroll_position(1, 0, true, 2, 2), (0, 0));
        assert_eq!(scroll_position(0, 0, true, 2, 2), (0, 1));
        assert_eq!(scroll_position(0, 1, true, 2, 2), (0, 1));
        // Sans page de gauche : on reste sur la première page.
        assert_eq!(scroll_position(0, 0, false, 0, 2), (0, 0));
        // État qui remplace l'accueil : une seule « page d'accueil ».
        assert_eq!(scroll_position(0, 3, true, 0, 1), (0, 0));
    }

    #[test]
    fn grid_columns() {
        // 13 colonnes tiendraient : bornées à 12.
        assert_eq!(columns(1920.0, 120.0, 24.0), 12);
        assert_eq!(columns(600.0, 120.0, 24.0), 4);
        assert_eq!(columns(10.0, 120.0, 24.0), 1);
    }

    #[test]
    fn only_states_that_start_by_themselves_are_announced() {
        use phasma_core::states::{ActivationSource, ActiveState};
        let st = |id: &str, source| ActiveState {
            state_id: id.into(),
            source,
            ends_with_event: true,
            activated_at: 0,
        };
        let f1 = st("f1", ActivationSource::Trigger);
        let user = st("lecture", ActivationSource::User);
        assert_eq!(announced(None, Some(&f1)), Some("f1".into()));
        assert_eq!(announced(Some(&user), Some(&f1)), Some("f1".into()));
        assert_eq!(announced(Some(&f1), Some(&f1)), None, "déjà actif");
        assert_eq!(announced(None, Some(&user)), None, "choisi à la main");
        assert_eq!(announced(Some(&f1), None), None, "fin");
    }

    #[test]
    fn app_menu_moves_only_between_existing_pages() {
        use MenuItem::*;
        assert_eq!(app_menu(false, 0, 3), vec![Open, Remove], "pages coupées");
        assert_eq!(app_menu(true, 0, 1), vec![Open, Remove]);
        assert_eq!(app_menu(true, 0, 2), vec![Open, Remove, MoveNext]);
        assert_eq!(
            app_menu(true, 1, 3),
            vec![Open, Remove, MovePrevious, MoveNext]
        );
        assert_eq!(app_menu(true, 2, 3), vec![Open, Remove, MovePrevious]);
    }

    #[test]
    fn desk_menu_follows_the_pages_option() {
        use MenuItem::*;
        assert_eq!(desk_menu(false, 2), vec![AddApps, EditHome, Paged(true)]);
        assert_eq!(
            desk_menu(true, 1),
            vec![AddApps, EditHome, NewPage, Paged(false)]
        );
        assert_eq!(
            desk_menu(true, 2),
            vec![AddApps, EditHome, NewPage, RemovePage, Paged(false)]
        );
        assert_eq!(Paged(true).label(), "Utiliser plusieurs pages");
    }

    #[test]
    fn menu_stays_on_screen() {
        let menu = (220.0, 160.0);
        let screen = (1280.0, 720.0);
        assert_eq!(menu_origin((100.0, 100.0), menu, screen), (100.0, 100.0));
        assert_eq!(menu_origin((1200.0, 700.0), menu, screen), (1060.0, 560.0));
        // Écran plus petit que le menu : collé en haut à gauche.
        assert_eq!(menu_origin((50.0, 50.0), menu, (200.0, 100.0)), (0.0, 0.0));
    }

    #[test]
    fn edge_turns_the_page_after_holding() {
        let mut e = EdgeHold::default();
        let w = 1280.0;
        assert_eq!(e.update(640.0, w, 0.0, 0.6), None, "au milieu");
        assert_eq!(e.update(1270.0, w, 1.0, 0.6), None, "arrivé au bord droit");
        assert_eq!(e.update(1275.0, w, 1.5, 0.6), None, "pas encore");
        assert_eq!(e.update(1275.0, w, 1.6, 0.6), Some(true), "tenu 0,6 s");
        assert_eq!(e.update(1275.0, w, 2.0, 0.6), None, "attente reprise");
        assert_eq!(e.update(1275.0, w, 2.2, 0.6), Some(true), "et encore");
        // Quitter le bord remet l'attente à zéro ; le bord gauche tourne en arrière.
        assert_eq!(e.update(600.0, w, 2.3, 0.6), None);
        assert_eq!(e.update(10.0, w, 2.4, 0.6), None);
        assert_eq!(e.update(10.0, w, 3.0, 0.6), Some(false));
        assert!(edge_hold_secs(2) > edge_hold_secs(1));
    }

    #[test]
    fn dropped_app_lands_next_to_the_target() {
        let page: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        // a lâchée sur c : après c.
        assert_eq!(drop_index(&page, "a", Some("c")), Some(2));
        // c lâchée sur a : avant a.
        assert_eq!(drop_index(&page, "c", Some("a")), Some(0));
        // a lâchée sur b, sa voisine : elles s'échangent.
        assert_eq!(drop_index(&page, "a", Some("b")), Some(1));
        // Sur elle-même ou sur le vide : rien ne bouge.
        assert_eq!(drop_index(&page, "b", Some("b")), Some(1));
        assert_eq!(drop_index(&page, "b", None), Some(1));
        // Venue d'une autre page : avant la cible, ou à la fin.
        assert_eq!(drop_index(&page, "x", Some("b")), Some(1));
        assert_eq!(drop_index(&page, "x", None), None);
    }
}
