//! Where a person playing online goes, and as whom (the Unity game's OnlineLink, ADR 0120): a
//! server's address, a room to create, a code to join or a quick game, and a display name. It
//! comes from the command line (`--server`, `--online`, `--name`) or from the Online screen.

// All of it is hostile input: a code must be code letters, a name one the server takes
// (`ServerRules::clean_name`), and a server a ws:// or wss:// address with a plain host, a port
// and a path. Whatever is wrong is a problem to show the player, never a connection made.

use net::{RoomCodec, ServerRules};

use crate::language::Language;

/// The longest server address read at all.
pub const MAX_URL: usize = 256;

/// A host's characters besides letters and digits: names and IPv4 addresses only.
pub const HOST_PUNCTUATION: &str = ".-";

/// A DNS name's longest, and its labels'.
pub const MAX_HOST: usize = 253;
/// See [`MAX_HOST`].
pub const MAX_LABEL: usize = 63;

/// A path's characters besides letters and digits.
pub const PATH_PUNCTUATION: &str = "/._~-";

/// What the link asks of the server once it has welcomed this player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// A room of this player's own, which it hosts.
    Create,
    /// A quick game, with whoever else is asking for one.
    Quick,
    /// The room a code names, upper case.
    Join(String),
}

impl Ask {
    /// The ask a word names, as the command line and a playtest give it: `quick`, `create`,
    /// else the code of a room to join (`join CODE` too).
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

/// A link to a server: where, what to ask, under which name, and what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlineLink {
    /// The server's address, "" where it was no server's.
    pub server_url: String,
    /// What is asked of it.
    pub ask: Ask,
    /// The display name, as the server's rule cleans it; "" where it takes none.
    pub player_name: String,
    /// What is wrong with the link, for the player, in the language in use: empty when it can
    /// be played.
    pub problems: Vec<String>,
}

impl OnlineLink {
    /// The link of what the player chose on the Online screen (or the command line asked): a
    /// room created, a quick game (the code ignored), or the room of a code joined, on a server
    /// under a name. Each part checked.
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

    /// Whether the link can be played: no problem with it.
    pub fn playable(&self) -> bool {
        self.problems.is_empty()
    }

    /// The room joined, "" when creating one or playing a quick game.
    pub fn room(&self) -> &str {
        match &self.ask {
            Ask::Join(code) => code,
            _ => "",
        }
    }
}

/// The server played on unless the command line names one: the rules' `default_server_url`
/// where it is a server's address, else this machine's own.
pub fn first_server(rules: &ServerRules) -> String {
    if is_server_url(&rules.default_server_url) {
        rules.default_server_url.clone()
    } else {
        own_server(rules)
    }
}

/// This machine's own server, at the rules' port.
pub fn own_server(rules: &ServerRules) -> String {
    format!("ws://127.0.0.1:{}", rules.port)
}

/// What a display name may be, as the player is told it: `ServerRules::clean_name`'s rule.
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

/// Whether a URL is a server this reaches: ws:// or wss:// in lower case, a host [`is_host`]
/// takes, an optional port and an optional plain path; nothing else, at most [`MAX_URL`]
/// characters.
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

/// Whether a host is a DNS name (labels of letters, digits and inner hyphens) or an IPv4
/// address of four decimal parts. A name whose last label is a number, decimal or 0x, is read
/// as an address in some form: it must be the plain one.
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

/// Whether a path is empty or a plain one: [`PATH_PUNCTUATION`] besides letters and digits,
/// and no "." or ".." segment.
pub fn is_path(path: &str) -> bool {
    only(path, PATH_PUNCTUATION) && path.split('/').all(|s| s != "." && s != "..")
}

/// Whether a text is a whole number written in decimal digits alone.
fn is_int(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Whether a text holds ASCII letters and digits and the punctuation alone.
fn only(text: &str, punctuation: &str) -> bool {
    text.chars()
        .all(|c| c.is_ascii_alphanumeric() || punctuation.contains(c))
}

/// What the player is told of each refusal, a sentence each, by `net::Refusal`'s number
/// (OnlineSession.Refusals).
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

/// This game's own online data (the server's and net rules) does not read: no session is made.
pub const NO_DATA: &str = "This game's online data does not read: reinstall it.";

/// The connection was never made.
pub const NO_CONNECTION: &str = "Could not reach the server: try again later.";

/// The connection was made, then lost.
pub const LOST: &str = "The connection to the server was lost.";

/// The connection was let go by the server after this game stalled (a long load, a machine
/// asleep): its silence timed out.
pub const AWAY: &str = "This game stalled too long, and the server let it go.";

/// What the player is told of a refusal, in the language.
pub fn refusal(lang: &Language, reason: i32) -> String {
    match usize::try_from(reason).ok().and_then(|at| REFUSALS.get(at)) {
        Some(said) => lang.t(said),
        None => lang.t("The server refused this game."),
    }
}
