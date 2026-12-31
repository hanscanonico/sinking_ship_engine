//! Her way through a match's sea, which goes by her as the ice in it does (ADR 0611).

use super::Play;
use drawing::iceberg::Stream;
use glam::Vec3;
use shoal_render::Renderer;

impl Play {
    /// None in a film, whose shots tell their own.
    fn stream(&self) -> Stream {
        let game = self.view.game.as_ref().filter(|_| self.intro.is_none());
        let (Some(game), Some(view)) = (game, &self.her.sinking) else {
            return Stream::default();
        };
        let (then, now) = (f64::from(game.then.tick), f64::from(game.now.tick));
        let tick = then + (now - then) * self.view.alpha;
        view.stream(tick).unwrap_or_default()
    }

    pub fn make_way(&self, r: &mut Renderer) {
        if let Some(sea) = r.ocean.as_mut().filter(|_| self.intro.is_none()) {
            let stream = self.stream();
            (sea.gone, sea.going) = (stream.gone, stream.going);
            sea.wash = stream.way.clamp(0.0, 1.0);
        }
    }

    /// The wind her own way makes, m/s.
    pub fn wind_of_her_way(&self) -> Vec3 {
        if self.intro.is_some() {
            return self.film_wind();
        }
        let bow = self.ship_matrix().transform_vector3(Vec3::X);
        let bow = Vec3::new(bow.x, 0.0, bow.z).normalize_or(Vec3::X);
        let going = self.stream().going;
        bow * Vec3::new(going.x, 0.0, going.y).dot(bow)
    }
}
