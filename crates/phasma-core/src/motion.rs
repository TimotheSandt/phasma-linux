//! Animations des surfaces de PHASMA (MB1 à MB5, LNX-79) : ce qu'une surface montre à un
//! instant de son ouverture ou de sa fermeture. Le lanceur, le tableau de bord, l'annonce d'un
//! état, les widgets posés sur le fond et la veille les suivent ; les fenêtres des autres apps
//! gardent les animations de COSMIC (Q-07).
//!
//! - MB1 Ressort : la surface monte de 40 px et dépasse un peu sa place avant de s'y poser ;
//! - MB2 Montée depuis le dock : elle part du bas de l'écran, là où est le dock, et y retourne ;
//! - MB3 Apparition : elle monte de 12 px en passant du transparent à l'opaque ;
//! - MB4 Matrice : des carrés construisent la surface en vague, puis s'effacent en vague pour
//!   montrer son contenu ; à la fermeture, dans l'autre sens ;
//! - MB5 Sobre : un fondu de 150 ms, rien d'autre (aussi « Réduire les animations »).

use crate::style::Motion;

/// Décalage de départ de MB1 (px logiques, vers le bas).
pub const SPRING_RISE: f32 = 40.0;
/// Décalage de départ de MB3.
pub const APPEAR_RISE: f32 = 12.0;
/// Côté d'un carré de MB4 (px logiques).
pub const SQUARE: f32 = 24.0;
/// Fermeture : la même courbe à l'envers, en plus court.
const CLOSE_FACTOR: f32 = 0.6;

/// Durée de l'ouverture ou de la fermeture, en millisecondes.
pub fn duration_ms(motion: Motion, closing: bool) -> u32 {
    let open = match motion {
        Motion::Spring => 520.0,
        Motion::FromDock => 340.0,
        Motion::Rise => 260.0,
        Motion::Matrix => 480.0,
        Motion::Sober => 150.0,
    };
    let ms = if closing && motion != Motion::Sober {
        open * CLOSE_FACTOR
    } else {
        open
    };
    ms as u32
}

/// Carrés de MB4 à un instant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Squares {
    /// Les carrés se posent (le contenu est caché) : front de la vague, de 0 à 1.
    Building(f32),
    /// Les carrés s'effacent sur le contenu : front de la vague, de 0 à 1.
    Clearing(f32),
}

/// Ce que montre une surface à un instant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Opacité du contenu, de 0 à 1.
    pub opacity: f32,
    /// Décalage vertical (px logiques, vers le bas si positif).
    pub dy: f32,
    /// MB4 : carrés à dessiner par-dessus, ou rien.
    pub squares: Option<Squares>,
}

impl Frame {
    /// La surface à sa place, entière.
    pub const REST: Self = Self {
        opacity: 1.0,
        dy: 0.0,
        squares: None,
    };
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// Ressort amorti : 0 au départ, 1 à la fin, un dépassement d'environ 8 % vers le tiers.
fn spring(t: f32) -> f32 {
    1.0 - (-7.5 * t).exp() * (3.0 * std::f32::consts::PI * t).cos()
}

/// Image d'une ouverture à `t` (de 0 à 1). `rise_from` : distance au dock (MB2).
fn opening(motion: Motion, t: f32, rise_from: f32) -> Frame {
    if t >= 1.0 {
        return Frame::REST;
    }
    let t = t.max(0.0);
    match motion {
        Motion::Spring => Frame {
            opacity: (t / 0.25).min(1.0),
            dy: SPRING_RISE * (1.0 - spring(t)),
            squares: None,
        },
        Motion::FromDock => Frame {
            opacity: (t / 0.4).min(1.0),
            dy: rise_from.max(0.0) * (1.0 - ease_out_cubic(t)),
            squares: None,
        },
        Motion::Rise => Frame {
            opacity: ease_out_cubic(t),
            dy: APPEAR_RISE * (1.0 - ease_out_cubic(t)),
            squares: None,
        },
        Motion::Matrix => {
            if t < 0.5 {
                Frame {
                    opacity: 0.0,
                    dy: 0.0,
                    squares: Some(Squares::Building(t * 2.0)),
                }
            } else {
                Frame {
                    opacity: 1.0,
                    dy: 0.0,
                    squares: Some(Squares::Clearing(t * 2.0 - 1.0)),
                }
            }
        }
        Motion::Sober => Frame {
            opacity: t,
            dy: 0.0,
            squares: None,
        },
    }
}

/// Fermeture demandée après `opened_ms` d'ouverture : temps de fermeture déjà « écoulé » pour
/// que la fermeture reparte de l'image atteinte (même courbe à l'envers, en plus court).
pub fn close_head_start_ms(motion: Motion, opened_ms: f32) -> f32 {
    let open = duration_ms(motion, false) as f32;
    let close = duration_ms(motion, true) as f32;
    let done = (opened_ms / open).clamp(0.0, 1.0);
    (1.0 - done) * close
}

/// Image d'une surface `elapsed_ms` après le début de son ouverture (`closing` : de sa
/// fermeture, la même courbe à l'envers). `rise_from` : distance entre la surface et le dock.
pub fn frame(motion: Motion, elapsed_ms: f32, closing: bool, rise_from: f32) -> Frame {
    let total = duration_ms(motion, closing) as f32;
    let t = (elapsed_ms / total).clamp(0.0, 1.0);
    if closing {
        if t >= 1.0 {
            // Fermée : plus rien à montrer.
            return Frame {
                opacity: 0.0,
                dy: 0.0,
                squares: None,
            };
        }
        opening(motion, 1.0 - t, rise_from)
    } else {
        opening(motion, t, rise_from)
    }
}

/// Fini : la surface est à sa place (ou fermée).
pub fn finished(motion: Motion, elapsed_ms: f32, closing: bool) -> bool {
    elapsed_ms >= duration_ms(motion, closing) as f32
}

/// Ralentissement des animations lu dans `PHASMA_MOTION_SCALE` : 1 sans valeur ou valeur
/// illisible, borné entre 1 et 20.
pub fn time_scale(value: Option<&str>) -> f32 {
    value
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(1.0, |v| v.clamp(1.0, 20.0))
}

/// Moment où la vague passe sur le carré (`col`, `row`) d'une grille `cols` × `rows`, entre 0 et
/// 1 : en diagonale depuis le coin haut gauche, avec un peu de désordre pour que la vague
/// grésille.
pub fn square_threshold(col: u32, row: u32, cols: u32, rows: u32) -> f32 {
    let x = col as f32 / cols.max(1) as f32;
    let y = row as f32 / rows.max(1) as f32;
    let diagonal = (x + y) / 2.0;
    // Désordre fixe par carré (hachage entier), entre 0 et 1.
    let mut h = col.wrapping_mul(0x9E37_79B1) ^ row.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    let noise = (h & 0xFFFF) as f32 / 65_535.0;
    (diagonal * 0.8 + noise * 0.2).clamp(0.0, 1.0)
}

/// Le carré est-il dessiné ? Il se pose quand la vague le passe, et s'efface de même.
pub fn square_shown(squares: Squares, threshold: f32) -> bool {
    match squares {
        Squares::Building(w) => threshold < w,
        Squares::Clearing(w) => threshold >= w,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Motion; 5] = [
        Motion::Spring,
        Motion::FromDock,
        Motion::Rise,
        Motion::Matrix,
        Motion::Sober,
    ];

    #[test]
    fn closing_mid_opening_resumes_from_the_same_frame() {
        // Revue de #49 : la reprise d'une fermeture en pleine ouverture n'avait pas de test.
        for m in ALL {
            let open = duration_ms(m, false) as f32;
            for done in [0.25_f32, 0.5, 0.75] {
                let opened = open * done;
                let at = frame(m, opened, false, 300.0);
                let back = frame(m, close_head_start_ms(m, opened), true, 300.0);
                assert!(
                    (at.opacity - back.opacity).abs() < 0.02,
                    "{m:?} {done} opacité"
                );
                assert!((at.dy - back.dy).abs() < 1.0, "{m:?} {done} décalage");
            }
            // Fermée avant d'avoir paru : déjà finie ; tout à fait ouverte : fermeture entière.
            assert_eq!(close_head_start_ms(m, 0.0), duration_ms(m, true) as f32);
            assert_eq!(close_head_start_ms(m, open * 2.0), 0.0);
        }
    }

    #[test]
    fn every_motion_ends_at_rest_and_starts_hidden_or_away() {
        for m in ALL {
            let end = duration_ms(m, false) as f32;
            assert_eq!(frame(m, end, false, 300.0), Frame::REST, "{m:?}");
            assert_eq!(frame(m, end + 500.0, false, 300.0), Frame::REST, "{m:?}");
            assert!(finished(m, end, false));
            assert!(!finished(m, end - 1.0, false));
            let start = frame(m, 0.0, false, 300.0);
            assert!(
                start.opacity == 0.0 || start.dy > 0.0 || start.squares.is_some(),
                "{m:?} : {start:?}"
            );
        }
    }

    #[test]
    fn time_scale_reads_a_bounded_factor() {
        assert_eq!(time_scale(None), 1.0);
        assert_eq!(time_scale(Some("8")), 8.0);
        assert_eq!(time_scale(Some(" 2.5 ")), 2.5);
        assert_eq!(time_scale(Some("100")), 20.0);
        assert_eq!(time_scale(Some("0.1")), 1.0);
        assert_eq!(time_scale(Some("vite")), 1.0);
        assert_eq!(time_scale(Some("NaN")), 1.0);
    }

    #[test]
    fn sober_is_a_150_ms_fade_only() {
        assert_eq!(duration_ms(Motion::Sober, false), 150);
        assert_eq!(duration_ms(Motion::Sober, true), 150);
        let half = frame(Motion::Sober, 75.0, false, 300.0);
        assert!((half.opacity - 0.5).abs() < 1e-3);
        assert_eq!(half.dy, 0.0);
        assert_eq!(half.squares, None);
    }

    #[test]
    fn spring_overshoots_then_settles() {
        let total = duration_ms(Motion::Spring, false) as f32;
        let dys: Vec<f32> = (0..=100)
            .map(|i| frame(Motion::Spring, total * i as f32 / 100.0, false, 0.0).dy)
            .collect();
        assert_eq!(dys[0], SPRING_RISE);
        // Dépasse sa place (décalage négatif : plus haut), d'environ 8 %.
        let lowest = dys.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(
            lowest < -0.05 * SPRING_RISE && lowest > -0.12 * SPRING_RISE,
            "{lowest}"
        );
        assert_eq!(dys[100], 0.0);
        assert!(dys[90].abs() < 0.5, "{}", dys[90]);
    }

    #[test]
    fn from_dock_rises_from_the_given_distance() {
        let start = frame(Motion::FromDock, 0.0, false, 420.0);
        assert_eq!(start.dy, 420.0);
        let mid = frame(Motion::FromDock, 170.0, false, 420.0);
        assert!(mid.dy > 0.0 && mid.dy < 420.0 * 0.2, "{mid:?}");
        // Le décalage diminue sans jamais repasser au-dessus.
        let mut last = f32::INFINITY;
        for i in 0..=34 {
            let dy = frame(Motion::FromDock, i as f32 * 10.0, false, 420.0).dy;
            assert!(dy <= last && dy >= 0.0);
            last = dy;
        }
    }

    #[test]
    fn closing_runs_the_curve_backwards_faster() {
        assert_eq!(duration_ms(Motion::Rise, true), 156);
        let open_at_70 = frame(Motion::Rise, 0.7 * 260.0, false, 0.0);
        let close_at_30 = frame(Motion::Rise, 0.3 * 156.0, true, 0.0);
        assert!((open_at_70.opacity - close_at_30.opacity).abs() < 1e-3);
        assert!((open_at_70.dy - close_at_30.dy).abs() < 1e-3);
        let gone = frame(Motion::Rise, 156.0, true, 0.0);
        assert_eq!(gone.opacity, 0.0);
        // Vers le dock, à la fermeture de MB2.
        let leaving = frame(Motion::FromDock, 150.0, true, 400.0);
        assert!(leaving.dy > 100.0, "{leaving:?}");
    }

    #[test]
    fn matrix_builds_then_clears_squares_in_a_wave() {
        let total = duration_ms(Motion::Matrix, false) as f32;
        let (cols, rows) = (20, 12);
        let shown = |f: Frame| {
            let s = f.squares.unwrap();
            let mut n = 0;
            for c in 0..cols {
                for r in 0..rows {
                    n += u32::from(square_shown(s, square_threshold(c, r, cols, rows)));
                }
            }
            n
        };
        let all = cols * rows;
        // Pose : de presque rien à tout, contenu caché.
        let early = frame(Motion::Matrix, total * 0.05, false, 0.0);
        assert_eq!(early.opacity, 0.0);
        assert!(shown(early) < all / 5, "{}", shown(early));
        let built = frame(Motion::Matrix, total * 0.49, false, 0.0);
        assert!(shown(built) > all * 9 / 10, "{}", shown(built));
        // Effacement : le contenu est là, les carrés partent.
        let clearing = frame(Motion::Matrix, total * 0.75, false, 0.0);
        assert_eq!(clearing.opacity, 1.0);
        let left = shown(clearing);
        assert!(left > 0 && left < all * 3 / 4, "{left}");
        assert!(shown(frame(Motion::Matrix, total * 0.99, false, 0.0)) < all / 10);
        // La vague part du coin haut gauche.
        assert!(
            square_threshold(0, 0, cols, rows) < square_threshold(cols - 1, rows - 1, cols, rows)
        );
    }
}
