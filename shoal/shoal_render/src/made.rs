//! The lit pipelines made apart by what each draw asks of their shader, where that pays (ADR 0606).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, OnceLock};

use wgpu::WasmNotSend;

use crate::{MaterialDesc, Shading, Surface, LAYER_INSIDE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    /// Plating or planking, and the material extension with them.
    Plated,
    /// A shading model of its own (skin, hair, cloth, eyes).
    Shaded,
}

/// The `LAYER_*` bits its lamps light, and those that lamps with shadows do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lit {
    pub any: u32,
    pub shadowed: u32,
}

/// What of the lit shader a draw asks for: the rest is left out of its pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Asks {
    kind: Kind,
    /// Some of it stands inside her: her rooms' light, her probe and what the water left.
    inside: bool,
    /// A lamp may light some of it, and may do so past a shadow.
    lamps: bool,
    shadows: bool,
    /// Hair, or cut out by its picture: Apple's GPUs hide nothing behind what may discard.
    cuts: bool,
}

const MOST: usize = 48;

impl Asks {
    /// None for all there is: ice, a window, or plates with a shading model, each rare.
    pub fn of(m: &MaterialDesc, layers: u32, lit: Lit) -> Option<Asks> {
        let plated = m.plating.is_some() || m.planking.is_some();
        let kind = match (plated, m.shading != Shading::Standard) {
            (false, false) => Kind::Plain,
            (true, false) => Kind::Plated,
            (false, true) => Kind::Shaded,
            (true, true) => return None,
        };
        if m.ice.is_some() || matches!(m.surface, Surface::Window(_)) {
            return None;
        }
        Some(Asks {
            kind,
            inside: layers & LAYER_INSIDE != 0,
            lamps: layers & lit.any != 0,
            shadows: layers & lit.shadowed != 0,
            cuts: m.alpha_cutoff > 0.0 || matches!(m.shading, Shading::Hair(_)),
        })
    }

    fn index(self) -> usize {
        let parts = [self.inside, self.lamps, self.shadows, self.cuts];
        (parts.iter()).fold(self.kind as usize, |all, &has| all << 1 | usize::from(has))
    }

    /// The shaders' `HAS_*` constants, as wgpu takes them.
    #[cfg_attr(
        target_family = "wasm",
        expect(dead_code, reason = "a page makes none apart")
    )]
    pub fn constants(self) -> [(&'static str, f64); 8] {
        [
            ("HAS_PLATING", self.kind == Kind::Plated),
            ("HAS_SHADING", self.kind == Kind::Shaded),
            ("HAS_INSIDE", self.inside),
            ("HAS_LAMPS", self.lamps),
            ("HAS_LAMP_SHADOWS", self.shadows),
            ("HAS_CUTS", self.cuts),
            ("HAS_WINDOW", false),
            ("HAS_ICE", false),
        ]
        .map(|(name, has)| (name, f64::from(u8::from(has))))
    }
}

/// Apple's GPUs pay for a branch not taken, in the registers it would need: half of the lit pass.
pub(crate) fn pays(device: &wgpu::Device) -> bool {
    device.adapter_info().backend == wgpu::Backend::Metal
}

/// A lit pipeline with all there is, and where it pays those with less, each made once asked for.
pub(crate) struct Made {
    all: wgpu::RenderPipeline,
    apart: Option<Apart>,
}

type Fewer = [OnceLock<wgpu::RenderPipeline>; MOST];

struct Apart {
    made: Arc<Fewer>,
    asked: [AtomicBool; MOST],
    orders: Option<mpsc::Sender<Asks>>,
    over: Arc<AtomicBool>,
    maker: Option<shoal_os::thread::JoinHandle<()>>,
}

impl Made {
    /// `make` is given the constants to make one with, none for all there is.
    pub fn new(
        device: &wgpu::Device,
        make: impl Fn(&wgpu::Device, &[(&str, f64)]) -> wgpu::RenderPipeline + WasmNotSend + 'static,
    ) -> Made {
        let all = make(device, &[]);
        #[cfg(target_family = "wasm")]
        let apart: Option<Option<Apart>> = None;
        #[cfg(not(target_family = "wasm"))]
        let apart = pays(device).then(|| Apart::new(device.clone(), make));
        Made {
            all,
            apart: apart.flatten(),
        }
    }

    /// The one for what is asked, or till that is made the one with all: they draw the same.
    pub fn of(&self, asks: impl FnOnce() -> Option<Asks>) -> &wgpu::RenderPipeline {
        let fewer = self.apart.as_ref().and_then(|apart| apart.of(asks()?));
        fewer.unwrap_or(&self.all)
    }
}

impl Apart {
    /// None where the system gives no thread.
    #[cfg(not(target_family = "wasm"))]
    fn new(
        device: wgpu::Device,
        make: impl Fn(&wgpu::Device, &[(&str, f64)]) -> wgpu::RenderPipeline + Send + 'static,
    ) -> Option<Apart> {
        let made: Arc<Fewer> = Arc::new(std::array::from_fn(|_| OnceLock::new()));
        let over = Arc::new(AtomicBool::new(false));
        let (orders, taken) = mpsc::channel::<Asks>();
        let (into, ends) = (made.clone(), over.clone());
        let maker = shoal_os::thread::Builder::new()
            .name("lit pipelines".into())
            .spawn(move || {
                for asks in taken {
                    if ends.load(Ordering::Relaxed) {
                        return;
                    }
                    into[asks.index()].get_or_init(|| make(&device, &asks.constants()));
                }
            })
            .ok()?;
        Some(Apart {
            made,
            asked: std::array::from_fn(|_| AtomicBool::new(false)),
            orders: Some(orders),
            over,
            maker: Some(maker),
        })
    }

    fn of(&self, asks: Asks) -> Option<&wgpu::RenderPipeline> {
        let k = asks.index();
        let made = self.made[k].get();
        if made.is_none() && !self.asked[k].swap(true, Ordering::Relaxed) {
            if let Some(orders) = &self.orders {
                // Refused only once its maker is gone: all there is goes on being drawn with.
                let _ = orders.send(asks);
            }
        }
        made
    }
}

impl Drop for Apart {
    /// Joined, as a process that ends while Metal compiles may fall over.
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        self.orders = None;
        if let Some(maker) = self.maker.take() {
            let _ = maker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cloth, Planking, Window, LAYER_OPEN_AIR};

    const DARK: Lit = Lit {
        any: 0,
        shadowed: 0,
    };
    /// Her rooms' lamps have shadows, her decks' none.
    const LAMPS: Lit = Lit {
        any: LAYER_INSIDE | LAYER_OPEN_AIR,
        shadowed: LAYER_INSIDE,
    };

    fn asked(asks: Option<Asks>) -> Vec<&'static str> {
        (asks.expect("fewer than all").constants().into_iter())
            .filter(|(_, has)| *has > 0.0)
            .map(|(name, _)| name)
            .collect()
    }

    fn planked() -> MaterialDesc {
        MaterialDesc {
            planking: Some(Planking {
                wide: 0.12,
                long: 6.0,
                varied: 0.5,
                weather: 0.5,
                silver: glam::Vec3::ONE,
            }),
            ..MaterialDesc::default()
        }
    }

    fn cloth() -> MaterialDesc {
        MaterialDesc {
            shading: Shading::Cloth(Cloth::WOOL),
            ..MaterialDesc::default()
        }
    }

    #[test]
    fn a_draw_is_made_with_what_it_asks_for_and_no_more() {
        let plain = MaterialDesc::default();
        let (open, both) = (LAYER_OPEN_AIR, LAYER_OPEN_AIR | LAYER_INSIDE);
        assert_eq!(asked(Asks::of(&plain, open, DARK)), [""; 0]);
        assert_eq!(asked(Asks::of(&plain, open, LAMPS)), ["HAS_LAMPS"]);
        assert_eq!(asked(Asks::of(&planked(), open, DARK)), ["HAS_PLATING"]);
        assert_eq!(
            asked(Asks::of(&cloth(), both, LAMPS)),
            ["HAS_SHADING", "HAS_INSIDE", "HAS_LAMPS", "HAS_LAMP_SHADOWS"]
        );
    }

    #[test]
    fn what_is_rare_is_drawn_with_all_there_is() {
        let window = MaterialDesc {
            surface: Surface::Window(Window::CLEAR),
            ..MaterialDesc::default()
        };
        let both = MaterialDesc {
            shading: cloth().shading,
            ..planked()
        };
        for rare in [window, both] {
            assert_eq!(Asks::of(&rare, LAYER_OPEN_AIR, DARK), None);
        }
    }

    #[test]
    fn no_two_that_ask_for_different_things_share_a_pipeline() {
        let mut taken = std::collections::BTreeMap::new();
        for m in [MaterialDesc::default(), planked(), cloth()] {
            for layers in [LAYER_OPEN_AIR, LAYER_INSIDE] {
                for lit in [DARK, LAMPS] {
                    let asks = Asks::of(&m, layers, lit).expect("fewer than all");
                    assert!(asks.index() < MOST);
                    let first = *taken.entry(asks.index()).or_insert(asks);
                    assert_eq!(first, asks);
                }
            }
        }
        assert_eq!(taken.len(), 12);
    }

    #[test]
    fn every_constant_is_one_the_lit_shaders_have() {
        let asks = Asks::of(&MaterialDesc::default(), 0, DARK).expect("fewer than all");
        for name in ["pbr", "skin_pbr"] {
            let source = crate::wgsl::source(name);
            for (constant, _) in asks.constants() {
                let said = format!("override {constant}: bool = true;");
                assert!(source.contains(&said), "{name}: {constant}");
            }
        }
    }
}
