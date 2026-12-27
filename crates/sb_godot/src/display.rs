//! Pont d'affichage : Godot y lit le cadre, les solides et la boîte des joueurs, déjà en px de
//! simulation. Aucune valeur d'arène n'est recopiée côté Godot, aucune règle non plus (ADR 0001).

use godot::prelude::*;
use sb_replay::Game;
use sb_sim::{ArenaId, Button, Direction, Horizontal, MiniGame, StepInput, Vertical};

use crate::anim_kit::{self, Animator, Kit};
use crate::duel;
use crate::duel_steam;
use crate::game_loop::StepError;
use crate::hop_display;
use crate::host::{ContenderSound, Host, RematchState, Shown, Start};
use crate::input_reader::InputReader;
use crate::last_stand_display;
use crate::last_stand_poses;
use crate::last_stand_script;
use crate::local_player;
use crate::online_loop::OnlineStatus;
use crate::online_texts;
use crate::recording;
use crate::report::{self, ReportPlan};
use crate::room;
use crate::sabre_display;
use crate::skeleton;
use crate::view::{self, Px, PxRect};

fn vector(p: Px) -> Vector2 {
    Vector2::new(p.x as f32, p.y as f32)
}

fn rect2(r: PxRect) -> Rect2 {
    Rect2::new(vector(r.pos), vector(r.size))
}

/// Partie affichée par la scène principale : la boucle à 60 pas (`game_loop.rs`), lue par
/// Godot pour dessiner. Godot ne décide rien (ADR 0001).
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct SimDisplay {
    /// La partie du joueur et la relecture éventuelle (`host.rs`). La partie reste après une
    /// panique, mais sans jeu dedans : la boucle est arrêtée.
    host: Host,
    /// Entrée imposée, réservée aux tests (`test_set_input`) : jamais utilisée par défaut.
    test_input: Option<StepInput>,
    /// Test seulement : le prochain `update` fait paniquer la partie (`debug_provoke_panic`).
    provoke_panic: bool,
    /// Kit d'animation de transition (spec 004), choix local de cette machine : il ne touche ni la
    /// simulation, ni les sommes, ni les replays, ni ce que l'autre joueur voit. Souple par
    /// défaut ; jamais enregistré.
    anim_kit: Kit,
    /// Temps d'affichage, en pas (fractionnaires), avancé par `update`. Sert d'horloge aux
    /// transitions : ni le numéro de pas ni l'heure du système.
    anim_clock: f64,
    /// Un animateur par emplacement : la pose affichée et d'où part la transition en cours.
    animators: Vec<Animator>,
    /// Partie, époque et pas vus au dernier `update` : un changement remet les animateurs à zéro.
    anim_seen: (i64, u32, u32),
    /// Hop : depuis quand chaque laser va dans le même sens, pour sa traînée. Affichage seulement.
    hop_headings: hop_display::Headings,
    /// Relevé des compteurs d'un groupe en ligne (spec 006, critères 27 et 38) : où et quand.
    report: ReportPlan,
    base: Base<RefCounted>,
}

#[godot_api]
impl SimDisplay {
    /// F2 : l'autre arène du bac à sable, partie neuve. Dictionnaire : `ok` et `message` (vide si
    /// `ok`). Refusé pendant une relecture et au Sabre, avec un message ; rien n'est touché.
    #[func]
    fn switch_arena(&mut self) -> VarDictionary {
        let result = self.host.switch_arena().map(|()| String::new());
        self.provoke_panic &= result.is_err();
        outcome(result)
    }

    /// F4 : lance un Sabre local (joueur 1 aux commandes, joueur 2 sans entrée), ou revient au
    /// bac à sable si le Sabre est affiché. Dictionnaire : `ok` et `message` (le texte à
    /// afficher). Refusé pendant une relecture.
    #[func]
    fn toggle_sabre(&mut self) -> VarDictionary {
        let result = self.host.toggle_sabre();
        self.provoke_panic &= result.is_err();
        outcome(result)
    }

    /// F8 : lance un Last Stand local de `players` joueurs (2 à 8 ; le joueur 1 aux commandes, les
    /// autres sans entrée), ou revient au bac à sable si le Last Stand est affiché. Dictionnaire :
    /// `ok` et `message`. Refusé pendant une relecture et hors de 2 à 8 joueurs.
    #[func]
    fn toggle_last_stand(&mut self, players: i64) -> VarDictionary {
        let result = match usize::try_from(players) {
            Ok(players) => self.host.toggle_last_stand(players),
            Err(_) => Err(format!(
                "F8 : {players} joueurs, un nombre positif est attendu."
            )),
        };
        self.provoke_panic &= result.is_err();
        outcome(result)
    }

    /// `--arena=<nom>` (spec 016, provisoire) : lance en local Les Corniches (`ledges`) ou Le
    /// Toit suspendu (`hanging_roof`, à `players` joueurs). `online_asked` : un `--duel` ou un
    /// `--room` est aussi là, ce qui est refusé. Dictionnaire : `ok` et `message`.
    #[func]
    fn start_arena(&mut self, name: GString, players: i64, online_asked: bool) -> VarDictionary {
        let result = self
            .host
            .start_arena(&name.to_string(), players, online_asked);
        self.provoke_panic &= result.is_err();
        outcome(result)
    }

    /// F10 et `--hop=<n>` (spec 017) : une partie neuve de Hop à `players` joueurs (1 à 8 ; le
    /// joueur 1 aux commandes, les autres sans entrée), même si Hop est déjà affiché.
    /// `online_asked` : un `--duel` ou un `--room` est aussi là, ce qui est refusé. Dictionnaire :
    /// `ok` et `message`.
    #[func]
    fn start_hop(&mut self, players: i64, online_asked: bool) -> VarDictionary {
        let result = match usize::try_from(players) {
            Ok(players) => self.host.start_hop(players, online_asked),
            Err(_) => Err(crate::host::hop::players_refusal(players)),
        };
        self.provoke_panic &= result.is_err();
        outcome(result)
    }

    /// Nombre de joueurs du Hop local quand rien ne le précise (1).
    #[func]
    fn default_hop_players() -> i64 {
        crate::host::hop::LOCAL_HOP_PLAYERS as i64
    }

    /// Nombre de joueurs du Last Stand local quand rien ne le précise (8).
    #[func]
    fn default_last_stand_players() -> i64 {
        crate::host::LOCAL_LAST_STAND_PLAYERS as i64
    }

    /// Jeu affiché : 0 bac à sable, 1 Sabre, 2 Last Stand, 4 Hop (numéros de l'en-tête des
    /// replays), -1 sans partie.
    #[func]
    fn game_id(&self) -> i64 {
        self.host.game_id().map_or(-1, i64::from)
    }

    /// Numéro de l'arène de la partie affichée, relecture comprise (spec 016) : 0 pour l'arène
    /// plate, le bac à sable et sans partie ; 1 pour Les Corniches ou Le Toit suspendu.
    #[func]
    fn arena_number(&self) -> i64 {
        i64::from(self.host.arena_number())
    }

    /// Arène du dernier bac à sable démarré : 0 arène de test, 1 piste de test (celle que F2
    /// change, et où F4 revient).
    #[func]
    fn sandbox_arena(&self) -> i64 {
        i64::from(self.host.sandbox_arena())
    }

    /// Ce qu'un combattant du Sabre porte en plus de son corps (`FighterView`, ADR 0009), en
    /// entiers : `action` (0 neutre, 1 préparation, 2 active, 3 récupération, 4 parade, 5 parade
    /// ratée, 6 étourdi), `action_since`, `touches_left`, `rounds_won`, `hit_at`, `parried_at`,
    /// `clashed_at`, `dash_rest_left`, `dash_cooldown_max`, `invincible_left` (pas de combat
    /// d'invincibilité à venir après une touche, 0 = aucun : spec 005, tâche 5). (`guard`,
    /// `attack_level` et `blocked_at` ont disparu avec la spec 005, tâche 4.) Vide hors du Sabre
    /// ou pour un joueur inconnu. Lecture seule ; le dessin (sabre, barre, flash, textes) lit `player_skeleton`,
    /// `player_touch_bar`, `player_hit_flash` et `sabre_hud`.
    #[func]
    fn fighter_view(&self, slot: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(sabre), Ok(slot)) = (self.host.sabre(), usize::try_from(slot)) else {
            return d;
        };
        if slot >= sb_sim::Sabre::PLAYERS {
            return d;
        }
        let f = sabre.fighter_view(slot);
        d.set("action", f.action as u8 as i64);
        d.set("action_since", i64::from(f.action_since));
        d.set("touches_left", i64::from(f.touches_left));
        d.set("rounds_won", i64::from(f.rounds_won));
        d.set("hit_at", i64::from(f.hit_at));
        d.set("parried_at", i64::from(f.parried_at));
        d.set("clashed_at", i64::from(f.clashed_at));
        d.set("dash_rest_left", i64::from(f.dash_rest_left));
        d.set("dash_cooldown_max", i64::from(f.dash_cooldown_max));
        d.set("invincible_left", i64::from(f.invincible_left));
        d
    }

    /// L'état du match du Sabre (`MatchView`, ADR 0009), en entiers : `phase` (0 combat,
    /// 1 arrêt sur image, 2 neutre, 3 fini), `phase_since`, `round`, `round_steps_left`,
    /// `sudden_death` (bool), `last_round_winner` (255 = personne). Vide hors du Sabre.
    #[func]
    fn match_view(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(sabre) = self.host.sabre() else {
            return d;
        };
        let m = sabre.match_view();
        d.set("phase", m.phase as u8 as i64);
        d.set("phase_since", i64::from(m.phase_since));
        d.set("round", i64::from(m.round));
        d.set("round_steps_left", i64::from(m.round_steps_left));
        d.set("sudden_death", m.sudden_death);
        d.set("last_round_winner", i64::from(m.last_round_winner));
        d
    }

    /// Zoom d'affichage (130/96), constante unique de `view.rs`.
    #[func]
    fn display_zoom() -> f64 {
        view::zoom()
    }

    /// Crée la partie. `arena` : 0 = arène de test, 1 = piste de test. Faux si les paramètres
    /// sont refusés (1 à 8 joueurs, arène connue).
    #[func]
    fn start(&mut self, players: i64, seed: i64, arena: i64) -> bool {
        let id = match arena {
            0 => ArenaId::TestArena,
            1 => ArenaId::TestTrack,
            _ => return false,
        };
        let Ok(players) = usize::try_from(players) else {
            return false;
        };
        if !(1..=sb_sim::MAX_PLAYERS).contains(&players) {
            return false;
        }
        if !self.host.start(Start::sandbox(players, seed as u64, id)) {
            return false;
        }
        self.provoke_panic = false;
        true
    }

    /// Traite une image affichée de `delta` secondes : simule les pas dus (au plus 5, le retard
    /// au-delà est abandonné) en prenant à chaque pas l'entrée réelle de `reader`
    /// (`InputReader.take_step_input`). Une image sans pas ne lit rien : les appuis restent en
    /// attente chez le lecteur (pendant une relecture, les contrôles sont lus et jetés à chaque
    /// image). Rend faux quand il n'y a plus de partie : après une panique de la
    /// simulation, la boucle est arrêtée, l'erreur est écrite dans la sortie (une seule fois) et
    /// `failure_message` la donne à l'affichage. Rien ne repart sur un état à moitié calculé.
    #[func]
    fn update(&mut self, delta: f64, reader: Option<Gd<InputReader>>) -> bool {
        let mut reader = reader;
        let test_input = &mut self.test_input;
        let online = self.host.is_online();
        let result = match self.host.lp_mut() {
            None if !online => return false,
            // Même chemin gardé que les vrais pas : un nombre d'entrées faux fait paniquer la partie.
            Some(lp) if std::mem::take(&mut self.provoke_panic) => lp.session.advance(&[]),
            None if online && std::mem::take(&mut self.provoke_panic) => {
                self.host.provoke_online_panic()
            }
            _ => self
                .host
                .update(delta, || next_input(test_input, reader.as_mut())),
        };
        // Une revanche vient de remplacer le match fini : son relevé s'écrit, le suivant est dû.
        if let Some(finished) = self.host.take_finished_match()
            && self.report.enabled()
        {
            if !self.report.final_written() {
                let path = self.report.path(None, finished.local_slot, unix_seconds());
                log_report(report::write(&path, &finished.report).map(|()| Some(path)));
            }
            self.report.next_match();
        }
        // Fin de la session d'un groupe : le relevé s'écrit, une seule fois.
        if self.report.enabled()
            && self.report.final_due(
                self.host
                    .online_status()
                    .is_some_and(|status| status.is_final()),
            )
        {
            self.report_and_log(None);
        }
        match result {
            // Désynchronisation ou erreur de session : l'écran d'erreur, comme pour une panique.
            Ok(_) if self.host.is_online() && self.host.failure().is_some() => {
                godot_error!(
                    "sb_godot: the online game stopped: {}",
                    self.host.failure().unwrap_or_default()
                );
                false
            }
            Ok(_) => {
                // En pause, l'horloge d'animation s'arrête avec la partie.
                if !self.host.is_paused() {
                    self.advance_animators(delta);
                }
                true
            }
            Err(StepError::Panicked(message)) => {
                godot_error!("sb_godot: the simulation panicked, the game is stopped: {message}");
                false
            }
            Err(StepError::Stopped) => false,
        }
    }

    /// Un écran de menu est ouvert (ou fermé) par-dessus la partie. Le pont décide : hors ligne
    /// la partie se met en pause, en ligne elle continue (spec 008, critère 29).
    #[func]
    fn set_menu_open(&mut self, open: bool) {
        self.host.set_menu_open(open);
    }

    /// Le menu met-il cette partie en pause ? Faux en ligne.
    #[func]
    fn can_pause(&self) -> bool {
        self.host.can_pause()
    }

    #[func]
    fn is_paused(&self) -> bool {
        self.host.is_paused()
    }

    /// F6 : rejoue le dernier replay du dossier `dir` (chemin du système) : le dernier nom dans
    /// l'ordre des octets. Pendant une relecture, F6 l'arrête et une partie neuve repart.
    /// Dictionnaire : `ok` (bool : la relecture a démarré, ou s'est arrêtée) et `message` (texte à
    /// afficher). Un dossier vide, un fichier refusé ou une simulation arrêtée donnent `ok` faux
    /// et un message ; la partie en cours n'est pas touchée.
    #[func]
    fn toggle_playback(&mut self, dir: GString) -> VarDictionary {
        let (ok, message) = if self.host.is_replaying() {
            self.host.end_playback();
            (true, self.host.take_event())
        } else {
            match self
                .host
                .begin_playback(std::path::Path::new(&dir.to_string()))
            {
                Ok(message) => (true, message),
                Err(message) => (false, message),
            }
        };
        let mut d = VarDictionary::new();
        d.set("ok", ok);
        d.set("message", &GString::from(&message).to_variant());
        d
    }

    /// Une relecture est-elle en cours (ou arrêtée sur un écart, en attente de F6) ?
    #[func]
    fn is_playing_back(&self) -> bool {
        self.host.is_replaying()
    }

    /// Texte permanent de la relecture (contrôles ignorés, ou écart trouvé), vide sinon.
    #[func]
    fn playback_banner(&self) -> GString {
        GString::from(&self.host.banner())
    }

    /// Message d'une relecture qui vient de se terminer d'elle-même, une seule fois ; vide sinon.
    #[func]
    fn take_event(&mut self) -> GString {
        GString::from(&self.host.take_event())
    }

    /// Change chaque fois que la partie affichée change (nouvelle partie, début ou fin d'une
    /// relecture) : Godot relit alors le cadre et les solides.
    #[func]
    fn view_epoch(&self) -> i64 {
        i64::from(self.host.epoch())
    }

    /// Pas enregistrés depuis le début de la partie (0 sans enregistrement).
    #[func]
    fn recorded_steps(&self) -> i64 {
        self.host
            .recording()
            .map_or(0, |r| i64::from(r.step_count()))
    }

    /// F5 : écrit dans le dossier `dir` (chemin du système, créé au besoin) l'enregistrement de la
    /// partie, depuis son pas 0. L'enregistrement continue ensuite. En duel en ligne, ce sont les
    /// pas confirmés seulement (tâche 13) : pendant la synchronisation rien n'est écrit, et le
    /// message le dit. Dictionnaire : `ok` (bool),
    /// `message` (texte à afficher : le chemin du fichier, ou pourquoi rien n'est écrit) et `path`
    /// (chemin du fichier, vide en cas d'échec). Une erreur ne fait jamais paniquer le jeu.
    #[func]
    fn save_recording(&self, dir: GString) -> VarDictionary {
        let write = |rec: &recording::Recording| {
            let dir = dir.to_string();
            recording::save(rec, std::path::Path::new(&dir), unix_seconds())
                .map_err(|e| e.message())
        };
        let outcome = match self.host.lp() {
            _ if self.host.recording_refusal().is_some() => {
                Err(self.host.recording_refusal().unwrap_or_default().to_owned())
            }
            _ if self.host.is_replaying() => {
                Err("Rien n'est écrit : une relecture est en cours.".to_owned())
            }
            // Une revanche s'ouvre : c'est encore le match qui vient de finir.
            _ if self.host.kept_recording().is_some() => self
                .host
                .kept_recording()
                .map_or_else(|| Err(String::new()), write),
            // Duel en ligne : l'enregistrement est celui de la boucle, même après une erreur.
            None if self.host.is_online() => self.host.recording().map_or_else(
                || Err("Rien n'est écrit : ce duel n'est pas enregistré.".to_owned()),
                write,
            ),
            Some(lp) if lp.session.game().is_some() => lp.recording().map_or_else(
                || Err("Rien n'est écrit : cette partie n'est pas enregistrée.".to_owned()),
                write,
            ),
            _ => Err("Rien n'est écrit : la simulation est arrêtée.".to_owned()),
        };
        let mut d = VarDictionary::new();
        match outcome {
            Ok(saved) => {
                d.set("ok", true);
                d.set("message", &GString::from(&saved.message()).to_variant());
                d.set(
                    "path",
                    &GString::from(&saved.path.display().to_string()).to_variant(),
                );
            }
            Err(message) => {
                d.set("ok", false);
                d.set("message", &GString::from(&message).to_variant());
                d.set("path", &GString::new().to_variant());
            }
        }
        d
    }

    /// Relit le fichier `path` comme `replay-check` : dictionnaire `identical` (bool : le replay se
    /// rejoue à l'identique) et `text` (le rapport de l'outil). Pour les tests et la relecture.
    #[func]
    fn check_replay_file(&self, path: GString) -> VarDictionary {
        let report = sb_replay::replay_check([std::ffi::OsString::from(path.to_string())]);
        let mut d = VarDictionary::new();
        d.set(
            "identical",
            report.status == sb_replay::CheckStatus::Identical,
        );
        d.set("text", &GString::from(&report.text).to_variant());
        d
    }

    /// Vrai si le fichier `path` se relit en exactement le replay de la partie enregistrée
    /// jusqu'ici (même en-tête, mêmes entrées, mêmes points de contrôle). Pour les tests.
    #[func]
    fn file_matches_recording(&self, path: GString) -> bool {
        let Some(replay) = self.host.recording().and_then(|r| r.replay().ok()) else {
            return false;
        };
        std::fs::read(path.to_string())
            .ok()
            .and_then(|bytes| sb_replay::Replay::from_bytes(&bytes).ok())
            .is_some_and(|read| read == replay)
    }

    /// État de la partie en ligne : `offline` (pas de duel), `synchronizing`, `running`,
    /// `interrupted`, `disconnected`, `desynchronized` ou `failed`. Les trois derniers sont
    /// finals : la boucle ne reprend pas. Les textes affichés sont ceux de `online_hud`.
    #[func]
    fn online_status(&self) -> GString {
        let name = match self.host.online_status() {
            None => "offline",
            Some(OnlineStatus::Synchronizing) => "synchronizing",
            Some(OnlineStatus::Running) => "running",
            Some(OnlineStatus::Interrupted { .. }) => "interrupted",
            Some(OnlineStatus::Disconnected { .. }) => "disconnected",
            Some(OnlineStatus::Desynchronized { .. }) => "desynchronized",
            Some(OnlineStatus::Failed(_)) => "failed",
        };
        GString::from(name)
    }

    /// Vrai si la partie en ligne s'est arrêtée sur une erreur sans qu'aucun pas ait été demandé au
    /// jeu, en duel comme en groupe : version ou partie différente, échéance de synchronisation, panique pendant
    /// la synchronisation (spec 003, critère 58). `online_status` dit alors `failed`, et
    /// `failure_message` le texte. Faux hors ligne, pendant la synchronisation, en jeu, et après
    /// toute fin d'une partie commencée (déconnexion, désynchronisation, erreur en jeu).
    #[func]
    fn online_refused(&self) -> bool {
        self.host.online_refused()
    }

    /// La boucle en ligne attend-elle : synchronisation, fenêtre de prédiction pleine ou conseil
    /// d'attente de GGRS ? Faux hors ligne et dans un état final. L'interpolation est alors figée.
    #[func]
    fn online_waiting(&self) -> bool {
        self.host.online_waiting()
    }

    /// Emplacement du joueur local dans le duel en ligne, -1 hors ligne.
    #[func]
    fn online_local_slot(&self) -> i64 {
        self.host
            .online()
            .and_then(|online| online.local_slot())
            .map_or(-1, |slot| slot as i64)
    }

    /// Lance un duel au Sabre en UDP (`--duel=udp --slot --local --peer`, spec 003 critère 45) :
    /// les trois textes de la ligne de commande, tels quels. Le pont vérifie tout, lie le socket,
    /// crée la session avec la graine et les réglages du pont (les mêmes aux deux bouts), puis
    /// remplace la partie locale. Dictionnaire : `ok` et `message` (le texte à afficher). Un
    /// refus (argument manquant ou invalide, port pris, relecture en cours) ne touche à rien : la
    /// partie locale continue.
    #[func]
    fn start_duel_udp(&mut self, slot: GString, local: GString, peer: GString) -> VarDictionary {
        let result = duel::start_udp(
            &mut self.host,
            &slot.to_string(),
            &local.to_string(),
            &peer.to_string(),
        );
        if result.is_ok() {
            self.provoke_panic = false;
        }
        outcome(result)
    }

    /// Lance un duel au Sabre par Steam (`--duel=steam --peer=<identifiant>`, spec 003 critère
    /// 55, `duel_steam.rs`), ou, `peer` vide, initialise Steam pour donner l'identifiant du
    /// joueur local. Dictionnaire : `ok`, `message`, `duel` (vrai si la partie locale est
    /// remplacée) et `steam_id` (texte, vide sans Steam). Un refus ne touche à rien.
    /// `arena` : numéro de l'arène du Sabre (spec 016), 0 pour l'arène plate ; les deux joueurs
    /// doivent choisir la même. Un numéro inconnu est refusé avant d'ouvrir Steam. Le dictionnaire
    /// rend dans `arena` l'arène de la partie lancée, -1 sans partie, et dans `asked_arena` le
    /// numéro reçu.
    #[func]
    fn start_duel_steam(&mut self, peer: GString, #[opt(default = 0)] arena: i64) -> VarDictionary {
        let result = duel_steam::start_steam(&mut self.host, &peer.to_string(), arena);
        let mut d = self.steam_outcome(result, false);
        d.set("asked_arena", arena);
        d
    }

    /// RÉSERVÉ AUX TESTS et aux captures : `start_room_udp` du Last Stand sur l'arène de numéro
    /// `arena` (`ArenaNumber.GROUP`). Aucun usage en jeu.
    #[func]
    fn test_start_room_udp_arena(
        &mut self,
        slot: GString,
        local: GString,
        peers: GString,
        arena: i64,
    ) -> VarDictionary {
        let result = room::start_udp_arena(
            &mut self.host,
            &slot.to_string(),
            &local.to_string(),
            &peers.to_string(),
            arena,
        );
        if result.is_ok() {
            self.provoke_panic = false;
            self.report.enable();
        }
        outcome(result)
    }

    /// Lance un groupe de 2 à 8 joueurs en UDP sur la boucle locale (`--room=udp --slot --local
    /// --peers --room-game`, spec 006 critère 37, `room.rs`) : les textes de la ligne de commande,
    /// tels quels. `peers` liste les adresses de tous les joueurs, dans l'ordre des emplacements ;
    /// `game` vide : Last Stand. Même retour et mêmes garanties que `start_duel_udp`.
    #[func]
    fn start_room_udp(
        &mut self,
        slot: GString,
        local: GString,
        peers: GString,
        #[opt(default = "")] game: GString,
    ) -> VarDictionary {
        let result = room::start_udp(
            &mut self.host,
            &slot.to_string(),
            &local.to_string(),
            &peers.to_string(),
            &game.to_string(),
        );
        if result.is_ok() {
            self.provoke_panic = false;
            self.report.enable();
        }
        outcome(result)
    }

    /// Lance un groupe par Steam (`--room=steam --ids=<liste>` ou `--ids-file=<fichier>`, spec 006
    /// critère 37, `room.rs`), ou, sans liste, initialise Steam pour donner l'identifiant du joueur
    /// local. `game` : comme `start_room_udp`. Même retour que `start_duel_steam` : `ok`, `message`, `duel` (vrai si la partie
    /// locale est remplacée) et `steam_id`.
    /// `arena` : numéro de l'arène de Last Stand (spec 016), 0 pour l'arène plate et pour le bac à
    /// sable ; même règle que `start_duel_steam`.
    #[func]
    fn start_room_steam(
        &mut self,
        ids: GString,
        ids_file: GString,
        #[opt(default = "")] game: GString,
        #[opt(default = 0)] arena: i64,
    ) -> VarDictionary {
        let result = room::start_steam(
            &mut self.host,
            &ids.to_string(),
            &ids_file.to_string(),
            &game.to_string(),
            arena,
        );
        let mut d = self.steam_outcome(result, true);
        d.set("asked_arena", arena);
        d
    }

    /// Où écrire le relevé des compteurs d'un groupe (spec 006, critères 27 et 38) : `dir`, dossier
    /// par défaut (celui des replays), et `file`, le fichier choisi par `--report-file` (vide : aucun).
    #[func]
    fn configure_report(&mut self, dir: GString, file: GString) {
        self.report.configure(&dir.to_string(), &file.to_string());
    }

    /// Écrit le relevé tout de suite (F5, fermeture). `replay_path` : le replay que F5 vient
    /// d'écrire, dont le relevé prend le nom (vide : nom par défaut). Dictionnaire : `ok` et
    /// `message` (vides si aucun relevé n'est dû : hors groupe), `path`. Une erreur d'écriture est
    /// un message, jamais une panique ni un arrêt de la partie.
    #[func]
    fn write_report(&mut self, replay_path: GString) -> VarDictionary {
        let replay = replay_path.to_string();
        let replay = (!replay.is_empty()).then(|| std::path::PathBuf::from(replay));
        self.report_and_log_quiet(replay.as_deref())
    }

    /// Écrit le relevé à la fermeture de la fenêtre ou à l'arrêt demandé, sauf s'il a déjà été
    /// écrit à la fin de la partie (une seule fois). Même retour que `write_report`.
    #[func]
    fn write_report_on_exit(&mut self) -> VarDictionary {
        if self.report.final_written() {
            return report_outcome(Ok(None));
        }
        self.report_and_log_quiet(None)
    }

    /// Pas confirmés de la partie en ligne, 0 hors ligne (arrêt automatique `--quit-after`).
    #[func]
    fn online_confirmed_steps(&self) -> i64 {
        i64::from(self.host.online_confirmed_steps())
    }

    /// Vrai si ce binaire est compilé avec la feature `steam`.
    #[func]
    fn steam_build() -> bool {
        duel_steam::steam_build()
    }

    /// Langue du joueur lue chez Steam (spec 008, critère 39) : "fr", "en" ou "es", ou "" tant
    /// que Steam n'a pas été ouvert avec succès dans ce lancement, ou sans la feature `steam`.
    /// N'appelle jamais Steam (`duel_steam.rs`).
    #[func]
    fn steam_language() -> GString {
        GString::from(duel_steam::steam_language())
    }

    /// Pas rejoués depuis le début du duel (rollbacks), 0 hors ligne. Lu par le test à deux hôtes.
    #[func]
    fn online_replayed_total(&self) -> i64 {
        self.host
            .online()
            .map_or(0, |online| online.replayed_total() as i64)
    }

    /// RÉSERVÉ AUX TESTS : demande à la boucle en ligne de garder aussi une copie des pas
    /// confirmés (sans borne), à appeler juste après le lancement du duel. Sans cet appel, la
    /// boucle ne garde rien d'autre que l'enregistrement (tâche 13, ADR 0011).
    #[func]
    fn test_keep_confirmed(&mut self) {
        self.host.keep_confirmed(true);
    }

    /// RÉSERVÉ AUX TESTS : arrête l'enregistrement du duel après le pas `step`, pour que deux
    /// hôtes écrivent des fichiers du même nombre de pas.
    #[func]
    fn test_stop_recording_after(&mut self, step: i64) {
        self.host
            .stop_recording_after(u32::try_from(step).unwrap_or(0));
    }

    /// RÉSERVÉ AUX TESTS : les pas confirmés du duel gardés par `test_keep_confirmed`, sous la
    /// forme `[pas, somme, pas, somme, ...]` (la somme est celle de l'état après le pas, lue
    /// comme un entier signé de 64 bits). Lecture seule : elle ne prend rien.
    #[func]
    fn test_confirmed_sums(&self) -> PackedInt64Array {
        let mut out = PackedInt64Array::new();
        for step in self.host.peek_confirmed() {
            out.push(i64::from(step.step));
            out.push(step.checksum as i64);
        }
        out
    }

    /// Ce que le duel en ligne affiche en plus du jeu (tâche 13, critères 48 et 49), vide hors
    /// ligne : `online` (bool), `ping` (texte, « Ping : — » sans mesure), `ping_warning` (bool :
    /// plus de 150 ms) et `ping_warning_text` (vide sans avertissement), `banner` (synchronisation, pause avant forfait,
    /// victoire par forfait ; vide en jeu) et `banner_slot` (joueur dont la couleur teinte le
    /// texte, -1 sinon). Dans un groupe (3 joueurs ou plus), `ping` est le ping maximal, `peers`
    /// donne une ligne par pair (« J2 : 12 ms »), et le texte est celui du groupe ; `peers` est
    /// vide au duel. Les erreurs ont leur écran : `failure_message`.
    #[func]
    fn online_hud(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(status), Some(online)) = (self.host.online_status(), self.host.online()) else {
            return d;
        };
        let mut hud = online_texts::hud_for(
            &status,
            online.local_slot(),
            online.ping_ms(),
            online.group_view(),
        );
        if self.host.online_round_settled()
            && let Some(banner) = online_texts::after_round_banner(
                &status,
                online.group_view(),
                self.game().is_some_and(|game| game.as_sabre().is_some()),
            )
        {
            hud.banner = banner;
        }
        // La revanche ne s'est pas ouverte : l'écran de résultat dit pourquoi, plus rien n'est
        // attendu ici.
        if self.host.rematch_state() == RematchState::Left && !status.is_final() {
            hud.banner = online_texts::Banner::default();
        }
        d.set("online", true);
        d.set("ping", &GString::from(&hud.ping).to_variant());
        d.set("ping_warning", hud.warning.is_some());
        d.set(
            "ping_warning_text",
            &GString::from(hud.warning.as_deref().unwrap_or_default()).to_variant(),
        );
        d.set("banner", &GString::from(&hud.banner.text).to_variant());
        d.set("banner_slot", hud.banner.slot.map_or(-1, |s| s as i64));
        d.set("peers", &GString::from(&hud.peers.join("\n")).to_variant());
        d
    }

    /// Message de la panique qui a arrêté la partie, vide tant que tout va bien.
    #[func]
    fn failure_message(&self) -> GString {
        self.host.failure().map_or(GString::new(), GString::from)
    }

    /// RÉSERVÉ AUX TESTS : le prochain `update` fait paniquer la partie, par le chemin gardé
    /// normal, pour vérifier que la boucle s'arrête. Aucun usage en jeu.
    #[func]
    fn debug_provoke_panic(&mut self) {
        self.provoke_panic = true;
    }

    /// RÉSERVÉ AUX TESTS : impose l'entrée du joueur 0 à la place du lecteur. `h` : -1 gauche,
    /// 1 droite ; `v` : -1 haut, 1 bas ; `jump` et `defense` : 0 relâché, 1 tenu, 2 tenu avec un
    /// appui, vu par le premier pas qui suit seulement. L'attaque et la parade restent relâchées :
    /// `test_set_action` et `test_set_parry`. `test_clear_input` rend la main au lecteur.
    #[func]
    fn test_set_input(&mut self, h: i64, v: i64, jump: i64, defense: i64) {
        let button = |mode: i64| Button {
            pressed: mode == 2,
            held: mode >= 1,
        };
        self.test_input = Some(StepInput {
            direction: Direction {
                horizontal: match h.signum() {
                    -1 => Horizontal::Left,
                    1 => Horizontal::Right,
                    _ => Horizontal::None,
                },
                vertical: match v.signum() {
                    -1 => Vertical::Up,
                    1 => Vertical::Down,
                    _ => Vertical::None,
                },
            },
            jump: button(jump),
            action: Button::default(),
            defense: button(defense),
            parry: Button::default(),
        });
    }

    /// RÉSERVÉ AUX TESTS : le bouton d'action (l'attaque) de l'entrée imposée par `test_set_input`
    /// (sans effet sans elle) : 0 relâché, 1 tenu, 2 tenu avec un appui.
    #[func]
    fn test_set_action(&mut self, mode: i64) {
        if let Some(input) = self.test_input.as_mut() {
            input.action = Button {
                pressed: mode == 2,
                held: mode >= 1,
            };
        }
    }

    /// RÉSERVÉ AUX TESTS : le bouton de parade (ADR 0013, spec 005) de l'entrée imposée par
    /// `test_set_input` (sans effet sans elle) : 0 relâché, 1 tenu, 2 tenu avec un appui.
    #[func]
    fn test_set_parry(&mut self, mode: i64) {
        if let Some(input) = self.test_input.as_mut() {
            input.parry = Button {
                pressed: mode == 2,
                held: mode >= 1,
            };
        }
    }

    #[func]
    fn test_clear_input(&mut self) {
        self.test_input = None;
    }

    /// Le trait de recharge du joueur `slot` doit-il être gris à ce pas ? Vrai pendant le
    /// clignotement qui suit un dash refusé (faute de place) ou pressé pendant la recharge
    /// (`dash_refused_at`, `dash_early_at`). Durée et rythme : `DASH_FLASH_STEPS`,
    /// `DASH_FLASH_PERIOD` dans `view.rs`.
    #[func]
    fn player_dash_flash_gray(&self, slot: i64) -> bool {
        let (Some(game), Some(v)) = (self.game(), self.view_of(slot)) else {
            return false;
        };
        view::dash_flash_gray(game.step(), v.dash_refused_at, v.dash_early_at)
    }

    /// Vrai une seule fois par dash refusé faute de place (jamais pour un appui pendant la
    /// recharge, qui n'a pas de son) : le son doit partir maintenant. Lu une fois par image.
    #[func]
    fn take_dash_refused_sound(&mut self, slot: i64) -> bool {
        let Some(v) = self.view_of(slot) else {
            return false;
        };
        let Some(i) = usize::try_from(slot).ok() else {
            return false;
        };
        let Some(mut mark) = self.host.sound_marks.get(i).map(|m| m.refusal) else {
            return false;
        };
        let due = self.host.signal_due(&mut mark, v.dash_refused_at);
        self.host.sound_marks[i].refusal = mark;
        due
    }

    /// Vrai une seule fois par touche reçue par le joueur `slot` (`hit_at`) : le son de
    /// touche doit partir maintenant. Même règle que le dash refusé (ADR 0006, ADR 0011).
    #[func]
    fn take_hit_sound(&mut self, slot: i64) -> bool {
        self.take_contender_sound(slot, ContenderSound::Hit)
            || self.take_fighter_sound(slot, |f| f.hit_at, |m| &mut m.hit)
    }

    /// Vrai une seule fois par parade réussie du joueur `slot` (`parried_at`) : le son de
    /// parade doit partir maintenant. Même règle que le dash refusé.
    #[func]
    fn take_parry_sound(&mut self, slot: i64) -> bool {
        self.take_contender_sound(slot, ContenderSound::Parry)
            || self.take_fighter_sound(slot, |f| f.parried_at, |m| &mut m.parry)
    }

    /// Vrai une seule fois par saut neuf du joueur `slot` (passage à la pose `Jump`,
    /// `DoubleJump` ou `WallJump`) : le son de saut doit partir maintenant. Même règle que la
    /// touche (ADR 0011). Un saut en glissade n'a pas de pose de saut : il n'a pas de son.
    #[func]
    fn take_jump_sound(&mut self, slot: i64) -> bool {
        self.take_player_sound(slot, view::jump_signal, |m| &mut m.jump)
    }

    /// Vrai une seule fois par atterrissage du joueur `slot` (`landed_at`).
    #[func]
    fn take_landing_sound(&mut self, slot: i64) -> bool {
        self.take_player_sound(slot, view::landing_signal, |m| &mut m.landing)
    }

    /// Vrai une seule fois par dash du joueur `slot` (passage à la pose `Dash`). Le dash refusé
    /// a son propre son (`take_dash_refused_sound`).
    #[func]
    fn take_dash_sound(&mut self, slot: i64) -> bool {
        self.take_player_sound(slot, view::dash_signal, |m| &mut m.dash)
    }

    /// Vrai une seule fois par touche qui gagne la manche, reçue par le joueur `slot` : le ding
    /// et le son d'élimination doivent partir maintenant, avec le son de touche (Sabre). Au Last
    /// Stand et à Hop : l'élimination du joueur `slot`, une fois son pas confirmé (à Hop, celle du
    /// joueur de cet écran tout de suite).
    #[func]
    fn take_elimination_sound(&mut self, slot: i64) -> bool {
        if self.take_contender_sound(slot, ContenderSound::Elimination)
            || usize::try_from(slot).is_ok_and(|slot| self.host.take_hopper_elimination(slot))
        {
            return true;
        }
        let (Some(f), Some(sabre), Ok(i)) = (
            self.fighter_of(slot),
            self.host.sabre(),
            usize::try_from(slot),
        ) else {
            return false;
        };
        let number = view::elimination_signal(&f, &sabre.match_view());
        let Some(mut marks) = self.host.sound_marks.get(i).copied() else {
            return false;
        };
        let due = self.host.signal_due(&mut marks.elimination, number);
        self.host.sound_marks[i] = marks;
        due
    }

    /// Sons du match, chacun vrai une seule fois par événement : `round_end` (passage de combat
    /// ou arrêt sur image à neutre ou fini), `round_start` (passage de neutre à combat, la
    /// première manche comprise), `ready` (début d'un neutre), `sudden_death` (première vue de la
    /// mort subite) et `over` (le match est fini). Lu une fois par image. Le neutre ne dure que
    /// 24 pas : il n'y a pas de décompte. Au Last Stand, seuls `shrink` (annonce d'un
    /// rétrécissement) et `sudden_death` existent ; à Hop, `sudden_death` et `over`.
    #[func]
    fn take_match_sounds(&mut self) -> VarDictionary {
        let due = self.host.take_match_sounds();
        let mut d = VarDictionary::new();
        d.set("round_end", due.round_end);
        d.set("round_start", due.round_start);
        d.set("ready", due.ready);
        d.set("sudden_death", due.sudden_death);
        d.set("over", due.over);
        d.set("shrink", due.shrink);
        d
    }

    /// Vrai une seule fois par double saut du joueur `slot` (pose `DoubleJump`).
    #[func]
    fn take_double_jump_sound(&mut self, slot: i64) -> bool {
        self.take_player_sound(slot, view::double_jump_signal, |m| &mut m.double_jump)
    }

    /// Vrai une seule fois par saut mural du joueur `slot` (pose `WallJump`).
    #[func]
    fn take_wall_jump_sound(&mut self, slot: i64) -> bool {
        self.take_player_sound(slot, view::wall_jump_signal, |m| &mut m.wall_jump)
    }

    /// Vrai une seule fois par glissade du joueur `slot` (début de la pose `Slide`). À Hop,
    /// l'accroupi sur place a la même pose : seulement si le joueur se déplace.
    #[func]
    fn take_slide_sound(&mut self, slot: i64) -> bool {
        let signal = if self.host.hop().is_some() {
            hop_display::slide_signal
        } else {
            view::slide_signal
        };
        self.take_player_sound(slot, signal, |m| &mut m.slide)
    }

    /// Vrai une seule fois par pas de course du joueur `slot` : un par contact de pied du cycle
    /// de course (toutes les 12 images de simulation en courant), même règle que les autres sons.
    /// Jamais à Hop : la spec 017 ne les compte pas dans ses sons.
    #[func]
    fn take_footstep_sound(&mut self, slot: i64) -> bool {
        if self.host.hop().is_some() {
            return false;
        }
        let step = self.game().map_or(0, |g| g.step());
        self.take_player_sound(
            slot,
            |v| view::footstep_signal(v, step),
            |m| &mut m.footstep,
        )
    }

    /// Vrai une seule fois par coup du joueur `slot` (début de l'action `Active`).
    #[func]
    fn take_attack_sound(&mut self, slot: i64) -> bool {
        self.take_contender_sound(slot, ContenderSound::Strike)
            || self.take_fighter_sound(slot, view::attack_signal, |m| &mut m.attack)
    }

    /// Le coup du joueur `slot` est-il dessiné en plongeant ? Lu sur la même vue que la pose, à
    /// l'image où `take_attack_sound` répond vrai : il choisit alors le son. Faux hors du Sabre.
    #[func]
    fn is_plunge_attack(&self, slot: i64) -> bool {
        self.fighter_of(slot)
            .zip(self.view_of(slot))
            .is_some_and(|(f, v)| sabre_display::plunging(&f, sabre_display::airborne(v.pose)))
    }

    /// Vrai une seule fois par parade dans le vide du joueur `slot` (début de `ParryMissed`).
    #[func]
    fn take_parry_missed_sound(&mut self, slot: i64) -> bool {
        self.take_fighter_sound(slot, view::parry_missed_signal, |m| &mut m.parry_missed)
    }

    /// Vrai une seule fois par choc de lames vu par le joueur `slot` (`clashed_at`). Les deux
    /// combattants portent le même choc : Godot ne joue qu'un son si l'un des deux répond vrai.
    #[func]
    fn take_clash_sound(&mut self, slot: i64) -> bool {
        self.take_fighter_sound(slot, view::clash_signal, |m| &mut m.clash)
    }

    /// Vrai une seule fois par étourdissement du joueur `slot` (début de `Stunned`).
    #[func]
    fn take_stunned_sound(&mut self, slot: i64) -> bool {
        self.take_fighter_sound(slot, view::stunned_signal, |m| &mut m.stunned)
    }

    /// Zoom du jeu affiché : celui de l'ADR 0003, ou 110/96 au Last Stand (exception de l'ADR :
    /// son cadre de 1 676 × 943 px tient en entier à l'écran).
    #[func]
    fn game_zoom(&self) -> f64 {
        if self.host.last_stand().is_some() {
            last_stand_display::zoom()
        } else {
            view::zoom()
        }
    }

    /// Sols du Last Stand à dessiner, lus dans les vues du dernier pas et interpolés avec
    /// l'alpha du dessin ; Godot les relit à chaque image. Dictionnaire : `platform` (Rect2, la
    /// plateforme principale), `floors` (Array de Rect2 : tous les sols encore là, la plateforme
    /// d'abord, puis le toit de l'arène qui en a un), `bands` (Array de Rect2 : ce qui disparaît
    /// au prochain palier, de tous les sols, vide hors annonce) et `band_color` (rouge-orangé à
    /// 30 %). Vide hors du Last Stand.
    #[func]
    fn last_stand_platform(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(last_stand) = self.host.last_stand() else {
            return d;
        };
        let shown = last_stand_display::shown_floors(last_stand, self.alpha());
        let mut floors = Array::<Rect2>::new();
        let mut bands = Array::<Rect2>::new();
        for floor in &shown {
            floors.push(rect2(floor.body));
            for band in &floor.bands {
                bands.push(rect2(*band));
            }
        }
        let [r, g, b] = last_stand_display::ANNOUNCE_COLOR;
        d.set("platform", rect2(shown[0].body));
        d.set("floors", &floors.to_variant());
        d.set("bands", &bands.to_variant());
        d.set(
            "band_color",
            Color::from_rgba(
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                last_stand_display::ANNOUNCE_ALPHA as f32,
            ),
        );
        d
    }

    /// Textes de la manche du Last Stand : `clock` (temps restant, ou « MORT SUBITE »),
    /// `sudden_death` (bool), `in_play` (« 5 joueurs en jeu »), `banner` et `banner_slot` (le
    /// gagnant à la fin de la manche, -1 sinon), `ranking` (à la fin : un tableau de
    /// `{place, slot}`, de la première place à la dernière), `you` (en ligne, une fois la manche
    /// finie : l'emplacement du joueur local ; -1 sinon). Vide hors du Last Stand.
    #[func]
    fn last_stand_hud(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(last_stand) = self.host.last_stand() else {
            return d;
        };
        let contenders: Vec<_> = (0..last_stand.player_count())
            .map(|slot| last_stand.contender_view(slot))
            .collect();
        let h = last_stand_display::hud(&last_stand.round_view(), &contenders);
        d.set("clock", &GString::from(&h.clock).to_variant());
        d.set("sudden_death", h.sudden_death);
        d.set("in_play", &GString::from(&h.in_play).to_variant());
        d.set("banner", &GString::from(&h.banner).to_variant());
        d.set("banner_slot", h.banner_slot.map_or(-1, |s| s as i64));
        let mut ranking = Array::<VarDictionary>::new();
        for (place, slot) in h.ranking {
            let mut line = VarDictionary::new();
            line.set("place", i64::from(place));
            line.set("slot", slot as i64);
            ranking.push(&line);
        }
        d.set("ranking", &ranking.to_variant());
        d.set(
            "you",
            local_player::slot_at_end(&self.host).map_or(-1, |s| s as i64),
        );
        d
    }

    /// La piste et les lasers de Hop au même alpha que les joueurs, pour `hop_draw.gd` (voir
    /// `hop_display::scene_to_dict`). Vide hors de Hop.
    #[func]
    fn hop_scene(&self) -> VarDictionary {
        self.host.hop().map_or_else(VarDictionary::new, |hop| {
            hop_display::scene_dict(hop, &self.hop_headings, self.alpha())
        })
    }

    /// Le bord du disque de Hop (96 points), à lire une fois par partie : il ne bouge pas. Vide hors
    /// de Hop.
    #[func]
    fn hop_disc(&self) -> PackedVector2Array {
        self.host
            .hop()
            .map_or_else(PackedVector2Array::new, hop_display::disc_points)
    }

    /// Les textes de la manche de Hop, pour `hop_hud.gd` (voir `hop_display::hud_to_dict`). Vide
    /// hors de Hop.
    #[func]
    fn hop_hud(&self) -> VarDictionary {
        self.host.hop_hud().map_or_else(VarDictionary::new, |hud| {
            hop_display::hud_to_dict(&hud, self.host.local_slot())
        })
    }

    /// Opacité du joueur `slot` : à Hop, les autres joueurs sont semi-transparents (spec 017).
    /// 1.0 pour celui de cet écran, pendant une relecture et dans les autres jeux.
    #[func]
    fn player_alpha(&self, slot: i64) -> f64 {
        match (self.host.hop(), usize::try_from(slot)) {
            (Some(_), Ok(slot)) => hop_display::player_alpha(slot, self.host.local_slot()),
            _ => 1.0,
        }
    }

    /// Faut-il dessiner le joueur `slot` ? Faux pour un joueur éliminé du Last Stand ou de Hop
    /// (`player_burst` donne son éclatement) ; vrai partout ailleurs. Relu à chaque image : une
    /// correction peut faire revenir un éliminé.
    #[func]
    fn player_drawn(&self, slot: i64) -> bool {
        if let Some((hop, slot)) = self.hopper_of(slot) {
            return hop_display::is_drawn(&hop.hopper_view(slot));
        }
        let (Some(last_stand), Ok(slot)) = (self.host.last_stand(), usize::try_from(slot)) else {
            return true;
        };
        slot >= last_stand.player_count()
            || last_stand_display::is_drawn(&last_stand.contender_view(slot))
    }

    /// Cadre de l'arène (zone que la caméra peut montrer), en px de simulation.
    #[func]
    fn frame_px(&self) -> Rect2 {
        self.game().map_or(Rect2::default(), |g| {
            rect2(view::rect_to_px(g.arena().frame))
        })
    }

    /// Avancement dans le pas courant, dans [0, 1] : l'alpha de l'interpolation (lecture seule,
    /// pour les tests d'affichage).
    #[func]
    fn display_alpha(&self) -> f64 {
        self.alpha()
    }

    /// Centre de la caméra, en px de simulation (critère 33). `visible` : taille de la zone
    /// montrée, en px de simulation (taille du viewport divisée par le zoom). Horizontalement,
    /// elle suit la position AFFICHÉE du joueur 0 (même alpha que le dessin), bloquée aux bouts
    /// du cadre ; verticalement, elle reste au milieu du cadre. Calcul dans `view.rs`.
    #[func]
    fn camera_center_px(&self, visible: Vector2) -> Vector2 {
        let Some(game) = self.game() else {
            return Vector2::ZERO;
        };
        let Some(v) = self.view_of(0) else {
            return Vector2::ZERO;
        };
        let frame = view::rect_to_px(game.arena().frame);
        // Last Stand et Hop : cadre fixe, la caméra ne suit personne (ADR 0003, spec 017).
        if self.host.last_stand().is_some() || self.host.hop().is_some() {
            return vector(last_stand_display::camera_center(frame));
        }
        let visible = Px {
            x: f64::from(visible.x),
            y: f64::from(visible.y),
        };
        let offset = self.host.display_offset(0);
        vector(view::camera_center(
            &v,
            self.alpha(),
            offset,
            frame,
            visible,
        ))
    }

    /// Solides de l'arène, en px de simulation. Au Sabre, les murs bougent (spec 009, critère
    /// 5) : ce sont ceux du dernier pas lus dans la vue des murs, faces intérieures interpolées
    /// avec l'alpha du dessin, puis les solides intérieurs de l'arène, fixes (spec 016,
    /// `view::sabre_shown_solids`) ; Godot les relit à chaque image.
    #[func]
    fn solids_px(&self) -> Array<Rect2> {
        let mut out = Array::new();
        if let Some(sabre) = self.host.sabre() {
            for solid in view::sabre_shown_solids(sabre, self.alpha()) {
                out.push(rect2(solid));
            }
        } else if let Some(game) = self.game() {
            for solid in game.arena().solids {
                out.push(rect2(view::rect_to_px(*solid)));
            }
        }
        out
    }

    /// La partie locale est-elle finie (match entier au Sabre, manche au Last Stand) ? Faux en
    /// ligne, en relecture, après une panique et au bac à sable (`match_end.rs`).
    #[func]
    fn match_over(&self) -> bool {
        crate::match_end::match_over(&self.host)
    }

    /// Où en est la revanche en ligne (spec 008, critère 31 bis ; `host/rematch.rs`) : "" (pas de
    /// match en ligne fini), "vote" (le joueur n'a pas choisi), "waiting" (il a accepté, d'autres
    /// non), "starting" (tous ont accepté), "leaving" (il part, les autres sont prévenus), "bye"
    /// (il peut quitter la partie), "left" (des joueurs sont partis : `rematch_slots`, vide si la
    /// revanche n'a pas pu s'ouvrir).
    #[func]
    fn rematch_state(&self) -> GString {
        GString::from(match self.host.rematch_state() {
            RematchState::Off => "",
            RematchState::Vote => "vote",
            RematchState::Waiting => "waiting",
            RematchState::Starting => "starting",
            RematchState::Leaving => "leaving",
            RematchState::Bye => "bye",
            RematchState::Left => "left",
        })
    }

    /// Emplacements des autres joueurs attendus, ou partis dans l'état "left".
    #[func]
    fn rematch_slots(&self) -> PackedInt32Array {
        self.host
            .rematch_slots()
            .iter()
            .map(|&s| s as i32)
            .collect()
    }

    /// Emplacements des autres joueurs qui ont accepté la revanche.
    #[func]
    fn rematch_accepted(&self) -> PackedInt32Array {
        let accepted = self.host.rematch_accepted();
        accepted.iter().map(|&s| s as i32).collect()
    }

    /// « Revanche ». Faux si ce n'est pas le moment (état autre que "vote").
    #[func]
    fn accept_rematch(&mut self) -> bool {
        self.host.accept_rematch()
    }

    /// « Retour au menu » : l'état passe à "leaving" puis "bye", où Godot quitte la partie. Faux
    /// sans match en ligne fini.
    #[func]
    fn leave_rematch(&mut self) -> bool {
        self.host.leave_rematch()
    }

    /// Graine de l'enregistrement de la partie en ligne, 0 sans elle. Lue par les tests.
    #[func]
    fn online_seed(&self) -> i64 {
        self.host.online_seed().map_or(0, |seed| seed as i64)
    }

    #[func]
    fn player_count(&self) -> i64 {
        self.game().map_or(0, |g| g.player_count() as i64)
    }

    /// Milieu des pieds affiché (interpolé), en px de simulation.
    #[func]
    fn player_feet_px(&self, slot: i64) -> Vector2 {
        self.view_of(slot)
            .map_or(Vector2::ZERO, |v| vector(self.shown_feet(slot, &v)))
    }

    /// Vitesse du dernier pas, en px de simulation par seconde (affichage de mise au point).
    #[func]
    fn player_velocity_px(&self, slot: i64) -> Vector2 {
        self.view_of(slot).map_or(Vector2::ZERO, |v| {
            let units = f64::from(sb_sim::UNITS_PER_PIXEL);
            Vector2::new(
                (f64::from(v.vel.x) / units) as f32,
                (f64::from(v.vel.y) / units) as f32,
            )
        })
    }

    /// Boîte du corps affichée : position interpolée, taille du dernier pas.
    #[func]
    fn player_box_px(&self, slot: i64) -> Rect2 {
        self.view_of(slot).map_or(Rect2::default(), |v| {
            rect2(view::body_box(&v, self.alpha()))
        })
    }

    // ------------------------------------------------------------------ dessin du stickman
    //
    // Tout ce qui suit lit `PlayerView` (dernier pas, sans interpolation, sauf la position) et
    // le met sous une forme simple pour GDScript. La géométrie est dans `skeleton.rs`. Aucune
    // règle de jeu : Godot trace ce qu'il reçoit (ADR 0001).

    /// Numéro du dernier pas simulé (0 avant le premier).
    #[func]
    fn step_count(&self) -> i64 {
        self.game().map_or(0, |g| i64::from(g.step()))
    }

    /// Pose du dernier pas : index de `Pose` (0 arrêt, 1 course, 2 saut, 3 double saut, 4 chute,
    /// 5 atterrissage, 6 dash, 7 glissade, 8 glissade murale, 9 saut mural, 10 plafond). -1 sans
    /// partie ou joueur inconnu.
    #[func]
    fn player_pose(&self, slot: i64) -> i64 {
        self.view_of(slot).map_or(-1, |v| i64::from(v.pose as u8))
    }

    /// Nom de la pose `pose` (pour les traces et les planches), vide si l'index est inconnu.
    #[func]
    fn pose_name(pose: i64) -> GString {
        skeleton::pose_from_index(pose).map_or(GString::new(), |p| GString::from(&format!("{p:?}")))
    }

    /// Âge de la pose en pas (0 à la première image), -1 sans joueur.
    #[func]
    fn player_pose_age(&self, slot: i64) -> i64 {
        self.anim_of(slot).map_or(-1, |a| i64::from(a.age))
    }

    /// Sens du regard : +1 droite, -1 gauche (0 sans joueur).
    #[func]
    fn player_facing(&self, slot: i64) -> i64 {
        self.view_of(slot).map_or(0, |v| {
            if v.facing == sb_sim::Facing::Right {
                1
            } else {
                -1
            }
        })
    }

    /// Sens dans lequel le corps est dessiné : +1 droite, -1 gauche. Le regard, sauf en glissade
    /// (sens du mouvement, J22) et en dash (sens du dash).
    #[func]
    fn player_draw_dir(&self, slot: i64) -> i64 {
        self.anim_of(slot)
            .map_or(0, |a| if a.right { 1 } else { -1 })
    }

    /// Pas écoulés depuis le dernier atterrissage (`step - landed_at`), -1 si jamais.
    #[func]
    fn player_landed_age(&self, slot: i64) -> i64 {
        self.anim_of(slot)
            .and_then(|a| a.land_age)
            .map_or(-1, i64::from)
    }

    /// Direction du dernier dash, en coordonnées d'écran : x -1 gauche, +1 droite ; y -1 haut,
    /// +1 bas.
    #[func]
    fn player_dash_dir(&self, slot: i64) -> Vector2i {
        self.view_of(slot).map_or(Vector2i::ZERO, |v| {
            let x = match v.dash_dir.horizontal {
                Horizontal::Left => -1,
                Horizontal::None => 0,
                Horizontal::Right => 1,
            };
            let y = match v.dash_dir.vertical {
                Vertical::Up => -1,
                Vertical::None => 0,
                Vertical::Down => 1,
            };
            Vector2i::new(x, y)
        })
    }

    /// Pas de recharge restants du dash (0 = prêt). Pour un joueur inconnu, rend 0 comme un joueur
    /// prêt : l'appelant vérifie `player_count` d'abord.
    #[func]
    fn player_dash_cooldown(&self, slot: i64) -> i64 {
        self.view_of(slot).map_or(0, |v| i64::from(v.dash_cooldown))
    }

    /// Remplissage du trait de recharge, dans [0, 1] : 1 quand le dash est prêt. Pour un joueur
    /// inconnu, rend 1.0 comme un joueur prêt : l'appelant vérifie `player_count` d'abord.
    #[func]
    fn player_recharge_fill(&self, slot: i64) -> f64 {
        self.view_of(slot).map_or(1.0, |v| {
            let max = self
                .host
                .dash_cooldown_max(usize::try_from(slot).unwrap_or(0));
            skeleton::recharge_fill_of(v.dash_cooldown, max)
        })
    }

    /// Numéro du pas du dernier dash refusé faute de place (0 = jamais). Le clignotement gris est
    /// `player_dash_flash_gray`, le son `take_dash_refused_sound` (ADR 0006, section 3).
    #[func]
    fn player_dash_refused_at(&self, slot: i64) -> i64 {
        self.view_of(slot)
            .map_or(0, |v| i64::from(v.dash_refused_at))
    }

    /// Numéro du pas du dernier dash pressé pendant la recharge (0 = jamais).
    #[func]
    fn player_dash_early_at(&self, slot: i64) -> i64 {
        self.view_of(slot).map_or(0, |v| i64::from(v.dash_early_at))
    }

    /// Trait de recharge sous le stickman : `[début, fin]`, en px de simulation, à la position
    /// AFFICHÉE. Le trait plein va du début à la fin ; le remplissage est `player_recharge_fill`.
    #[func]
    fn player_recharge_bar_px(&self, slot: i64) -> PackedVector2Array {
        self.view_of(slot).map_or(PackedVector2Array::new(), |v| {
            let feet = self.shown_feet(slot, &v);
            let [a, b] = skeleton::recharge_bar(feet);
            PackedVector2Array::from([vector(a), vector(b)].as_slice())
        })
    }

    /// Poussière de la glissade murale du joueur `slot`, à la position AFFICHÉE : un `Vector3` par
    /// bouffée (x, y, rayon), en px de simulation, trois au plus. Vide hors de la glissade
    /// murale. Calculée à chaque image depuis l'âge de la pose : aucun état, donc un rollback ne
    /// double rien (ADR 0011).
    #[func]
    fn player_wall_dust(&self, slot: i64) -> PackedVector3Array {
        let (Some(v), Some(a)) = (self.view_of(slot), self.anim_of(slot)) else {
            return PackedVector3Array::new();
        };
        let feet = self.shown_feet(slot, &v);
        let puffs: Vec<Vector3> = skeleton::wall_dust(&a, self.alpha())
            .iter()
            .map(|(q, r)| Vector3::new((q.x + feet.x) as f32, (q.y + feet.y) as f32, *r as f32))
            .collect();
        PackedVector3Array::from(puffs.as_slice())
    }

    /// Épaisseur du trait du stickman et du trait de recharge, en px de simulation.
    #[func]
    fn stroke_px() -> f64 {
        skeleton::STROKE
    }

    /// Couleur du stickman du joueur `slot` (palette de l'ADR 0005, J1 cyan).
    #[func]
    fn slot_color(slot: i64) -> Color {
        let i = usize::try_from(slot).unwrap_or(0) % skeleton::PLAYER_COLORS.len();
        rgb(skeleton::PLAYER_COLORS[i])
    }

    /// Teinte des membres éloignés du joueur `slot` : sa couleur assombrie, opaque.
    #[func]
    fn slot_far_color(slot: i64) -> Color {
        let i = usize::try_from(slot).unwrap_or(0) % skeleton::PLAYER_COLORS.len();
        rgb(skeleton::far_tint(skeleton::PLAYER_COLORS[i]))
    }

    /// Nom du kit d'animation en cours (« souple », « sec » ou « lourd »).
    #[func]
    fn anim_kit_name(&self) -> GString {
        GString::from(self.anim_kit.name())
    }

    /// Choisit le kit d'animation par son nom. Faux si le nom est inconnu (rien ne change).
    /// Réglage de debug local : affichage seulement, jamais enregistré. Changer de kit en cours
    /// de transition fait repartir la transition de la pose à l'écran.
    #[func]
    fn set_anim_kit(&mut self, name: GString) -> bool {
        match Kit::from_name(&name.to_string()) {
            Some(kit) => {
                self.anim_kit = kit;
                true
            }
            None => false,
        }
    }

    /// Passe au kit suivant (souple, sec, lourd, souple) et rend son nom.
    #[func]
    fn next_anim_kit(&mut self) -> GString {
        self.anim_kit = self.anim_kit.next();
        self.anim_kit_name()
    }

    /// Squelette du joueur `slot`, aux coordonnées AFFICHÉES (position interpolée, pose du dernier
    /// pas), en px de simulation. Dictionnaire :
    /// `head` (Vector2), `head_radius` (float), `stroke` (float), puis trois listes de polylignes
    /// (`PackedVector2Array`) à tracer dans cet ordre : `far` (bras et jambe éloignés, teinte
    /// sombre), `body` (cou, torse), `near` (jambe et bras proches). La tête se dessine après
    /// `body`, avant `near`.
    #[func]
    fn player_skeleton(&self, slot: i64) -> VarDictionary {
        let (Some(v), Some(a)) = (self.view_of(slot), self.anim_of(slot)) else {
            return VarDictionary::new();
        };
        let feet = self.shown_feet(slot, &v);
        let step = self.pose_step();
        let animator = usize::try_from(slot)
            .ok()
            .and_then(|i| self.animators.get(i));
        // La pose affichée vient de l'animateur (transition du kit) ; sans lui, la pose clé. La
        // lame est toujours celle de la pose clé (`anim_kit::compose`).
        let fighter = self.fighter_of(slot);
        if let Some(d) = self.last_stand_skeleton(slot, &v, &a, feet, step) {
            return d;
        }
        // Hors Sabre, le dessin du mouvement peut sortir de la boîte du corps (ADR 0019).
        let (sk, blade) = anim_kit::compose_in(
            self.anim_kit,
            animator.and_then(|an| an.shown().copied()),
            animator.and_then(Animator::free_hand),
            &a,
            fighter.as_ref(),
            sabre_display::airborne(v.pose),
            step,
            !self.has_strikes(),
        );
        let mut d = skeleton_to_dict(&sk, feet);
        if let Some(b) = blade {
            d.set("blade", &polyline(&[b.hilt, b.tip], feet).to_variant());
            d.set("crossguard", &polyline(&b.crossguard, feet).to_variant());
            d.set("blade_width", sabre_display::BLADE_WIDTH);
            if let Some(f) = fighter.as_ref() {
                set_trail(&mut d, f, sabre_display::airborne(v.pose), step, &b, feet);
            }
        }
        d
    }

    /// Éclatement en traits d'un éliminé du Last Stand (spec 006, critère 34) ou de Hop : `lines`
    /// (tableau de `PackedVector2Array`), `head`, `head_radius`, `stroke` et `alpha`, aux
    /// coordonnées de l'arène. Vide s'il est en jeu, une fois l'effet fini, et dans les autres
    /// jeux. Relu dans l'état à chaque image : un rollback qui annule l'élimination efface l'effet.
    #[func]
    fn player_burst(&self, slot: i64) -> VarDictionary {
        if let Some((hop, i)) = self.hopper_of(slot) {
            let view = hop.player_view(i);
            let feet = self.shown_feet(slot, &view);
            let step = sb_sim::MiniGame::step(hop);
            return hop_display::burst(&hop.hopper_view(i), &view, feet, step, self.alpha())
                .map_or_else(VarDictionary::new, |b| burst_to_dict(&b));
        }
        let (Some(last_stand), Ok(i)) = (self.host.last_stand(), usize::try_from(slot)) else {
            return VarDictionary::new();
        };
        if i >= last_stand.player_count() {
            return VarDictionary::new();
        }
        let burst = last_stand_poses::burst(
            &last_stand.contender_view(i),
            &last_stand.player_view(i),
            sb_sim::MiniGame::step(last_stand),
            self.alpha(),
            view::rect_to_px(last_stand.arena().frame),
        );
        burst.map_or_else(VarDictionary::new, |b| burst_to_dict(&b))
    }

    /// Pose d'un joueur du Last Stand relative au milieu des pieds, sans partie (planches de
    /// capture ; même code que le jeu). `state` : 0 neutre, 1 préparation, 2 charge, 3 coup,
    /// 4 récupération, 5 parade, 6 parade ratée, 7 projeté de face, 8 projeté droit vers le bas,
    /// 9 accroché, 10 sonné au sol, 11 projeté dans le dos, 12 accroché qui frappe, 13 accroché
    /// qui pare. `strike` : 0 normal, 1 haut, 2 bas. `value` : pas tenus (charge, coup), ou
    /// dessus de la plateforme au-dessus des pieds, en px négatifs (accroche).
    #[func]
    fn preview_last_stand_skeleton(
        state: i64,
        strike: i64,
        right: bool,
        airborne: bool,
        value: i64,
    ) -> VarDictionary {
        use sb_sim::{ContenderAction as A, Facing, LedgeSide, Pose, Strike};
        let mut v = sb_sim::LastStand::new(2, 1).player_view(0);
        v.facing = if right { Facing::Right } else { Facing::Left };
        v.pose = if airborne { Pose::Fall } else { Pose::Idle };
        v.pose_since = 0;
        v.landed_at = 0;
        v.vel.x = 0;
        v.vel.y = 0;
        let mut c = sb_sim::LastStand::new(2, 1).contender_view(0);
        c.strike = match strike {
            1 => Strike::Up,
            2 => Strike::Down,
            _ => Strike::Normal,
        };
        c.action = match state {
            1 => A::Preparation,
            2 => A::Charging,
            3 | 12 => A::Active,
            4 => A::Recovery,
            5 | 13 => A::Parry,
            6 => A::ParryMissed,
            _ => A::Neutral,
        };
        c.action_since = 100;
        c.held_steps = u32::try_from(value).unwrap_or(0);
        match state {
            7 => {
                c.knocked_left = 18;
                v.vel.x = if right { -1 } else { 1 };
            }
            8 => {
                c.knocked_left = 18;
                v.vel.y = 1;
            }
            10 => c.knocked_left = 18,
            11 => {
                c.knocked_left = 18;
                v.vel.x = if right { 1 } else { -1 };
            }
            9 | 12 | 13 => {
                c.ledge_side = if right {
                    LedgeSide::Left
                } else {
                    LedgeSide::Right
                };
            }
            _ => {}
        }
        let a = skeleton::anim_of(&v, 120);
        let (sk, fist) =
            last_stand_poses::compose(Kit::default(), None, &a, &v, &c, 120, value as f64, false);
        let mut d = skeleton_to_dict(&sk, Px { x: 0.0, y: 0.0 });
        set_fist(&mut d, fist, Px { x: 0.0, y: 0.0 });
        d
    }

    /// La mêlée à trois écrite d'avance (`last_stand_script`), dessinée par les mêmes poses
    /// que la partie, pas par pas : `step`, `platform` et `players` (squelette, `x` des pieds,
    /// `impact` au pas d'un coup reçu ou paré).
    /// Capture seulement.
    #[func]
    fn preview_last_stand_melee() -> Array<VarDictionary> {
        let mut out = Array::new();
        for frame in last_stand_script::melee().frames {
            let top = view::units_to_px(frame.platform.top);
            let mut players = Array::<VarDictionary>::new();
            for (v, c) in &frame.players {
                let a = skeleton::anim_of(v, frame.step);
                let feet = view::interpolated_pos(v, 1.0);
                let (sk, fist) = last_stand_poses::compose(
                    Kit::default(),
                    None,
                    &a,
                    v,
                    c,
                    frame.step,
                    top - view::units_to_px(v.pos.y),
                    frame.over,
                );
                let mut d = skeleton_to_dict(&sk, feet);
                set_fist(&mut d, fist, feet);
                d.set("x", view::units_to_px(v.pos.x));
                d.set(
                    "impact",
                    c.hit_at == frame.step || c.parried_at == frame.step,
                );
                players.push(&d);
            }
            let mut d = VarDictionary::new();
            d.set("step", i64::from(frame.step));
            let platform = last_stand_display::shown_platform(&frame.platform, 1.0);
            d.set("platform", rect2(platform.body));
            d.set("players", &players);
            out.push(&d);
        }
        out
    }

    /// La plateforme au départ d'une manche, en px de simulation (planches de capture).
    #[func]
    fn preview_last_stand_platform() -> Rect2 {
        let platform = sb_sim::LastStand::new(2, 1).platform_view();
        rect2(last_stand_display::shown_platform(&platform, 1.0).body)
    }

    /// Éclatement à l'âge `age` d'un joueur dont le corps est à `x` px (planches de capture),
    /// aux coordonnées de l'arène du Last Stand. Même dictionnaire que `player_burst`.
    #[func]
    fn preview_last_stand_burst(x: i64, age: i64) -> VarDictionary {
        let game = sb_sim::LastStand::new(2, 1);
        let mut v = game.player_view(0);
        v.pos.x = i32::try_from(x)
            .unwrap_or(0)
            .saturating_mul(sb_sim::UNITS_PER_PIXEL);
        let mut c = game.contender_view(0);
        c.eliminated_at = 100;
        let step = 100 + u32::try_from(age).unwrap_or(0);
        let frame = view::rect_to_px(game.arena().frame);
        last_stand_poses::burst(&c, &v, step, 0.0, frame)
            .map_or_else(VarDictionary::new, |b| burst_to_dict(&b))
    }

    /// Flash blanc sur le joueur touché (critère 43 ; `FighterView::hit_at`, ou
    /// `ContenderView::hit_at` au Last Stand, sauf recul de parade) : au pas de la touche hors
    /// ligne, quelques pas à partir de sa découverte en ligne (`Host::player_hit_flash`). Faux
    /// hors des jeux à coups.
    #[func]
    fn player_hit_flash(&self, slot: i64) -> bool {
        usize::try_from(slot).is_ok_and(|slot| self.host.player_hit_flash(slot))
    }

    /// Opacité du corps et de la lame du joueur `slot` (spec 005, critère 17) : 1.0, ou
    /// `BLINK_DIM_ALPHA` pendant un pas atténué du clignotement d'invincibilité. Lue dans
    /// `invincible_left` seulement. 1.0 hors du Sabre.
    #[func]
    fn player_blink_alpha(&self, slot: i64) -> f64 {
        self.fighter_of(slot)
            .map_or(1.0, |f| sabre_display::blink_alpha(&f))
    }

    /// Barre de touches du joueur `slot`, aux coordonnées AFFICHÉES : `filled` et `empty` (listes
    /// de `PackedVector2Array` à deux points) et `width`. Vide hors du Sabre.
    #[func]
    fn player_touch_bar(&self, slot: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(v), Some(f)) = (self.view_of(slot), self.fighter_of(slot)) else {
            return d;
        };
        let feet = self.shown_feet(slot, &v);
        let (mut filled, mut empty) = (VarArray::new(), VarArray::new());
        for s in sabre_display::touch_bar(f.touches_left) {
            let line = polyline(&[s.a, s.b], feet).to_variant();
            if s.filled {
                filled.push(&line);
            } else {
                empty.push(&line);
            }
        }
        d.set("filled", &filled.to_variant());
        d.set("empty", &empty.to_variant());
        d.set("width", skeleton::STROKE);
        d
    }

    /// Textes du match (critère 43), vides hors du Sabre : `score_0`, `score_1` (manches
    /// gagnées), `round_text`, `clock` (chrono, ou « MORT SUBITE »), `banner` (grand texte au
    /// milieu, vide le plus souvent) et `banner_slot` (joueur dont la couleur teinte le texte,
    /// -1 sinon). Lu dans `MatchView` et `FighterView`, rien d'autre. `you` : en ligne, une fois le
    /// match fini, l'emplacement du joueur local ; -1 sinon.
    #[func]
    fn sabre_hud(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(sabre) = self.host.sabre() else {
            return d;
        };
        let h = sabre_display::hud(
            &sabre.match_view(),
            &[sabre.fighter_view(0), sabre.fighter_view(1)],
        );
        d.set("score_0", i64::from(h.score[0]));
        d.set("score_1", i64::from(h.score[1]));
        d.set("round_text", &GString::from(&h.round_text).to_variant());
        d.set("clock", &GString::from(&h.clock).to_variant());
        d.set("banner", &GString::from(&h.banner).to_variant());
        d.set("banner_slot", h.banner_slot.map_or(-1, |s| s as i64));
        d.set(
            "you",
            local_player::slot_at_end(&self.host).map_or(-1, |s| s as i64),
        );
        d
    }

    /// Squelette d'une pose donnée, relatif au milieu des pieds (même code que
    /// `player_skeleton`), pour les planches de capture et les tests. `right` : tourné à droite.
    /// `age` : âge de la pose en pas ; `land_age` : pas depuis l'atterrissage (-1 = jamais) ;
    /// `dash` : direction du dash en coordonnées d'écran (voir `player_dash_dir`). Dictionnaire
    /// vide si la pose est inconnue.
    #[func]
    fn preview_skeleton(
        pose: i64,
        right: bool,
        age: i64,
        land_age: i64,
        dash: Vector2i,
    ) -> VarDictionary {
        let Some(pose) = skeleton::pose_from_index(pose) else {
            return VarDictionary::new();
        };
        let a = skeleton::Anim {
            pose,
            right,
            age: u32::try_from(age).unwrap_or(0),
            land_age: u32::try_from(land_age).ok(),
            dash_forward: dash.x != 0,
            dash_vertical: dash.y.signum() as i8,
        };
        skeleton_to_dict(&skeleton::skeleton(&a), Px { x: 0.0, y: 0.0 })
    }

    /// Comme `preview_skeleton`, pour la pose élargie des jeux sans coups (ADR 0019), kit souple.
    #[func]
    fn preview_skeleton_wide(
        pose: i64,
        right: bool,
        age: i64,
        land_age: i64,
        dash: Vector2i,
    ) -> VarDictionary {
        let Some(pose) = skeleton::pose_from_index(pose) else {
            return VarDictionary::new();
        };
        let a = skeleton::Anim {
            pose,
            right,
            age: u32::try_from(age).unwrap_or(0),
            land_age: u32::try_from(land_age).ok(),
            dash_forward: dash.x != 0,
            dash_vertical: dash.y.signum() as i8,
        };
        let shape = Kit::default().body_shape();
        let rig = skeleton::pose_rig_wide(&a, &shape);
        let sk = skeleton::skeleton_of_rig(
            &rig,
            a.right,
            skeleton::squash_with(&a, &shape),
            shape.squash_min,
        );
        skeleton_to_dict(&sk, Px { x: 0.0, y: 0.0 })
    }

    /// Pose clé d'un combattant du Sabre, sans kit, relative au milieu des pieds (planches de
    /// capture : les états que le jeu local ne montre pas, comme le désarmé). `action` : 0 neutre,
    /// 1 préparation, 2 coup, 3 récupération, 4 parade, 5 parade ratée, 6 étourdi ; `airborne` : corps en saut (coup
    /// plongeant si l'action est une attaque). Même dictionnaire que `player_skeleton`, lame
    /// comprise.
    #[func]
    fn preview_sabre_skeleton(action: i64, airborne: bool, right: bool) -> VarDictionary {
        use sb_sim::{FighterAction as A, FighterView};
        let action = match action {
            0 => A::Neutral,
            1 => A::Preparation,
            2 => A::Active,
            3 => A::Recovery,
            4 => A::Parry,
            5 => A::ParryMissed,
            6 => A::Stunned,
            _ => return VarDictionary::new(),
        };
        let f = FighterView {
            action,
            action_since: 100,
            touches_left: 3,
            rounds_won: 0,
            hit_at: 0,
            parried_at: 0,
            clashed_at: 0,
            dash_rest_left: 0,
            dash_cooldown_max: 60,
            invincible_left: 0,
        };
        let a = skeleton::Anim {
            pose: if airborne {
                sb_sim::Pose::Jump
            } else {
                sb_sim::Pose::Idle
            },
            right,
            age: 30,
            land_age: None,
            dash_forward: false,
            dash_vertical: 0,
        };
        let (sk, blade) =
            anim_kit::compose(Kit::default(), None, None, &a, Some(&f), airborne, 300);
        let origin = Px { x: 0.0, y: 0.0 };
        let mut d = skeleton_to_dict(&sk, origin);
        if let Some(b) = blade {
            d.set("blade", &polyline(&[b.hilt, b.tip], origin).to_variant());
            d.set("crossguard", &polyline(&b.crossguard, origin).to_variant());
            d.set("blade_width", sabre_display::BLADE_WIDTH);
        }
        d
    }

    /// Squelette d'un accent d'animation à l'âge `age` de son état (planches de capture, spec
    /// 009). `kind` : 0 poussée du saut, 1 fente (coup actif), 2 fente (récupération), 3 choc du
    /// désarmement. `kit` : nom du kit. Même assemblage que le jeu (`anim_kit::compose`).
    #[func]
    fn preview_accent_skeleton(kind: i64, age: i64, right: bool, kit: GString) -> VarDictionary {
        use sb_sim::{FighterAction as A, FighterView};
        let Some(kit) = Kit::from_name(&kit.to_string()) else {
            return VarDictionary::new();
        };
        let age = u32::try_from(age.max(0)).unwrap_or(0);
        let action = match kind {
            0 => A::Neutral,
            1 => A::Active,
            2 => A::Recovery,
            3 => A::Stunned,
            _ => return VarDictionary::new(),
        };
        let f = FighterView {
            action,
            action_since: 100,
            touches_left: 3,
            rounds_won: 0,
            hit_at: 0,
            parried_at: 0,
            clashed_at: 0,
            dash_rest_left: 0,
            dash_cooldown_max: 60,
            invincible_left: 0,
        };
        let jump = kind == 0;
        // Âge 99 ou plus : « sans accent », le pas affiché est avant le début de l'action.
        let step = if age >= 99 { 50 } else { 100 + age };
        let a = skeleton::Anim {
            pose: if jump {
                sb_sim::Pose::Jump
            } else {
                sb_sim::Pose::Idle
            },
            right,
            age: if jump { age } else { 30 },
            land_age: None,
            dash_forward: false,
            dash_vertical: 0,
        };
        let (sk, blade) = anim_kit::compose(kit, None, None, &a, Some(&f), jump, step);
        let origin = Px { x: 0.0, y: 0.0 };
        let mut d = skeleton_to_dict(&sk, origin);
        if let Some(b) = blade {
            d.set("blade", &polyline(&[b.hilt, b.tip], origin).to_variant());
            d.set("crossguard", &polyline(&b.crossguard, origin).to_variant());
            d.set("blade_width", sabre_display::BLADE_WIDTH);
        }
        d
    }

    /// Une image d'un combattant du Sabre à l'âge `age` de son état, pour les planches de capture
    /// « polies » (spec 011). `scene` : `preparation`, `coup`, `recuperation`, `parade`,
    /// `parade-ratee`, `etourdi`, `choc`, `plongeant-haut`, `plongeant`, `touche`, `desarme`.
    /// `kit` : nom du kit. Même assemblage que le jeu (`anim_kit::compose`) ; le désarmé n'a pas
    /// encore d'état dans la vue (`anim_kit::disarmed_skeleton`). Dictionnaire vide si la scène
    /// est inconnue.
    #[func]
    fn preview_sabre_pose(scene: GString, age: i64, right: bool, kit: GString) -> VarDictionary {
        use sb_sim::{FighterAction as A, FighterView};
        let Some(kit) = Kit::from_name(&kit.to_string()) else {
            return VarDictionary::new();
        };
        let age = u32::try_from(age.max(0)).unwrap_or(0);
        let scene = scene.to_string();
        let origin = Px { x: 0.0, y: 0.0 };
        let still = skeleton::Anim {
            pose: sb_sim::Pose::Idle,
            right,
            age: 30,
            land_age: None,
            dash_forward: false,
            dash_vertical: 0,
        };
        if scene == "desarme" {
            let sk = anim_kit::disarmed_skeleton(kit, &still, age);
            return skeleton_to_dict(&sk, origin);
        }
        // (action, en l'air, pas de la touche, pas du choc)
        let (action, air, hit, clash) = match scene.as_str() {
            "preparation" => (A::Preparation, false, 0, 0),
            "coup" => (A::Active, false, 0, 0),
            "recuperation" => (A::Recovery, false, 0, 0),
            "parade" => (A::Parry, false, 0, 0),
            "parade-ratee" => (A::ParryMissed, false, 0, 0),
            "etourdi" => (A::Stunned, false, 0, 0),
            "choc" => (A::Recovery, false, 0, 100),
            "plongeant-haut" => (A::Preparation, true, 0, 0),
            "plongeant" => (A::Active, true, 0, 0),
            "touche" => (A::Neutral, false, 100, 0),
            _ => return VarDictionary::new(),
        };
        let f = FighterView {
            action,
            action_since: 100,
            touches_left: 3,
            rounds_won: 0,
            hit_at: hit,
            parried_at: 0,
            clashed_at: clash,
            dash_rest_left: 0,
            dash_cooldown_max: 60,
            invincible_left: 0,
        };
        let a = skeleton::Anim {
            pose: if air {
                sb_sim::Pose::Jump
            } else {
                sb_sim::Pose::Idle
            },
            age: if air { 12 } else { 30 },
            ..still
        };
        let step = 100 + age;
        let (sk, blade) = anim_kit::compose(kit, None, None, &a, Some(&f), air, step);
        let mut d = skeleton_to_dict(&sk, origin);
        if let Some(b) = blade {
            d.set("blade", &polyline(&[b.hilt, b.tip], origin).to_variant());
            d.set("crossguard", &polyline(&b.crossguard, origin).to_variant());
            d.set("blade_width", sabre_display::BLADE_WIDTH);
            set_trail(&mut d, &f, air, step, &b, origin);
        }
        d
    }

    /// Une image d'une scène jouée d'avance, pour les planches de capture « polies » (spec 011) :
    /// le même assemblage que le jeu (animateur du kit, `anim_kit::compose`), un pas par appel
    /// de l'animateur, du pas 0 au pas `step`. `seq` : `respiration`, `depart`, `arret`,
    /// `saut`, `double`, `dash`, `glissade`, `mur`, `plafond`. Le dictionnaire porte aussi
    /// `pose` (index de la pose, -1 si la scène est inconnue).
    #[func]
    fn preview_motion(seq: GString, step: i64, kit: GString) -> VarDictionary {
        let Some(kit) = Kit::from_name(&kit.to_string()) else {
            return VarDictionary::new();
        };
        let seq = seq.to_string();
        let last = u32::try_from(step.max(0)).unwrap_or(0);
        let mut an = Animator::default();
        an.set_wide(true);
        let origin = Px { x: 0.0, y: 0.0 };
        let mut shown = None;
        for s in 0..=last {
            let Some(a) = motion_script(&seq, s) else {
                let mut d = VarDictionary::new();
                d.set("pose", -1_i64);
                return d;
            };
            let at = 1000 + s;
            let rig = an.advance(f64::from(s), kit, &a, at, origin);
            shown = Some((a, rig, at));
        }
        let Some((a, rig, at)) = shown else {
            return VarDictionary::new();
        };
        let (sk, _) = anim_kit::compose_in(kit, Some(rig), None, &a, None, false, at, true);
        let mut d = skeleton_to_dict(&sk, origin);
        d.set("pose", a.pose as i64);
        d
    }

    /// Remplissage du trait pour une recharge restante de `cooldown` pas (planches de capture et
    /// tests ; même calcul que `player_recharge_fill`).
    #[func]
    fn recharge_fill_for(cooldown: i64) -> f64 {
        skeleton::recharge_fill(u8::try_from(cooldown.max(0)).unwrap_or(u8::MAX))
    }

    /// Trait de recharge d'un stickman dont les pieds sont en `feet` (planches de capture).
    #[func]
    fn preview_recharge_bar(feet: Vector2) -> PackedVector2Array {
        let [a, b] = skeleton::recharge_bar(Px {
            x: f64::from(feet.x),
            y: f64::from(feet.y),
        });
        PackedVector2Array::from([vector(a), vector(b)].as_slice())
    }
}

impl SimDisplay {
    /// Le dictionnaire rendu à Godot par un lancement Steam (duel ou groupe) : `ok`, `message`,
    /// `duel` (une partie en ligne a remplacé la partie locale) et `steam_id`.
    fn steam_outcome(
        &mut self,
        result: Result<duel_steam::SteamStarted, String>,
        room: bool,
    ) -> VarDictionary {
        let started = result.as_ref().ok().cloned();
        if started.as_ref().is_some_and(|s| s.duel) {
            self.provoke_panic = false;
            if room {
                self.report.enable();
            }
        }
        let mut d = outcome(result.map(|s| s.message));
        d.set("duel", started.as_ref().is_some_and(|s| s.duel));
        let arena = started.as_ref().and_then(|s| s.arena);
        d.set("arena", arena.map_or(-1, i64::from));
        let id = started.map_or(String::new(), |s| s.local_id.0.to_string());
        d.set("steam_id", &GString::from(&id).to_variant());
        d
    }

    /// Écrit le relevé (rien hors groupe). `Ok(None)` : rien n'était dû.
    fn write_report_file(
        &self,
        replay: Option<&std::path::Path>,
    ) -> Result<Option<std::path::PathBuf>, String> {
        if !self.report.enabled() {
            return Ok(None);
        }
        // Avec F5 pendant qu'une revanche s'ouvre, le replay est celui du match fini : son relevé
        // aussi.
        let kept = self.host.kept_match().filter(|_| replay.is_some());
        let text = match kept {
            Some(finished) => Some(finished.report.clone()),
            None => self.host.online_report(),
        };
        let Some(text) = text else {
            return Ok(None);
        };
        let path = match kept {
            Some(finished) => {
                let slot = finished.local_slot;
                self.report.finished_path(replay, slot, unix_seconds())
            }
            None => {
                let slot = self.host.online().and_then(|online| online.local_slot());
                self.report.path(replay, slot, unix_seconds())
            }
        };
        report::write(&path, &text)?;
        Ok(Some(path))
    }

    /// Comme `write_report_file`, avec le résultat dans la sortie (fin de partie, sans appelant).
    fn report_and_log(&self, replay: Option<&std::path::Path>) {
        log_report(self.write_report_file(replay));
    }

    fn report_and_log_quiet(&self, replay: Option<&std::path::Path>) -> VarDictionary {
        let result = self.write_report_file(replay);
        if let Err(message) = &result {
            godot_warn!("sb_godot: {message}");
        }
        report_outcome(result)
    }

    /// La partie, tant qu'elle existe (plus aucune après une panique).
    fn game(&self) -> Option<&Game> {
        self.host.game()
    }

    /// Avancement dans le pas courant, 0 sans partie.
    fn alpha(&self) -> f64 {
        self.host.alpha()
    }

    fn view_of(&self, slot: i64) -> Option<sb_sim::PlayerView> {
        let game = self.game()?;
        let slot = usize::try_from(slot).ok()?;
        (slot < game.player_count()).then(|| game.view(slot))
    }

    /// Ce jeu a-t-il des coups ? Alors son dessin reste dans la boîte stricte du corps (ADR 0019,
    /// point 4) ; sans coups, il peut sortir dans la boîte élargie pendant le mouvement. Un seul
    /// endroit à changer par jeu : le Sabre et le Last Stand (Hugo, ADR 0019).
    fn has_strikes(&self) -> bool {
        self.host.has_strikes()
    }

    fn fighter_of(&self, slot: i64) -> Option<sb_sim::FighterView> {
        let sabre = self.host.sabre()?;
        let slot = usize::try_from(slot).ok()?;
        (slot < sb_sim::Sabre::PLAYERS).then(|| sabre.fighter_view(slot))
    }

    /// Avance les animateurs de `delta` secondes d'affichage, après les pas simulés de l'image.
    /// Tout vient des vues du pont (état affiché) et de l'horloge d'affichage : une action annulée
    /// par un rollback change la vue, et la transition repart de la pose à l'écran.
    fn advance_animators(&mut self, delta: f64) {
        let Some(game) = self.game() else {
            self.animators.clear();
            return;
        };
        let (step, count) = (game.step(), game.player_count());
        let pose_step = self.pose_step();
        let seen = (
            self.host.game_id().map_or(-1, i64::from),
            self.host.epoch(),
            step,
        );
        // Autre partie, autre relecture, ou retour de plusieurs pas en arrière (partie neuve) :
        // on repart des poses clés. Un rollback reste de quelques pas, sans effet ici.
        let new_game = seen.0 != self.anim_seen.0
            || seen.1 != self.anim_seen.1
            || seen.2.saturating_add(30) < self.anim_seen.2;
        self.anim_seen = seen;
        if new_game || self.animators.len() != count {
            self.animators = vec![Animator::default(); count];
            self.hop_headings = hop_display::Headings::default();
        }
        if let Some(hop) = self.host.hop() {
            self.hop_headings.watch(hop);
        }
        self.anim_clock += anim_kit::clock_advance(delta);
        let (now, kit) = (self.anim_clock, self.anim_kit);
        let inputs: Vec<_> = (0..count as i64)
            .filter_map(|slot| {
                let v = self.view_of(slot)?;
                let a = skeleton::anim_of(&v, pose_step);
                let air = sabre_display::airborne(v.pose);
                Some((
                    slot as usize,
                    a,
                    view::interpolated_pos(&v, 1.0),
                    self.fighter_of(slot),
                    air,
                ))
            })
            .collect();
        let wide = !self.has_strikes();
        for (slot, a, feet, fighter, air) in inputs {
            let animator = &mut self.animators[slot];
            animator.set_wide(wide);
            animator.advance(now, kit, &a, pose_step, feet);
            match fighter {
                Some(f) => anim_kit::advance_sabre(animator, now, kit, &f, air, step),
                None => animator.clear_free_hand(),
            }
        }
    }

    /// Lit le numéro de pas d'un signal du joueur `slot` (vue de mouvement) et dit s'il faut
    /// jouer le son.
    fn take_player_sound(
        &mut self,
        slot: i64,
        number: impl Fn(&sb_sim::PlayerView) -> u32,
        mark: impl Fn(&mut crate::host::SoundMarks) -> &mut u32,
    ) -> bool {
        let (Some(v), Ok(i)) = (self.view_of(slot), usize::try_from(slot)) else {
            return false;
        };
        let Some(marks) = self.host.sound_marks.get(i) else {
            return false;
        };
        let mut marks = *marks;
        let due = self.host.signal_due(mark(&mut marks), number(&v));
        self.host.sound_marks[i] = marks;
        due
    }

    fn take_contender_sound(&mut self, slot: i64, sound: ContenderSound) -> bool {
        usize::try_from(slot).is_ok_and(|slot| self.host.take_contender_sound(slot, sound))
    }

    /// Lit le numéro de pas d'un signal du combattant `slot` et dit s'il faut jouer le son.
    fn take_fighter_sound(
        &mut self,
        slot: i64,
        number: impl Fn(&sb_sim::FighterView) -> u32,
        mark: impl Fn(&mut crate::host::SoundMarks) -> &mut u32,
    ) -> bool {
        let (Some(f), Ok(i)) = (self.fighter_of(slot), usize::try_from(slot)) else {
            return false;
        };
        let Some(marks) = self.host.sound_marks.get(i) else {
            return false;
        };
        let mut marks = *marks;
        let due = self.host.signal_due(mark(&mut marks), number(&f));
        self.host.sound_marks[i] = marks;
        due
    }

    /// Position affichée du joueur : interpolée, plus le décalage de lissage (ADR 0011). Le
    /// décalage est nul hors duel en ligne, donc l'affichage local est exactement l'interpolation.
    fn shown_feet(&self, slot: i64, v: &sb_sim::PlayerView) -> Px {
        let feet = view::interpolated_pos(v, self.alpha());
        let offset =
            usize::try_from(slot).map_or(Px { x: 0.0, y: 0.0 }, |i| self.host.display_offset(i));
        Px {
            x: feet.x + offset.x,
            y: feet.y + offset.y,
        }
    }

    /// Le dessin d'un joueur du Last Stand, lu dans sa vue (`last_stand_poses.rs`), `None` hors
    /// de ce jeu.
    fn last_stand_skeleton(
        &self,
        slot: i64,
        v: &sb_sim::PlayerView,
        a: &skeleton::Anim,
        feet: Px,
        step: u32,
    ) -> Option<VarDictionary> {
        let last_stand = self.host.last_stand()?;
        let i = usize::try_from(slot)
            .ok()
            .filter(|&i| i < last_stand.player_count())?;
        let rig = self.animators.get(i).and_then(|an| an.shown().copied());
        let ledge_y =
            view::units_to_px(last_stand.platform_view().top) - view::units_to_px(v.pos.y);
        let (sk, fist) = last_stand_poses::compose(
            self.anim_kit,
            rig,
            a,
            v,
            &last_stand.contender_view(i),
            step,
            ledge_y,
            last_stand.round_view().over_at != 0,
        );
        let mut d = skeleton_to_dict(&sk, feet);
        set_fist(&mut d, fist, feet);
        Some(d)
    }

    /// Ce qu'il faut pour dessiner `slot`, lu sur le dernier pas.
    fn anim_of(&self, slot: i64) -> Option<skeleton::Anim> {
        Some(skeleton::anim_of(&self.view_of(slot)?, self.pose_step()))
    }

    /// Le pas dont on dessine les poses : le dernier, ou celui de la fin à Hop. Ses corps sont
    /// figés ensuite, alors que le pas continue : un survivant courrait sur place.
    fn pose_step(&self) -> u32 {
        let step = self.game().map_or(0, sb_sim::MiniGame::step);
        match self.host.hop().map(|hop| hop.round_view().over_at) {
            Some(over_at) if over_at != 0 => step.min(over_at),
            _ => step,
        }
    }

    /// Le Hop affiché et son joueur `slot`, s'il existe.
    fn hopper_of(&self, slot: i64) -> Option<(&sb_sim::Hop, usize)> {
        let hop = self.host.hop()?;
        let slot = usize::try_from(slot).ok()?;
        (slot < hop.player_count()).then_some((hop, slot))
    }
}

/// Heure du système en secondes depuis 1970, pour nommer le fichier. Jamais utilisée par la
/// simulation (sb_sim n'a pas d'horloge, CLAUDE.md).
fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `ok`, `message` et `path` d'un relevé : tout vide si rien n'était dû.
fn report_outcome(result: Result<Option<std::path::PathBuf>, String>) -> VarDictionary {
    let mut d = VarDictionary::new();
    let (ok, message, path) = match result {
        Ok(Some(path)) => (
            true,
            format!("Relevé écrit : {}", path.display()),
            path.display().to_string(),
        ),
        Ok(None) => (false, String::new(), String::new()),
        Err(message) => (false, message, String::new()),
    };
    d.set("ok", ok);
    d.set("message", &GString::from(&message).to_variant());
    d.set("path", &GString::from(&path).to_variant());
    d
}

/// `ok` et `message` pour GDScript, d'après le résultat d'une touche de fonction.
fn outcome(result: Result<String, String>) -> VarDictionary {
    for detail in crate::host::take_details() {
        godot_print!("sb_godot: {detail}");
    }
    let (ok, message) = match result {
        Ok(message) => (true, message),
        Err(message) => (false, message),
    };
    let mut d = VarDictionary::new();
    d.set("ok", ok);
    d.set("message", &GString::from(&message).to_variant());
    d
}

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}

/// La traînée du coup (spec 011, critère 12), si elle est à dessiner à ce pas : `trail` (ligne
/// brisée), `trail_alpha` et `trail_color` dans le dictionnaire du squelette.
fn set_trail(
    d: &mut VarDictionary,
    f: &sb_sim::FighterView,
    airborne: bool,
    step: u32,
    blade: &sabre_display::Blade,
    origin: Px,
) {
    if let Some(t) = sabre_display::slash_trail(f, airborne, step, blade) {
        d.set("trail", &polyline(&t.points, origin).to_variant());
        d.set("trail_alpha", t.alpha);
        d.set("trail_color", rgb(sabre_display::TRAIL_COLOR));
    }
}

/// Le disque au bout du membre qui frappe ou qui charge (Last Stand).
fn set_fist(d: &mut VarDictionary, fist: Option<last_stand_poses::Fist>, origin: Px) {
    if let Some(f) = fist {
        d.set(
            "fist",
            vector(Px {
                x: f.at.x + origin.x,
                y: f.at.y + origin.y,
            }),
        );
        d.set("fist_radius", f.radius);
    }
}

fn burst_to_dict(b: &last_stand_poses::Burst) -> VarDictionary {
    let origin = Px { x: 0.0, y: 0.0 };
    let lines: VarArray = b
        .lines
        .iter()
        .map(|l| polyline(l, origin).to_variant())
        .collect();
    let mut d = VarDictionary::new();
    d.set("lines", &lines.to_variant());
    d.set("head", vector(b.head));
    d.set("head_radius", skeleton::HEAD_RADIUS);
    d.set("stroke", skeleton::STROKE);
    d.set("alpha", b.alpha);
    d
}

fn polyline(points: &[Px], origin: Px) -> PackedVector2Array {
    let shifted: Vec<Vector2> = points
        .iter()
        .map(|q| {
            vector(Px {
                x: q.x + origin.x,
                y: q.y + origin.y,
            })
        })
        .collect();
    PackedVector2Array::from(shifted.as_slice())
}

/// Les scènes de `preview_motion` : la vue (pose, âge, atterrissage) au pas `s` de la scène.
fn motion_script(seq: &str, s: u32) -> Option<skeleton::Anim> {
    use sb_sim::Pose;
    let anim = |pose: Pose, age: u32, land_age: Option<u32>, vertical: i8| skeleton::Anim {
        pose,
        right: true,
        age,
        land_age,
        dash_forward: true,
        dash_vertical: vertical,
    };
    // Tranches `(pose, durée)` jouées l'une après l'autre ; la dernière dure toujours.
    let timeline: &[(Pose, u32)] = match seq {
        "respiration" => &[(Pose::Idle, 0)],
        "depart" => &[(Pose::Idle, 2), (Pose::Run, 0)],
        "arret" => &[(Pose::Run, 8), (Pose::Idle, 0)],
        "saut" => &[
            (Pose::Idle, 2),
            (Pose::Jump, 22),
            (Pose::Fall, 12),
            (Pose::Land, 6),
            (Pose::Idle, 0),
        ],
        "double" => &[
            (Pose::Idle, 2),
            (Pose::Jump, 8),
            (Pose::DoubleJump, 26),
            (Pose::Fall, 0),
        ],
        "dash" => &[(Pose::Idle, 2), (Pose::Dash, 9), (Pose::Idle, 0)],
        "glissade" => &[(Pose::Run, 4), (Pose::Slide, 30), (Pose::Run, 0)],
        "mur" => &[
            (Pose::Fall, 2),
            (Pose::WallSlide, 20),
            (Pose::WallJump, 14),
            (Pose::Fall, 0),
        ],
        "plafond" => &[(Pose::Jump, 2), (Pose::Ceiling, 44), (Pose::Fall, 0)],
        _ => return None,
    };
    let mut rest = s;
    let mut landed_at = None;
    for (i, &(pose, len)) in timeline.iter().enumerate() {
        let last = i + 1 == timeline.len();
        if pose == Pose::Land {
            landed_at = Some(s - rest);
        }
        if last || rest < len {
            let land_age = landed_at.map(|t| s - t);
            return Some(anim(pose, rest, land_age, 0));
        }
        rest -= len;
    }
    None
}

/// Squelette en dictionnaire pour GDScript, déplacé en `origin` (milieu des pieds).
fn skeleton_to_dict(sk: &skeleton::Skeleton, origin: Px) -> VarDictionary {
    let list = |lines: [&[Px]; 2]| -> VarArray {
        lines
            .iter()
            .map(|l| polyline(l, origin).to_variant())
            .collect()
    };
    let mut d = VarDictionary::new();
    d.set(
        "head",
        vector(Px {
            x: sk.head.x + origin.x,
            y: sk.head.y + origin.y,
        }),
    );
    d.set("head_radius", skeleton::HEAD_RADIUS);
    d.set("stroke", skeleton::STROKE);
    d.set("far", &list([&sk.arms[0], &sk.legs[0]]).to_variant());
    d.set("body", &list([&sk.neck, &sk.torso]).to_variant());
    d.set("near", &list([&sk.legs[1], &sk.arms[1]]).to_variant());
    d
}

/// Le résultat d'un relevé écrit sans appelant, dans la sortie.
fn log_report(result: Result<Option<std::path::PathBuf>, String>) {
    match result {
        Ok(Some(path)) => godot_print!("Relevé écrit : {}", path.display()),
        Ok(None) => {}
        Err(message) => godot_error!("sb_godot: {message}"),
    }
}

/// Entrée du prochain pas : l'entrée imposée des tests si elle existe (ses appuis ne valent que
/// pour un pas), sinon celle du lecteur, sinon rien d'enfoncé.
fn next_input(test: &mut Option<StepInput>, reader: Option<&mut Gd<InputReader>>) -> StepInput {
    if let Some(input) = test {
        let out = *input;
        input.jump.pressed = false;
        input.action.pressed = false;
        input.defense.pressed = false;
        input.parry.pressed = false;
        return out;
    }
    reader.map_or(StepInput::default(), |r| r.bind_mut().take_step_input())
}
