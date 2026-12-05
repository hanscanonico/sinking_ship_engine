//! A tick of parallel systems with structural changes gives the same world
//! (entity ids, order and values) with 1, 2, 7 and 20 threads.

use shoal_ecs::{Entity, World};
use shoal_jobs::JobPool;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pos(f32, f32);
#[derive(Clone, Copy, Debug, PartialEq)]
struct Vel(f32, f32);
#[derive(Clone, Copy, Debug, PartialEq)]
struct Energy(u32);
#[derive(Clone, Copy, Debug, PartialEq)]
struct Child(Entity);
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tired;

/// (entity bits, position bits, energy, child bits, tired) per entity, in iteration order.
type Snapshot = Vec<(u64, [u32; 4], Option<u32>, Option<u64>, bool)>;

fn run(threads: usize) -> Snapshot {
    let pool = JobPool::new(threads);
    let mut world = World::new();
    for i in 0..3000u32 {
        let f = i as f32;
        world.spawn((
            Pos(f, -f),
            Vel((f * 0.37).sin(), (f * 0.11).cos()),
            Energy(i % 97),
        ));
    }
    for tick in 0..12u32 {
        world
            .query::<(&mut Pos, &Vel)>()
            .par_for_each(&pool, 64, |_, (p, v)| {
                p.0 += v.0 * 0.016;
                p.1 += v.1 * 0.016;
            });
        let mut commands = world
            .query::<(Entity, &Pos, &mut Energy, Option<&Tired>)>()
            .par_for_each_with_commands(&pool, 37, |e, (_, p, energy, tired), cmds| {
                energy.0 = energy.0.wrapping_mul(31).wrapping_add(tick) % 1000;
                match energy.0 % 10 {
                    0 => cmds.despawn(e),
                    1 if tired.is_none() => cmds.insert(e, Tired),
                    2 if tired.is_some() => cmds.remove::<Tired>(e),
                    3 => {
                        cmds.spawn((*p, Vel(0.0, 1.0), Energy(energy.0 / 2)));
                        cmds.insert(e, Child(e));
                    }
                    _ => {}
                }
            });
        commands.apply(&mut world);
    }
    world
        .query::<(
            Entity,
            Option<&Pos>,
            Option<&Energy>,
            Option<&Child>,
            Option<&Tired>,
        )>()
        .iter()
        .map(|(e, p, en, c, t)| {
            let p = p.map_or([0; 2], |p| [p.0.to_bits(), p.1.to_bits()]);
            (
                e.to_bits(),
                [p[0], p[1], 0, 0],
                en.map(|x| x.0),
                c.map(|c| c.0.to_bits()),
                t.is_some(),
            )
        })
        .collect()
}

#[test]
fn parallel_tick_with_commands_is_identical_for_every_thread_count() {
    let reference = run(1);
    assert!(
        reference.len() > 1000,
        "the test should keep a real population"
    );
    for threads in [2, 7, 20] {
        assert_eq!(
            run(threads),
            reference,
            "world differs with {threads} threads"
        );
    }
}

#[test]
fn par_for_each_matches_serial_for_each() {
    let build = || {
        let mut w = World::new();
        for i in 0..20_000u32 {
            w.spawn((Pos(i as f32, 0.0), Vel(1.0, (i as f32).sqrt())));
        }
        w
    };
    let step = |p: &mut Pos, v: &Vel| {
        p.0 = (p.0 + v.0).mul_add(1.0001, v.1.sin());
        p.1 += v.1;
    };
    let mut serial = build();
    serial
        .query::<(&mut Pos, &Vel)>()
        .for_each(|_, (p, v)| step(p, v));
    let serial: Vec<Pos> = serial.query::<&Pos>().iter().copied().collect();
    for threads in [1, 2, 7, 20] {
        let pool = JobPool::new(threads);
        let mut w = build();
        w.query::<(&mut Pos, &Vel)>()
            .par_for_each(&pool, 512, |_, (p, v)| step(p, v));
        let par: Vec<Pos> = w.query::<&Pos>().iter().copied().collect();
        assert_eq!(par, serial, "{threads} threads");
    }
}
