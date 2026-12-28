//! A match of bots heard by one seat, or the intro, written to a WAV with no window (ADR 0176).
//! ```sh
//! cargo run --profile play -p last_one_dry --example listen -- [OUT.wav] [--ship=titanic] [--seed=1] [--seats=8] [from=0] [to=120] [seat=0] [at=X,Y,Z] [night] [mono] [only=NAME,NAME]
//! cargo run --profile play -p last_one_dry --example listen -- [OUT.wav] film [night] [mono]
//! ```

use last_one_dry::Recorded;
use sim::match_args::{MatchArgs, RunMatch};
use std::io::Write;

const RATE: u32 = 48_000;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |key: &str, or: f64| {
        args.iter()
            .find_map(|a| a.strip_prefix(key))
            .and_then(|v| v.parse().ok())
            .unwrap_or(or)
    };
    let (from, to, seat) = (
        number("from=", 0.0),
        number("to=", 120.0),
        number("seat=", 0.0),
    );
    let out = args
        .iter()
        .find(|a| a.ends_with(".wav"))
        .cloned()
        .unwrap_or_else(|| "listen-out/match.wav".to_owned());
    let said = |word: &str| args.iter().any(|a| a == word);
    if said("film") {
        let heard = last_one_dry::film_heard(RATE, said("night"), said("mono"));
        write_wav(&out, &sampled(&heard.expect("the intro"))).expect("the WAV");
        return;
    }
    let mut asked: Vec<String> = args
        .iter()
        .filter(|a| a.starts_with("--"))
        .cloned()
        .collect();
    asked.push(format!("--data={}", bots::data_root()));
    let mut problems = Vec::new();
    let Some(config) = RunMatch::chosen_config(&MatchArgs::parse(&asked), &mut problems) else {
        eprintln!("no match: {}", problems.join("; "));
        std::process::exit(2);
    };
    let mut heard = Recorded::new(&config, seat as usize, RATE).expect("the sound kit");
    heard.listening(said("night"), said("mono"));
    if let Some(names) = args.iter().find_map(|a| a.strip_prefix("only=")) {
        heard.only(&names.split(',').collect::<Vec<_>>());
    }
    heard.stood = args.iter().find_map(|a| {
        let at = a.strip_prefix("at=")?.split(',');
        let at: Vec<f32> = at.filter_map(|v| v.parse().ok()).collect();
        <[f32; 3]>::try_from(at).ok().map(Into::into)
    });

    let mut samples: Vec<i16> = Vec::new();
    let mut lines = [0u32; 5];
    let mut told = std::collections::BTreeMap::new();
    let mut tick = 0u32;
    let mut marked = None;
    println!(
        "  time   rms dB  peak dB  voices  decay s  answer  engine  steam  pours  tension  score"
    );
    let (mut sum, mut peak, mut voices, mut count) = (0.0f64, 0.0f32, 0, 0usize);
    loop {
        let seconds = f64::from(tick) / f64::from(sim::ticks::Ticks::RATE);
        if seconds >= to {
            break;
        }
        let Some(sound) = heard.tick() else {
            break;
        };
        tick += 1;
        let sound = sound.to_vec();
        let moment = heard.moment();
        if moment != marked {
            marked = moment;
            if let Some(moment) = moment {
                println!("{seconds:>6.1}  the score marks: {moment:?}");
            }
        }
        if seconds < from {
            continue;
        }
        samples.extend(sampled(&sound));
        sum += sound.iter().map(|s| f64::from(s * s)).sum::<f64>();
        peak = sound.iter().fold(peak, |m, s| m.max(s.abs()));
        count += sound.len();
        voices = voices.max(heard.voices());
        let captions = heard.captions();
        lines[captions.len().min(4)] += 1;
        for caption in &captions {
            *told.entry(caption.words).or_insert(0u32) += 1;
        }
        if tick.is_multiple_of(5 * sim::ticks::Ticks::RATE as u32) {
            let space = heard.space();
            let (engine, steam, pours) = heard.kept();
            let (tension, layers) = heard.score();
            let layers: Vec<String> = layers.iter().map(|level| format!("{level:.1}")).collect();
            println!(
                "{:>6.0}  {:>7.1}  {:>7.1}  {voices:>6}  {:>7.2}  {:>6.2}  {engine:>6.2}  {steam:>5.2}  {pours:>5}  {tension:>7.2}  {}",
                seconds,
                10.0 * (sum / count as f64).max(1e-12).log10(),
                20.0 * peak.max(1e-6).log10(),
                space.decay,
                space.level,
                layers.join(" "),
            );
            (sum, peak, voices, count) = (0.0, 0.0, 0, 0);
        }
    }
    write_wav(&out, &samples).expect("the WAV");
    println!("{:?}", heard.heard());
    let ticks = lines.iter().sum::<u32>().max(1) as f32;
    let share: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(n, t)| format!("{n}: {:.0}%", 100.0 * *t as f32 / ticks))
        .collect();
    println!(
        "captions at once, by share of the time: {}",
        share.join(", ")
    );
    for (words, t) in &told {
        println!(
            "  {:>5.1} s  {words}",
            *t as f32 / sim::ticks::Ticks::RATE as f32
        );
    }
}

fn sampled(sound: &[f32]) -> Vec<i16> {
    let samples = sound.iter().map(|s| (s * f32::from(i16::MAX)) as i16);
    samples.collect()
}

/// Two channels of 16 bits.
fn write_wav(path: &str, samples: &[i16]) -> std::io::Result<()> {
    if let Some(folder) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(folder)?;
    }
    println!(
        "{path}: {:.1} s",
        samples.len() as f64 / 2.0 / f64::from(RATE)
    );
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let bytes = samples.len() as u32 * 2;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + bytes).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&RATE.to_le_bytes())?;
    file.write_all(&(RATE * 4).to_le_bytes())?;
    file.write_all(&4u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&bytes.to_le_bytes())?;
    for sample in samples {
        file.write_all(&sample.to_le_bytes())?;
    }
    file.flush()
}
