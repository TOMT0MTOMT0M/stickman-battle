//! Lissage des corrections de rollback et règle des signaux ponctuels en ligne (ADR 0011,
//! sections 2 et 3 ; spec 003, critères 50 et 51).
//!
//! Fonctions pures, sans Godot ni réseau. Le lissage est de l'affichage seulement : il ne touche
//! ni l'état du jeu, ni les entrées, ni les pas confirmés, ni les replays. Il produit un
//! décalage, en px, que le pont ajoute à la position dessinée ; hors rollback, ce décalage est
//! exactement zéro et l'affichage est celui d'une partie locale.

use crate::view::Px;

/// Durée du retour à zéro, en pas de simulation (H, ADR 0011 : 6 images de simulation).
pub const SMOOTHING_STEPS: f64 = 6.0;
/// Au-delà de cet écart (un corps, H), on ne lisse pas : réapparition ou replacement.
pub const SMOOTHING_MAX_PX: f64 = 96.0;
/// Fenêtre de prédiction de GGRS (`sb_net::MAX_PREDICTION`, liée à elle), en pas : un signal dont le numéro avance de 8 pas ou moins
/// est le même événement revu après une correction (H, ADR 0011).
pub const SIGNAL_WINDOW_STEPS: u32 = sb_net::MAX_PREDICTION as u32;

const ZERO: Px = Px { x: 0.0, y: 0.0 };

/// Où un joueur était au pas qui précède celui du dernier état (`prev`) et à ce pas (`pos`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    pub prev: Px,
    pub pos: Px,
}

fn length(p: Px) -> f64 {
    p.x.hypot(p.y)
}

/// Instant d'affichage, en pas : l'état au pas `step` est montré à `step - 1 + alpha`. Il ne
/// recule jamais tant que le pas et `alpha` avancent.
pub fn display_time(step: u32, alpha: f64) -> f64 {
    f64::from(step.saturating_sub(1)) + alpha.clamp(0.0, 1.0)
}

/// Décalage de départ après une correction. `current` : le décalage encore en cours à cet
/// instant ; `shown` : la position qu'on montrait au pas corrigé ; `corrected` : la position du
/// nouvel état au même pas. L'écart entre la position affichée (`shown` plus `current`) et la
/// nouvelle position est `current + shown - corrected` ; sa longueur dépasse-t-elle 96 px, il
/// n'y a aucun lissage (zéro, y compris pour le décalage en cours : on montre la vraie position
/// tout de suite). Sinon ce total est le nouveau décalage, et l'affichage reste continu.
pub fn initial_offset(current: Px, shown: Px, corrected: Px) -> Px {
    let total = Px {
        x: current.x + shown.x - corrected.x,
        y: current.y + shown.y - corrected.y,
    };
    if length(total) > SMOOTHING_MAX_PX {
        return ZERO;
    }
    total
}

/// Valeur du décalage `elapsed` pas après la correction : linéaire, exactement zéro à
/// `SMOOTHING_STEPS` et au-delà, jamais de l'autre côté de zéro (ne dépasse pas la position
/// simulée).
pub fn offset_at(initial: Px, elapsed: f64) -> Px {
    if elapsed >= SMOOTHING_STEPS {
        return ZERO;
    }
    let left = 1.0 - elapsed.max(0.0) / SMOOTHING_STEPS;
    Px {
        x: initial.x * left,
        y: initial.y * left,
    }
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    initial: Px,
    /// Instant d'affichage où le décalage vaut `initial`.
    since: f64,
}

/// Le décalage de chaque joueur.
#[derive(Clone, Debug, Default)]
pub struct Smoothing {
    slots: Vec<Slot>,
}

impl Smoothing {
    /// Décalage à l'instant d'affichage `time`.
    pub fn offset(&self, slot: usize, time: f64) -> Px {
        self.slots
            .get(slot)
            .map_or(ZERO, |s| offset_at(s.initial, time - s.since))
    }

    /// Un appel a rejoué des pas. `before` : les trajectoires juste avant (état au pas `step`) ;
    /// `after` : juste après, au pas `step + 1` si un pas nouveau a été simulé (`new_step`), au
    /// pas `step` sinon. Au pas corrigé, la position du nouvel état est `after.prev` dans le
    /// premier cas, `after.pos` dans le second.
    pub fn correct(&mut self, step: u32, new_step: bool, before: &[Track], after: &[Track]) {
        if self.slots.len() < before.len() {
            self.slots.resize(
                before.len(),
                Slot {
                    initial: ZERO,
                    since: 0.0,
                },
            );
        }
        // L'état au pas `step` est exact à l'instant `step` ; le nouvel état s'y raccorde.
        let at = f64::from(step);
        for (slot, (old, new)) in before.iter().zip(after).enumerate() {
            let corrected = if new_step { new.prev } else { new.pos };
            // Aucun nouvel écart (égalité exacte : les positions viennent d'entiers) : le retour
            // en cours continue, sans repartir de zéro à chaque rollback.
            if old.pos == corrected {
                continue;
            }
            let current = self.offset(slot, at);
            self.slots[slot] = Slot {
                initial: initial_offset(current, old.pos, corrected),
                since: at,
            };
        }
    }
}

/// Faut-il jouer ce signal ? `mark` : dernier numéro de pas retenu (0 : rien encore joué dans
/// cette partie). `number` : numéro de pas lu dans la vue (0 : pas d'événement). En ligne : un
/// signal jamais joué part toujours ; sinon il part si son numéro dépasse le dernier de plus de
/// 8 pas. Le numéro 0 n'est pas un événement et ne change rien. Un signal disparu après correction
/// n'est pas rattrapé : le son est déjà parti (ADR 0011, section 3).
///
/// Le numéro lu devient le repère, sauf s'il est de plus de 8 pas **plus ancien** : une correction a
/// alors annulé l'événement joué, et la vue montre de nouveau celui d'avant. Le repère reste, sinon
/// l'événement rétabli par la correction suivante sonnerait une seconde fois. À 8 pas ou moins, le
/// repère recule : c'est le même événement, avancé par une correction, et le garder trop haut
/// rendrait muet l'événement suivant.
pub fn online_signal_due(mark: &mut u32, number: u32) -> bool {
    if number == 0 {
        return false;
    }
    let due = *mark == 0 || number > mark.saturating_add(SIGNAL_WINDOW_STEPS);
    if number.saturating_add(SIGNAL_WINDOW_STEPS) >= *mark {
        *mark = number;
    }
    due
}

/// (P) Durée du flash de touche en ligne, en pas affichés à partir de sa découverte.
pub const ONLINE_HIT_FLASH_STEPS: u32 = 3;

/// Flash de touche d'un joueur en ligne. Une touche peut n'être connue que par une correction, son
/// pas déjà derrière le pas affiché : le flash part donc à la découverte, avec la règle des sons
/// (`online_signal_due`) et un repère à part, donc une fois par touche (ADR 0011).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitFlash {
    /// Repère du signal de touche.
    mark: u32,
    /// Pas affiché de la découverte du flash en cours (0 : aucun).
    from: u32,
}

impl HitFlash {
    /// À appeler quand la partie a avancé. `hit_at` et `step` sont ceux de l'état affiché ;
    /// `shows` est faux quand rien ne doit flasher (recul de parade, joueur non dessiné) : le
    /// flash s'arrête, et le repère n'avance pas, pour qu'une touche que la correction rétablit
    /// ensuite flashe encore.
    pub fn observe(&mut self, hit_at: u32, shows: bool, step: u32) {
        if !shows || hit_at == 0 {
            self.from = 0;
            return;
        }
        let before = self.mark;
        if online_signal_due(&mut self.mark, hit_at) {
            self.from = step;
        } else if hit_at.saturating_add(SIGNAL_WINDOW_STEPS) < before {
            // La correction a annulé la touche : `hit_at` est revenu à une bien plus ancienne. Le
            // repère reste : rétablie, la touche ne flashe pas une seconde fois.
            self.from = 0;
        }
    }

    /// (repère, pas de découverte du flash en cours), pour les tests qui suivent chaque allumage.
    #[cfg(test)]
    pub(crate) fn probe(&self) -> (u32, u32) {
        (self.mark, self.from)
    }

    /// Le joueur est-il blanc au pas affiché `step` ? Ne consomme rien.
    pub fn on(&self, step: u32) -> bool {
        self.from != 0
            && step
                .checked_sub(self.from)
                .is_some_and(|age| age < ONLINE_HIT_FLASH_STEPS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(x: f64, y: f64) -> Px {
        Px { x, y }
    }

    #[test]
    fn initial_offset_is_the_gap_between_shown_and_corrected() {
        let o = initial_offset(ZERO, px(110.0, 40.0), px(100.0, 44.0));
        assert_eq!(o, px(10.0, -4.0));
    }

    #[test]
    fn offset_falls_linearly_to_exactly_zero_in_six_steps() {
        let initial = px(12.0, -6.0);
        let expected = [(0.0, 1.0), (1.0, 5.0 / 6.0), (3.0, 0.5), (5.0, 1.0 / 6.0)];
        for (elapsed, left) in expected {
            let o = offset_at(initial, elapsed);
            assert!((o.x - 12.0 * left).abs() < 1e-12, "x at {elapsed}");
            assert!((o.y + 6.0 * left).abs() < 1e-12, "y at {elapsed}");
        }
        assert_eq!(offset_at(initial, 6.0), ZERO, "exactly zero, not close");
        assert_eq!(offset_at(initial, 60.0), ZERO);
        assert_eq!(offset_at(initial, -2.0), initial, "before the correction");
    }

    #[test]
    fn offset_never_overshoots_the_simulated_position() {
        let initial = px(30.0, 0.0);
        let mut last = f64::MAX;
        for i in 0..=200 {
            let x = offset_at(initial, f64::from(i) * 0.05).x;
            assert!((0.0..=30.0).contains(&x), "same side of zero, never past");
            assert!(x <= last, "never grows back");
            last = x;
        }
    }

    #[test]
    fn a_gap_over_96_px_is_not_smoothed_and_clears_the_current_offset() {
        let current = px(8.0, 0.0);
        assert_eq!(initial_offset(current, px(97.0, 0.0), ZERO), ZERO);
        // Longueur euclidienne : 72 et 72 font plus de 96.
        assert_eq!(initial_offset(current, px(72.0, 72.0), ZERO), ZERO);
        // Le décalage en cours compte dans l'écart : 8 + 90 dépasse 96.
        assert_eq!(initial_offset(current, px(90.0, 0.0), ZERO), ZERO);
        // Exactement 96 : lissé.
        assert_eq!(initial_offset(ZERO, px(96.0, 0.0), ZERO), px(96.0, 0.0));
        // Sans écart : le décalage en cours continue.
        assert_eq!(initial_offset(current, px(5.0, 5.0), px(5.0, 5.0)), current);
    }

    fn track(prev: f64, pos: f64) -> Track {
        Track {
            prev: px(prev, 0.0),
            pos: px(pos, 0.0),
        }
    }

    #[test]
    fn correct_after_a_new_step_compares_with_the_previous_position() {
        let mut s = Smoothing::default();
        // Montré au pas 10 : x = 110. Le nouvel état, au pas 11, dit qu'au pas 10 il était à 104.
        s.correct(10, true, &[track(100.0, 110.0)], &[track(104.0, 112.0)]);
        // Au pas 10 (instant 10), l'affichage continue à 110 : position 104 + décalage 6.
        assert_eq!(s.offset(0, 10.0), px(6.0, 0.0));
        assert_eq!(s.offset(0, 13.0), px(3.0, 0.0));
        assert_eq!(s.offset(0, 16.0), ZERO);
    }

    #[test]
    fn correct_without_a_new_step_compares_with_the_current_position() {
        let mut s = Smoothing::default();
        s.correct(10, false, &[track(100.0, 110.0)], &[track(100.0, 107.0)]);
        assert_eq!(s.offset(0, 10.0), px(3.0, 0.0));
    }

    #[test]
    fn a_second_correction_keeps_the_display_continuous() {
        let mut s = Smoothing::default();
        s.correct(10, true, &[track(100.0, 110.0)], &[track(104.0, 112.0)]);
        // À l'instant 13 il reste 3 ; une nouvelle correction de 2 s'y ajoute.
        s.correct(13, true, &[track(0.0, 120.0)], &[track(118.0, 125.0)]);
        assert_eq!(s.offset(0, 13.0), px(5.0, 0.0));
    }

    #[test]
    fn a_correction_without_a_gap_does_not_rearm_the_return() {
        let mut s = Smoothing::default();
        s.correct(10, true, &[track(100.0, 110.0)], &[track(104.0, 112.0)]);
        // Rollbacks suivants sans nouvel écart : le retour en cours continue.
        for step in 11..16 {
            let pos = 100.0 + f64::from(step);
            s.correct(
                step,
                true,
                &[track(pos - 1.0, pos)],
                &[track(pos, pos + 1.0)],
            );
        }
        assert_eq!(
            s.offset(0, 16.0),
            ZERO,
            "exactly zero 6 steps after the first"
        );
        assert_eq!(
            s.offset(0, 13.0),
            px(3.0, 0.0),
            "same slope as without them"
        );
    }

    #[test]
    fn repeated_gaps_in_the_same_direction_stack_but_never_past_96_px() {
        // Chaque rollback ajoute 20 px sans que le retour finisse : l'empilement monte (5/6 du
        // décalage plus 20 px à chaque pas, ce qui tendrait vers 120 px), puis dès que le total
        // dépasse 96 px la vraie position est montrée d'un coup (zéro), et il remonte.
        let mut s = Smoothing::default();
        let mut peak: f64 = 0.0;
        let mut resets = 0;
        let mut last: f64 = 0.0;
        for step in 0..200u32 {
            let pos = f64::from(step) * 5.0;
            s.correct(
                step,
                true,
                &[track(pos - 5.0, pos)],
                &[track(pos - 20.0, pos)],
            );
            let now = s.offset(0, f64::from(step)).x;
            assert!(now <= SMOOTHING_MAX_PX, "bounded: {now}");
            if now == 0.0 && last > 0.0 {
                resets += 1;
            }
            peak = peak.max(now);
            last = now;
        }
        assert!(peak > 80.0, "it does stack close to the bound: {peak}");
        assert!(
            resets >= 2,
            "past 96 px the true position is shown at once: {resets}"
        );
    }

    #[test]
    fn no_correction_means_no_offset() {
        let s = Smoothing::default();
        assert_eq!(s.offset(0, 50.0), ZERO);
        assert_eq!(s.offset(7, 0.0), ZERO);
    }

    #[test]
    fn display_time_is_monotonic_across_steps() {
        assert!(display_time(11, 0.0) >= display_time(10, 1.0));
        assert_eq!(display_time(0, 0.5), 0.5);
    }

    #[test]
    fn online_signal_plays_once_for_dash_refusal_hit_and_parry() {
        // Même règle pour les trois signaux : un repère par signal.
        for first in [50, 120, 3] {
            let mut mark = 0;
            assert!(online_signal_due(&mut mark, first), "never played: plays");
            assert!(!online_signal_due(&mut mark, first), "same number");
            assert!(
                !online_signal_due(&mut mark, first + 1),
                "moved by one step"
            );
            assert!(
                !online_signal_due(&mut mark, first + 9),
                "8 steps after the retained number"
            );
        }
    }

    #[test]
    fn online_signal_window_is_8_steps_after_the_retained_number() {
        let mut mark = 0;
        assert!(online_signal_due(&mut mark, 100));
        assert!(!online_signal_due(&mut mark, 108), "+8: same event");
        assert_eq!(mark, 108, "the new number is retained");
        assert!(online_signal_due(&mut mark, 117), "+9: a new event");
        assert!(!online_signal_due(&mut mark, 110), "moved earlier");
        assert_eq!(mark, 110);
        assert!(online_signal_due(&mut mark, 119));
    }

    #[test]
    fn online_signal_never_played_always_plays_and_zero_is_no_event() {
        let mut mark = 0;
        assert!(!online_signal_due(&mut mark, 0));
        assert_eq!(mark, 0, "zero retains nothing");
        assert!(
            online_signal_due(&mut mark, 2),
            "first number, whatever it is"
        );
        // Un signal disparu après correction (numéro 0) ne rejoue rien et ne change rien.
        assert!(!online_signal_due(&mut mark, 0));
        assert_eq!(mark, 2);
    }

    /// Combien de sons font ces numéros, lus image après image.
    fn sounds(numbers: &[u32]) -> usize {
        let mut mark = 0;
        numbers
            .iter()
            .filter(|&&number| online_signal_due(&mut mark, number))
            .count()
    }

    // Une correction annule la parade 189 (la vue montre de nouveau celle du pas 129), la suivante
    // la rétablit, au même pas ou à côté : un seul son en plus de celui de la parade 129.
    #[test]
    fn a_signal_cancelled_then_restored_plays_once() {
        for restored in 181..=197 {
            assert_eq!(sounds(&[129, 189, 129, restored]), 2, "back at {restored}");
            let long = [129, 189, 129, 129, 129, restored, 129, restored, restored];
            assert_eq!(sounds(&long), 2, "twice, back at {restored}");
        }
    }

    // Un événement annulé ne rend muets que les 8 pas qui le suivent, qu'un plus ancien soit
    // montré entre-temps (129) ou aucun (0) : c'est la limite de la fenêtre.
    #[test]
    fn a_cancelled_signal_silences_the_8_next_steps_only() {
        for between in [0, 129] {
            assert_eq!(sounds(&[129, 189, between, 197]), 2, "+8, {between}");
            assert_eq!(sounds(&[129, 189, between, 198]), 3, "+9, {between}");
        }
    }

    // Contacts de pied, tous les 12 pas : le contact 112 est avancé au pas 106 par une correction,
    // le suivant tombe au pas 118. Un repère qui ne reculerait jamais le rendrait muet.
    #[test]
    fn a_signal_moved_earlier_does_not_silence_the_next_one() {
        assert_eq!(sounds(&[100, 112, 106, 118, 130]), 4);
    }

    /// Pas affichés blancs quand l'état affiché est `states[i]` = (pas, `hit_at`, montrable).
    fn lit(states: impl IntoIterator<Item = (u32, u32, bool)>) -> Vec<u32> {
        let mut flash = HitFlash::default();
        let mut lit = Vec::new();
        for (step, hit_at, shows) in states {
            flash.observe(hit_at, shows, step);
            assert_eq!(flash.on(step), flash.on(step), "reading consumes nothing");
            if flash.on(step) {
                lit.push(step);
            }
        }
        lit
    }

    /// Pas 90 à 140 : `hit_at(step)`, toujours montrable.
    fn lit_hits(hit_at: impl Fn(u32) -> u32) -> Vec<u32> {
        lit((90..140).map(|step| (step, hit_at(step), true)))
    }

    #[test]
    fn a_hit_flashes_for_three_steps_from_its_discovery() {
        assert_eq!(lit_hits(|s| if s < 100 { 0 } else { 100 }), [100, 101, 102]);
        assert_eq!(lit_hits(|s| if s < 107 { 0 } else { 100 }), [107, 108, 109]);
        assert_eq!(lit_hits(|_| 0), [] as [u32; 0]);
    }

    #[test]
    fn a_hit_moved_by_a_correction_does_not_flash_again() {
        for moved in 1..=SIGNAL_WINDOW_STEPS {
            for new in [100 - moved, 100 + moved] {
                // Pendant le flash, puis après lui.
                for when in [101, 110] {
                    let steps = lit_hits(|s| match s {
                        s if s < 100 => 0,
                        s if s < when.max(new) => 100,
                        _ => new,
                    });
                    assert_eq!(steps, [100, 101, 102], "moved to {new} at {when}");
                }
            }
        }
    }

    #[test]
    fn a_cancelled_hit_stops_flashing() {
        // La seule touche : `hit_at` revient à 0.
        assert_eq!(lit_hits(|s| if s == 100 { 100 } else { 0 }), [100]);
        // Une touche plus ancienne : `hit_at` revient à elle.
        let steps = lit_hits(|s| match s {
            s if s < 90 => 0,
            120 => 120,
            _ => 90,
        });
        assert_eq!(steps, [90, 91, 92, 120]);
    }

    // Annulée puis rétablie : le flash coupé ne se rallume pas, une touche ne flashe qu'une fois.
    #[test]
    fn a_hit_cancelled_then_restored_does_not_flash_again() {
        for older in [0, 90] {
            let steps = lit_hits(|s| match s {
                120 | 122.. => 120,
                _ => older,
            });
            let steps: Vec<u32> = steps.into_iter().filter(|&s| s >= 120).collect();
            assert_eq!(steps, [120], "older hit: {older}");
        }
    }

    #[test]
    fn a_hit_turned_into_a_parry_knockback_stops_flashing() {
        let states = (100..110).map(|step| (step, 100, step == 100));
        assert_eq!(lit(states), [100]);
        // Recul de parade d'abord : jamais blanc. Requalifié en touche : il flashe une fois.
        let states = (100..110).map(|step| (step, 100, false));
        assert_eq!(lit(states), [] as [u32; 0]);
        let states = (100..110).map(|step| (step, 100, step >= 104));
        assert_eq!(lit(states), [104, 105, 106]);
    }

    #[test]
    fn two_real_hits_apart_flash_twice() {
        let steps = lit_hits(|s| match s {
            s if s < 100 => 0,
            s if s < 120 => 100,
            _ => 120,
        });
        assert_eq!(steps, [100, 101, 102, 120, 121, 122]);
    }
}
