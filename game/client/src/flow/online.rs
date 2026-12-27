//! The flow online: the server, the room and its match (ADR 0120).

use super::outcome::Outcome;
use super::{Effect, Flow, OnMatch, Press, State};
use crate::match_loop::Control;
use crate::online::{Phase, SessionAsk, SessionShown};
use drawing::dusk::{self, TimeOfDay};
use net::room_choices::RoomChoices;
use net::{NetRules, RoomRoster, ServerRules};
use shell::main_menu::{MainMenu, MenuInput};
use shell::online_link::{self, Ask};
use shell::online_menu::{OnlineAction, OnlineInput, OnlineMenu};
use shell::room_screen::{RoomInput, RoomModel, RoomScreen, RoomShown};
use shell::GameSettings;

pub(super) struct Online {
    server_rules: ServerRules,
    /// None where the online data does not read; the Online screen says so.
    pub net_rules: Option<NetRules>,
    menu: OnlineMenu,
    screen: RoomScreen,
    /// None out of a room.
    pub room: Option<RoomModel>,
    host: Option<HostMenu>,
    /// And whether its match just ended here.
    roster: Option<(RoomRoster, bool)>,
    /// `--start-at`: a playtest's host starts once so many play.
    auto_start: Option<i32>,
}

/// The match's fields as the room's host changes them.
struct HostMenu {
    menu: MainMenu,
    /// The roster's serial and note they were last made to agree with.
    agreed: (u64, String),
}

impl Online {
    /// Bad online data costs online play, never the offline game (as the replay rules).
    pub fn new(data_root: &str, settings: &GameSettings) -> Online {
        let data = ServerRules::load_default(data_root)
            .and_then(|server| NetRules::load_default(data_root).map(|net| (server, net)));
        let (server_rules, net_rules) = match data {
            Ok((server, net)) => (server, Some(net)),
            Err(why) => {
                log::warn!("online: the online data does not read: {why}");
                (ServerRules::default(), None)
            }
        };
        let server = match settings.server_url.trim() {
            "" => online_link::first_server(&server_rules),
            kept => kept.to_string(),
        };
        Online {
            menu: OnlineMenu::new(&server, &settings.player_name),
            server_rules,
            net_rules,
            screen: RoomScreen::new(),
            room: None,
            host: None,
            roster: None,
            auto_start: None,
        }
    }

    fn choosing(&self) -> bool {
        self.room.as_ref().is_some_and(|room| room.choosing)
    }
}

impl Flow {
    pub fn online_menu(&self) -> &OnlineMenu {
        &self.online.menu
    }

    pub fn room_model(&self) -> Option<&RoomModel> {
        self.online.room.as_ref()
    }

    /// While the room screen lets the host change them.
    pub fn room_menu(&self) -> Option<&MainMenu> {
        let host = self.online.host.as_ref();
        host.filter(|_| self.online.choosing())
            .map(|host| &host.menu)
    }

    pub fn server_rules(&self) -> &ServerRules {
        &self.online.server_rules
    }

    pub fn net_rules(&self) -> Option<&NetRules> {
        self.online.net_rules.as_ref()
    }

    /// `--server URL`.
    pub fn set_server(&mut self, url: &str) {
        self.online.menu.server = url.to_string();
    }

    /// `--start-at N`.
    pub fn auto_start(&mut self, players: i32) {
        self.online.auto_start = Some(players.max(1));
    }

    /// `--online`, a playtest's `online`; the name kept where `name` is none.
    pub fn go_online(&mut self, ask: Ask, name: Option<&str>) -> Vec<Effect> {
        self.open_online("", "");
        if let Some(name) = name {
            self.online.menu.name = name.to_string();
        }
        let input = match ask {
            Ask::Quick => OnlineInput::Quick,
            Ask::Create => OnlineInput::Create,
            Ask::Join(code) => {
                self.online.menu.slots.set(&code);
                OnlineInput::Join
            }
        };
        self.press(Press::Online(input))
    }

    /// Once a frame while a session is up, after [`Flow::update`].
    pub fn session(&mut self, shown: &SessionShown) -> Vec<Effect> {
        self.online.roster = shown.roster.clone().map(|r| (r, shown.just_ended));
        let on_line = self.on_line();
        let mut effects = Vec::new();
        match &shown.phase {
            Phase::Ended { note, rejoin } => {
                effects.push(Effect::HangUp);
                if on_line {
                    let note = note.map(|n| n.said(&self.lang)).unwrap_or_default();
                    effects.extend(self.onto_online_screen(&note, rejoin));
                }
                return effects;
            }
            Phase::Begun(seat) if on_line && self.taking_matches() => {
                if self.state == State::Results {
                    // The next match begun as the last one's results stood: on to it.
                    effects.extend(self.back_to_menu());
                }
                self.state = State::Joining;
                self.on = Some(OnMatch::Online { seat: *seat });
                effects.push(Effect::PlayOnline);
                return effects;
            }
            Phase::Room | Phase::Baking if self.state == State::Online => {
                self.state = State::Room;
                self.online.screen = RoomScreen::new();
                self.online.menu.busy = false;
                self.online.menu.status.clear();
            }
            _ => {}
        }
        self.online.room = None;
        if matches!(self.state, State::Room | State::Joining) {
            effects.extend(self.show_room(shown));
        }
        effects
    }

    fn show_room(&mut self, shown: &SessionShown) -> Option<Effect> {
        let roster = shown.roster.as_ref()?;
        let note = shown.note.map(|n| n.said(&self.lang)).unwrap_or_default();
        let baking = matches!(shown.phase, Phase::Baking | Phase::Begun(_));
        let room = RoomShown {
            roster,
            serial: shown.serial,
            note: &note,
            just_ended: shown.just_ended,
            beginning: baking || self.state == State::Joining,
            heard_ms: shown.heard_ms,
            now_ms: shown.now_ms,
        };
        let online = &mut self.online;
        let (mut model, mut start) = online.screen.show(&room, &self.lang);
        if baking && model.note.is_empty() {
            model.note = self.lang.t(shell::match_results::WORKING);
        }
        let seated = i32::try_from(roster.seated().len()).unwrap_or(i32::MAX);
        let auto = online.auto_start.is_some_and(|n| seated >= n) && model.start_enabled;
        start = start || (auto && online.screen.start(roster, shown.just_ended));
        if model.choosing {
            self.agree_host_menu(&roster.choices, (shown.serial, note));
        }
        self.online.room = Some(model);
        start.then_some(Effect::Session(SessionAsk::Start))
    }

    /// Whether the screen up is one of a session's.
    fn on_line(&self) -> bool {
        matches!(self.state, State::Online | State::Room | State::Joining)
            || (self.is_online() && (self.in_match() || self.state == State::Results))
    }

    /// Not while one is played here.
    fn taking_matches(&self) -> bool {
        matches!(self.state, State::Online | State::Room | State::Results)
    }

    fn onto_online_screen(&mut self, note: &str, rejoin: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.on.is_some() || self.config.is_some() || self.in_match() {
            effects = self.back_to_menu();
        }
        self.open_online(note, rejoin);
        effects
    }

    /// Where the server answered with other choices than the host's fields hold: what plays shows.
    fn agree_host_menu(&mut self, choices: &RoomChoices, mark: (u64, String)) {
        // The main menu's fields, read once at the start: no file is read here.
        let Some(host) = &mut self.online.host else {
            let mut menu = self.menu.clone();
            agree(&mut menu, choices, &self.fleet);
            self.online.host = Some(HostMenu { menu, agreed: mark });
            return;
        };
        if host.agreed == mark {
            return;
        }
        host.agreed = mark;
        if room_choices_of(&host.menu) != *choices {
            agree(&mut host.menu, choices, &self.fleet);
        }
    }

    pub(super) fn open_online(&mut self, note: &str, rejoin: &str) {
        self.state = State::Online;
        self.on = None;
        self.online.room = None;
        self.online.host = None;
        let no_data = self.lang.t(online_link::NO_DATA);
        let note = match self.online.net_rules {
            None if note.is_empty() => &no_data,
            _ => note,
        };
        self.online.menu.open(note, rejoin);
    }

    pub(super) fn leave(&mut self) -> Vec<Effect> {
        let mut effects = vec![Effect::Session(SessionAsk::Leave)];
        effects.extend(self.onto_online_screen("", ""));
        effects
    }

    /// The match dropped, the session on.
    pub(super) fn back_to_room(&mut self) -> Vec<Effect> {
        let mut effects = vec![Effect::Session(SessionAsk::BackToRoom)];
        effects.extend(self.back_to_menu());
        self.state = State::Room;
        self.online.screen = RoomScreen::new();
        effects
    }

    pub(super) fn online_input(&mut self, input: OnlineInput) -> Vec<Effect> {
        let online = &mut self.online;
        let action = online.menu.input(input, &online.server_rules, &self.lang);
        match action {
            Some(OnlineAction::Connect(_)) if online.net_rules.is_none() => {
                online.menu.open(&self.lang.t(online_link::NO_DATA), "");
                Vec::new()
            }
            Some(OnlineAction::Connect(link)) => {
                online.menu.connecting(&self.lang);
                self.settings.player_name.clone_from(&link.player_name);
                // The rules' own server is kept as "": a later default follows it.
                let own = link.server_url == online_link::first_server(&online.server_rules);
                self.settings.server_url = if own {
                    String::new()
                } else {
                    link.server_url.clone()
                };
                self.save_settings();
                vec![Effect::Connect(link)]
            }
            Some(OnlineAction::GiveUp) => vec![Effect::HangUp],
            Some(OnlineAction::Close) => {
                self.state = State::Menu;
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    pub(super) fn room_input(&mut self, input: RoomInput) -> Vec<Effect> {
        let ask = match input {
            RoomInput::Start => {
                let online = &mut self.online;
                let roster = online.roster.as_ref();
                roster
                    .is_some_and(|(roster, ended)| online.screen.start(roster, *ended))
                    .then_some(SessionAsk::Start)
            }
            RoomInput::Watch(on) => Some(SessionAsk::Watch(on)),
            RoomInput::Choose(input) => self.choose(input).map(SessionAsk::Choose),
            RoomInput::Leave => return self.leave(),
        };
        ask.map(Effect::Session).into_iter().collect()
    }

    /// Only the match's own fields count (no seed, Play or Watch here); none where it changed none.
    fn choose(&mut self, input: MenuInput) -> Option<RoomChoices> {
        use MenuInput::{Bonuses, Fast, Seats, Ship, Tier, Time};
        let choosing = self.online.choosing();
        let host = self.online.host.as_mut().filter(|_| choosing)?;
        if !matches!(
            input,
            Ship(_) | Seats(_) | Tier(_) | Fast(_) | Bonuses(_) | Time(_)
        ) {
            return None;
        }
        let before = room_choices_of(&host.menu);
        // The time picked is the room's, not the player's: PickTime is not saved here.
        host.menu.input(&self.rules, input);
        Some(room_choices_of(&host.menu)).filter(|after| *after != before)
    }

    /// A server's match (ADR 0120); one that could not be made leaves the room, saying why.
    pub(super) fn joined(&mut self, made: Result<(), String>) -> Vec<Effect> {
        if let Err(why) = made {
            let mut effects = self.leave();
            self.online.menu.open(&why, "");
            effects.push(Effect::GrabCursor(false));
            return effects;
        }
        self.outcome = Outcome::default();
        self.online.room = None;
        self.state = State::Playing;
        vec![
            Effect::Control(Control::Pause(false)),
            Effect::Control(Control::Hold(self.holds_seat())),
            Effect::GrabCursor(true),
        ]
    }
}

fn agree(menu: &mut MainMenu, choices: &RoomChoices, fleet: &sim::match_choices::MatchChoices) {
    let time = dusk::parse(Some(&choices.time)).unwrap_or(TimeOfDay::Afternoon);
    menu.agree(&choices.choices(fleet, 0), time);
}

fn room_choices_of(menu: &MainMenu) -> RoomChoices {
    RoomChoices {
        time: dusk::code(menu.time).to_string(),
        ..RoomChoices::of(&menu.picked(false))
    }
}
