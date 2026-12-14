//! Her rooms checked for sense (ADR 0148): `-- [SHIP...] [--rule a,b] [--room TEXT|#N] [--show]`.

use drawing::room_check::{self, Finding, Rule};
use drawing::room_kind::RoomKind;
use drawing::survey::Survey;
use sim::brawl_rules::BrawlRules;
use sim::ship_layout::ShipLayout;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::process::ExitCode;
use std::sync::Arc;

struct Asked {
    ships: Vec<String>,
    rules: Vec<Rule>,
    room: Option<String>,
    out: String,
    limit: usize,
    show: bool,
}

fn asked(root: &str) -> Asked {
    let mut asked = Asked {
        ships: Vec::new(),
        rules: Rule::ALL.to_vec(),
        room: None,
        out: "rooms-out".to_owned(),
        limit: 20,
        show: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |what: &str| args.next().unwrap_or_else(|| panic!("{arg} wants {what}"));
        match arg.as_str() {
            "--rule" => {
                asked.rules = value("rule names")
                    .split(',')
                    .map(|name| {
                        Rule::named(name).unwrap_or_else(|| {
                            let all: Vec<&str> = Rule::ALL.iter().map(|r| r.name()).collect();
                            panic!("no rule {name}: {}", all.join(", "))
                        })
                    })
                    .collect();
            }
            "--room" => asked.room = Some(value("words of a room's name").to_lowercase()),
            "--out" => asked.out = value("a folder"),
            "--limit" => asked.limit = value("a count").parse().expect("--limit N"),
            "--show" => asked.show = true,
            "--rules" => {
                for rule in Rule::ALL {
                    println!("{:<22} {}", rule.name(), rule.asks());
                }
                std::process::exit(0);
            }
            ship => asked.ships.push(ship.to_owned()),
        }
    }
    if asked.ships.is_empty() {
        let mut all: Vec<String> = std::fs::read_dir(format!("{root}/ships"))
            .expect("data/ships")
            .filter_map(|entry| {
                let name = entry.ok()?.file_name().into_string().ok()?;
                name.strip_suffix(".json").map(str::to_owned)
            })
            .collect();
        all.sort();
        asked.ships = all;
    }
    asked
}

fn load(root: &str, name: &str) -> Arc<ShipLayout> {
    let relative = format!("ships/{name}.json");
    let kinds = Arc::new(sim::prop_kinds::PropKinds::load(root).expect("prop kinds"));
    let value = sim::data::data_files::DataFiles::new(root)
        .file(&relative)
        .unwrap_or_else(|e| panic!("{relative}: {e}"));
    let mut layout =
        sim::data::ship_loaders::ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
            .unwrap_or_else(|e| panic!("{e}"));
    layout.resource_name = name.to_owned();
    Arc::new(layout)
}

/// A room by words of its name, or `#N` by its index.
fn matches(words: Option<&String>, layout: &ShipLayout, room: usize) -> bool {
    words.is_none_or(|words| match words.strip_prefix('#') {
        Some(index) => index.parse() == Ok(room),
        None => layout.rooms[room]
            .name
            .to_lowercase()
            .contains(words.as_str()),
    })
}

/// Each room asked for: its pieces and its drawn parts, as the checks read them.
fn show(layout: &Arc<ShipLayout>, kinds: &[RoomKind], asked: &Asked, rules: &BrawlRules) {
    let contents = room_check::contents(layout, rules);
    for (index, room) in layout.rooms.iter().enumerate() {
        if !matches(asked.room.as_ref(), layout, index) {
            continue;
        }
        let area = room.area;
        println!(
            "  #{index} \"{}\" {:?}, floor {:.2}, ({:.2}, {:.2}) to ({:.2}, {:.2})",
            room.name,
            kinds[index],
            room.floor_height,
            area.position.x,
            area.position.y,
            area.end().x,
            area.end().y
        );
        for (kind, at) in &contents[index].pieces {
            println!(
                "    {:<14} ({:.2}, {:.2}) {:.2} × {:.2}",
                kind.name(),
                at.position.x,
                at.position.y,
                at.size.x,
                at.size.y
            );
        }
        let drawn: Vec<String> = contents[index]
            .drawn
            .iter()
            .map(|(part, count)| format!("{part} {count}"))
            .collect();
        println!("    drawn: {}", drawn.join(", "));
    }
}

fn line(layout: &ShipLayout, kinds: &[RoomKind], finding: &Finding) -> String {
    let room = &layout.rooms[finding.room];
    format!(
        "{:<20} #{} \"{}\" {:?}, floor {:.2}, at ({:.2}, {:.2}): {}",
        finding.rule.name(),
        finding.room,
        room.name,
        kinds[finding.room],
        room.floor_height,
        finding.at.x,
        finding.at.y,
        finding.says
    )
}

fn json_text(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

fn main() -> ExitCode {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    let asked = asked(root);
    let rules = sim::brawl_rules::BrawlRules::load_default(root).expect("brawl rules");
    let grid = Arc::new(sim::IndexRules::load_default(root).expect("the grid"));
    if asked.show {
        for name in &asked.ships {
            let layout = load(root, name);
            println!("{name}:");
            show(&layout, Survey::new(&layout).kinds(), &asked, &rules);
        }
        return ExitCode::SUCCESS;
    }
    std::fs::create_dir_all(&asked.out).expect("the out folder");

    let mut report = String::from("# Her rooms checked (ADR 0148)\n\n");
    let mut json = Vec::new();
    let mut total = 0;
    let mut rooms_total = 0;
    let mut per_ship = Vec::new();
    for name in &asked.ships {
        let layout = load(root, name);
        let kinds = Survey::new(&layout).kinds().to_vec();
        let found: Vec<Finding> = room_check::check(&layout, &rules, &grid)
            .into_iter()
            .filter(|f| asked.rules.contains(&f.rule))
            .filter(|f| matches(asked.room.as_ref(), &layout, f.room))
            .collect();
        let mut by_rule: BTreeMap<Rule, Vec<&Finding>> = BTreeMap::new();
        for finding in &found {
            by_rule.entry(finding.rule).or_default().push(finding);
        }
        let rooms = found
            .iter()
            .map(|f| f.room)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        println!(
            "{name}: {} rooms, {} findings in {rooms}",
            layout.rooms.len(),
            found.len()
        );
        let _ = writeln!(
            report,
            "## {name}\n\n{} rooms, {} findings in {rooms} of them.\n",
            layout.rooms.len(),
            found.len()
        );
        for (rule, all) in &by_rule {
            println!("  {:<22} {:>5}", rule.name(), all.len());
            for finding in all.iter().take(asked.limit) {
                println!("    {}", line(&layout, &kinds, finding));
            }
            if all.len() > asked.limit {
                println!(
                    "    … {} more in {}/report.md",
                    all.len() - asked.limit,
                    asked.out
                );
            }
            let _ = writeln!(
                report,
                "### {} ({})\n\n{}.\n\n```",
                rule.name(),
                all.len(),
                rule.asks()
            );
            for finding in all {
                let _ = writeln!(report, "{}", line(&layout, &kinds, finding));
            }
            let _ = writeln!(report, "```\n");
        }
        for finding in &found {
            let room = &layout.rooms[finding.room];
            json.push(format!(
                "{{\"ship\":{},\"rule\":\"{}\",\"room\":{},\"name\":{},\"kind\":\"{:?}\",\"floor\":{:.3},\"x\":{:.3},\"z\":{:.3},\"says\":{}}}",
                json_text(name),
                finding.rule.name(),
                finding.room,
                json_text(&room.name),
                kinds[finding.room],
                room.floor_height,
                finding.at.x,
                finding.at.y,
                json_text(&finding.says)
            ));
        }
        total += found.len();
        rooms_total += rooms;
        per_ship.push(format!("{name} {}", found.len()));
    }
    std::fs::write(format!("{}/report.md", asked.out), report).expect("report.md");
    std::fs::write(
        format!("{}/findings.json", asked.out),
        format!("[\n{}\n]\n", json.join(",\n")),
    )
    .expect("findings.json");
    if total == 0 {
        println!("rooms: CLEAN");
        ExitCode::SUCCESS
    } else {
        println!(
            "rooms: {total} findings in {rooms_total} rooms ({})",
            per_ship.join(", ")
        );
        ExitCode::FAILURE
    }
}
