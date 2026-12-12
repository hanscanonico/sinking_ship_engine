//! What a loopback pretends the wire does to each packet (the Unity port's `NetConditions`):
//! how late it comes, how much that varies either way, and how often it never comes. The
//! offline game's are all zero; `--net-sim=latency:120,jitter:20,loss:5` makes it lie (SH11).

/// The lies of a wire, in seconds and a chance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NetConditions {
    /// Seconds each packet takes, one way.
    pub latency: f64,
    /// Up to this many seconds more or less, drawn per packet.
    pub jitter: f64,
    /// The chance, 0…1, that a packet is lost.
    pub loss: f64,
}

impl NetConditions {
    pub fn new(latency_s: f64, jitter_s: f64, loss_chance: f64) -> NetConditions {
        NetConditions {
            latency: latency_s,
            jitter: jitter_s,
            loss: loss_chance,
        }
    }

    /// The conditions a text names, as `latency:MS,jitter:MS,loss:PERCENT` in any order, any
    /// of them left out at zero; `None` when it is not that. A number is read as .NET's
    /// invariant `double.TryParse` reads one (white space around it allowed).
    pub fn parse(text: &str) -> Option<NetConditions> {
        let mut parsed = NetConditions::default();
        for part in text.split(',') {
            if part.is_empty() {
                continue;
            }

            let pair: Vec<&str> = part.split(':').collect();
            if pair.len() != 2 {
                return None;
            }

            let value = Self::number(pair[1])?;
            if value.is_nan() || value.is_infinite() || value < 0.0 {
                return None;
            }

            match pair[0] {
                "latency" => parsed.latency = value / 1000.0,
                "jitter" => parsed.jitter = value / 1000.0,
                "loss" => {
                    if value > 100.0 {
                        return None;
                    }

                    parsed.loss = value / 100.0;
                }
                _ => return None,
            }
        }

        Some(parsed)
    }

    /// `NumberStyles.Float`: white space either side, a sign, a point and an exponent.
    fn number(text: &str) -> Option<f64> {
        let white = |glyph: char| matches!(glyph, '\u{9}'..='\u{d}' | ' ');
        text.trim_matches(white).parse::<f64>().ok()
    }
}
