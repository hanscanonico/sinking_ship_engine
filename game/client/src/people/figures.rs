//! The people's figures as read and readied, once for the process.

use crate::ahead::Ahead;
use crate::figure_shading;
use drawing::figure_look;
use shoal_asset::bake::{default_cache_dir, load_or_bake_figures, BakeOptions, FigureLibrary};
use shoal_asset::figure::Figure;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// The readied figures drop their textures: read again for the upload.
pub(super) static LIBRARY: Ahead<FigureLibrary> =
    Ahead::new("the people's pictures", figure_library);

pub(super) fn figure_library() -> FigureLibrary {
    let read = load_or_bake_figures(
        &figure_paths(),
        &default_cache_dir(),
        BakeOptions::default(),
    );
    read.unwrap_or_else(|e| crate::crash::fatal(&format!("the people's figures: {e:?}")))
        .0
}

/// All that is read of them, made where it is missing.
#[cfg(not(target_family = "wasm"))]
pub fn bake() -> Result<(), shoal_asset::AssetError> {
    let library = figure_library();
    super::outfit::skins_baked(library.figures.iter().map(|baked| &baked.figure)).1?;
    super::outfit::folds_baked().map(drop)
}

pub(super) static FIGURES: Mutex<Option<Arc<Vec<Figure>>>> = Mutex::new(None);
/// Whether a film may yet play: what only its people wear is kept that long.
static FILM_AHEAD: AtomicBool = AtomicBool::new(true);

/// Once for the process, every match's people made of them; textures not kept.
pub fn readied_figures() -> Arc<Vec<Figure>> {
    let mut held = FIGURES.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(held.get_or_insert_with(|| {
        let made = shoal_os::time::Instant::now();
        let mut figures: Vec<Figure> = figure_library()
            .figures
            .into_iter()
            .map(|baked| baked.figure)
            .collect();
        let read = made.elapsed();
        if !FILM_AHEAD.load(Ordering::Relaxed) {
            shed(&mut figures);
        }
        shoal_os::thread::scope(|scope| {
            for figure in &mut figures {
                scope.spawn(|| {
                    ready_figure(figure);
                });
            }
        });
        log::info!(
            "the people's {} figures read in {read:?}, and readied in {:?}",
            figures.len(),
            made.elapsed() - read
        );
        Arc::new(figures)
    }))
}

/// Whether `readied_figures` would give them at once.
pub fn are_figures_readied() -> bool {
    FIGURES.try_lock().is_ok_and(|held| held.is_some())
}

/// `readied_figures` from now on, for matches alone.
pub(super) fn shed_figures() -> Arc<Vec<Figure>> {
    FILM_AHEAD.store(false, Ordering::Relaxed);
    let mut figures = readied_figures();
    let mut held = FIGURES.lock().unwrap_or_else(PoisonError::into_inner);
    // Let go first, or they are copied whole to be emptied.
    *held = None;
    let own: &mut Vec<Figure> = Arc::make_mut(&mut figures);
    shed(own);
    *held = Some(Arc::clone(&figures));
    figures
}

/// Emptied, not taken out: the parts on the GPU are told by their place.
fn shed(figures: &mut [Figure]) {
    let parts = figures.iter_mut().flat_map(|figure| &mut figure.parts);
    for part in parts.filter(|part| figure_look::filmed_only(&part.name)) {
        part.vertices = Vec::new();
        part.indices = Vec::new();
        part.morphs = Vec::new();
    }
}

pub(super) fn ready_figure(figure: &mut Figure) {
    dress_figure(figure);
    crate::figure_bind::settle(figure);
}

fn dress_figure(figure: &mut Figure) {
    crate::worn_over::fit(figure);
    crate::straps::lay_braces(figure);
    figure_shading::ready(figure);
    crate::trimmings::lay(figure);
}

#[cfg(test)]
pub fn readied_unbound() -> Vec<Figure> {
    let baked = figure_library().figures.into_iter();
    baked
        .map(|baked| {
            let mut figure = baked.figure;
            dress_figure(&mut figure);
            figure
        })
        .collect()
}

/// Begun ahead of the first match's `People::new`, which waits for what is left.
pub fn ready_figures_ahead(film: bool) {
    FILM_AHEAD.store(film, Ordering::Relaxed);
    LIBRARY.begin();
    let spawned = shoal_os::thread::Builder::new()
        .name("the people's figures".into())
        .spawn(|| drop(readied_figures()));
    if let Err(why) = spawned {
        log::warn!("the people's figures are left to the first match: {why}");
    }
}

/// In `figure_look::FIGURES`'s order.
pub fn figure_paths() -> Vec<std::path::PathBuf> {
    let root = crate::asset_path("figures");
    figure_look::FIGURES
        .iter()
        .map(|name| root.join(format!("{name}.glb")))
        .collect()
}
