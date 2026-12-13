//! Where a player goes online, as whom (Unity OnlineLink, ADR 0120); all of it hostile input.

use net::{RoomCodec, ServerRules};

use crate::language::Language;

pub const MAX_URL: usize = 256;

/// Names and IPv4 addresses only.
pub const HOST_PUNCTUATION: &str = ".-";

/// A DNS name's longest, and its labels'.
pub const MAX_HOST: usize = 253;
pub const MAX_LABEL: usize = 63;

pub const PATH_PUNCTUATION: &str = "/._~-";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// A room this player hosts.
    Create,
    Quick,
    /// Upper case.
    Join(String),
}

impl Ask {
    /// `quick`, `create`, else the code of a room to join (`join CODE` too).
    pub fn named(word: &str) -> Ask {
        let word = word.trim();
        let code = word.strip_prefix("join").map_or(word, str::trim);
        match word.to_ascii_lowercase().as_str() {
            "quick" => Ask::Quick,
            "create" => Ask::Create,
            _ => Ask::Join(code.to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlineLink {
    /// "" where it was no server's.
    pub server_url: String,
    pub ask: Ask,
    /// As the server's rule cleans it; "" where it takes none.
    pub player_name: String,
    /// For the player, in the language in use.
    pub problems: Vec<String>,
}

impl OnlineLink {
    /// Each part checked; whatever is wrong is a problem to show, never a connection made.
    pub fn of(
        server: &str,
        ask: &Ask,
        display_name: &str,
        rules: &ServerRules,
        lang: &Language,
    ) -> OnlineLink {
        let mut problems = Vec::new();
        let server_url = if is_server_url(server) {
            server.to_string()
        } else {
            problems.push(lang.t("The server must be a ws:// or wss:// address."));
            String::new()
        };
        let ask = match ask {
            Ask::Join(code) => {
                let room = RoomCodec::normalize_code(code);
                if code.trim().is_empty() {
                    problems.push(lang.t("Name a room to join, or create one."));
                } else if room.is_empty() {
                    problems.push(crate::f!(
                        lang,
                        "A room code is %d letters, as the room's host sees it.",
                        RoomCodec::CODE_LENGTH
                    ));
                }
                Ask::Join(room)
            }
            other => other.clone(),
        };
        let player_name = rules.clean_name(display_name);
        if player_name.is_empty() {
            problems.push(crate::f!(lang, "A name is %s.", name_rule(rules, lang)));
        }
        OnlineLink {
            server_url,
            ask,
            player_name,
            problems,
        }
    }

    pub fn playable(&self) -> bool {
        self.problems.is_empty()
    }

    /// "" when creating one or playing a quick game.
    pub fn room(&self) -> &str {
        match &self.ask {
            Ask::Join(code) => code,
            _ => "",
        }
    }
}

/// The rules' `default_server_url` where it is a server's address, else this machine's own.
pub fn first_server(rules: &ServerRules) -> String {
    if is_server_url(&rules.default_server_url) {
        rules.default_server_url.clone()
    } else {
        own_server(rules)
    }
}

pub fn own_server(rules: &ServerRules) -> String {
    format!("ws://127.0.0.1:{}", rules.port)
}

/// `ServerRules::clean_name`'s rule, as the player is told it.
pub fn name_rule(rules: &ServerRules, lang: &Language) -> String {
    let marks: Vec<String> = ServerRules::NAME_PUNCTUATION
        .trim()
        .chars()
        .map(String::from)
        .collect();
    crate::f!(
        lang,
        "1 to %d letters, digits, spaces or %s",
        rules.name_length,
        marks.join(" ")
    )
}

/// ws:// or wss:// in lower case, an [`is_host`] host, an optional port and plain path.
pub fn is_server_url(url: &str) -> bool {
    if url.len() > MAX_URL {
        return false;
    }
    let Some(rest) = url
        .strip_prefix("ws://")
        .or_else(|| url.strip_prefix("wss://"))
    else {
        return false;
    };
    let (authority, path) = match rest.find('/') {
        Some(slash) => rest.split_at(slash),
        None => (rest, ""),
    };
    let parts: Vec<&str> = authority.split(':').collect();
    if parts.len() > 2 || !is_host(parts[0]) || !is_path(path) {
        return false;
    }
    if let Some(port) = parts.get(1) {
        if port.len() > 5 || !is_int(port) {
            return false;
        }
        let number: u32 = port.parse().unwrap_or(0);
        if !(1..=0xFFFF).contains(&number) {
            return false;
        }
    }
    true
}

/// A last label that is a number (decimal or 0x) reads as an address: it must be plain IPv4.
pub fn is_host(host: &str) -> bool {
    if host.is_empty() || host.len() > MAX_HOST || !only(host, HOST_PUNCTUATION) {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    let fine = |label: &&str| {
        !label.is_empty()
            && label.len() <= MAX_LABEL
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    if !labels.iter().all(fine) {
        return false;
    }
    let last = labels[labels.len() - 1].to_ascii_lowercase();
    if !is_int(&last) && !last.starts_with("0x") {
        return true;
    }
    labels.len() == 4
        && labels.iter().all(|part| {
            is_int(part)
                && part.len() <= 3
                && !(part.len() > 1 && part.starts_with('0'))
                && part.parse::<u32>().is_ok_and(|n| n <= 255)
        })
}

/// No "." or ".." segment.
pub fn is_path(path: &str) -> bool {
    only(path, PATH_PUNCTUATION) && path.split('/').all(|s| s != "." && s != "..")
}

fn is_int(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn only(text: &str, punctuation: &str) -> bool {
    text.chars()
        .all(|c| c.is_ascii_alphanumeric() || punctuation.contains(c))
}

/// By `net::Refusal`'s number (OnlineSession.Refusals).
pub const REFUSALS: [&str; RoomCodec::REFUSAL_COUNT as usize] = [
    "This game is another version than the server's: update it.",
    "This game's match data is not the server's: update it.",
    "The server could not read what this game sent it.",
    "The server does not take that name: choose another.",
    "The server stopped hearing from this game and let it go.",
    "Too many tries at room codes: wait a minute and try again.",
    "This game sent the server too much at once and was let go.",
    "This game fell behind the server and was let go.",
    "The server's sinking did not check out: this game left it.",
    "The server is full: try again later.",
    "No room has that code: check it with the room's host.",
    "That room is full.",
    "That room's match is on: try again once it ends.",
    "Only the room's host can start the match.",
    "This game is in a room already.",
    "The room has closed.",
    "The server is busy: try again in a moment.",
    "Everyone here watches: someone has to play.",
    "The server does not take these choices: choose others.",
];

/// The server's and net rules do not read: no session is made.
pub const NO_DATA: &str = "This game's online data does not read: reinstall it.";

pub const NO_CONNECTION: &str = "Could not reach the server: try again later.";

pub const LOST: &str = "The connection to the server was lost.";

/// A long load or a machine asleep: the silence timed out.
pub const AWAY: &str = "This game stalled too long, and the server let it go.";

pub fn refusal(lang: &Language, reason: i32) -> String {
    match usize::try_from(reason).ok().and_then(|at| REFUSALS.get(at)) {
        Some(said) => lang.t(said),
        None => lang.t("The server refused this game."),
    }
}
