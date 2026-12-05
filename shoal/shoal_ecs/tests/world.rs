//! Entities, components, archetype moves, ordering and drop accounting.

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use shoal_ecs::{Commands, Entity, World};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Pos(f32, f32);
#[derive(Debug, Clone, Copy, PartialEq)]
struct Vel(f32, f32);
#[derive(Debug, Clone, PartialEq)]
struct Name(String);
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tag;

/// Counts live instances through a shared counter.
struct Tracked(Arc<AtomicUsize>);
impl Tracked {
    fn new(c: &Arc<AtomicUsize>) -> Self {
        c.fetch_add(1, Ordering::SeqCst);
        Tracked(Arc::clone(c))
    }
}
impl Drop for Tracked {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[test]
fn spawn_get_despawn() {
    let mut world = World::new();
    let a = world.spawn((Pos(1.0, 2.0), Vel(0.0, 1.0)));
    let b = world.spawn((Name("b".into()),));
    assert_eq!(world.len(), 2);
    assert_eq!(world.get::<Pos>(a), Some(&Pos(1.0, 2.0)));
    assert_eq!(world.get::<Vel>(b), None);
    assert!(world.has::<Name>(b));
    world.get_mut::<Pos>(a).unwrap().0 = 9.0;
    assert_eq!(world.get::<Pos>(a).unwrap().0, 9.0);

    assert!(world.despawn(a));
    assert!(!world.despawn(a));
    assert!(!world.is_alive(a));
    assert_eq!(world.get::<Pos>(a), None);
    assert_eq!(world.len(), 1);

    // The slot is reused with a new generation; the old handle stays dead.
    let c = world.spawn((Pos(0.0, 0.0),));
    assert_eq!(c.index(), a.index());
    assert_ne!(c.generation(), a.generation());
    assert!(!world.is_alive(a));
    assert!(world.is_alive(c));
    assert_eq!(Entity::from_bits(c.to_bits()), c);
}

#[test]
fn empty_bundle_and_zero_sized_components() {
    let mut world = World::new();
    let e = world.spawn(());
    assert!(world.is_alive(e));
    let t = world.spawn((Tag, Pos(1.0, 1.0)));
    assert_eq!(world.get::<Tag>(t), Some(&Tag));
    assert!(world.insert(e, Tag));
    assert_eq!(world.query::<&Tag>().count(), 2);
    assert_eq!(world.remove::<Tag>(e), Some(Tag));
    assert!(world.despawn(t));
}

#[test]
fn over_aligned_components() {
    #[repr(align(64))]
    #[derive(Debug, PartialEq)]
    struct Line([u8; 3]);
    let mut world = World::new();
    let es: Vec<Entity> = (0..100)
        .map(|i| world.spawn((Line([i as u8; 3]), i as u64)))
        .collect();
    for (i, &e) in es.iter().enumerate() {
        let l = world.get::<Line>(e).unwrap();
        assert_eq!(l as *const Line as usize % 64, 0);
        assert_eq!(l.0, [i as u8; 3]);
    }
}

#[test]
fn insert_and_remove_move_between_archetypes() {
    let mut world = World::new();
    let e = world.spawn((Pos(1.0, 1.0),));
    let other = world.spawn((Pos(2.0, 2.0),));
    assert!(world.insert(e, Vel(3.0, 3.0)));
    assert_eq!(world.get::<Pos>(e), Some(&Pos(1.0, 1.0)));
    assert_eq!(world.get::<Vel>(e), Some(&Vel(3.0, 3.0)));
    assert_eq!(world.get::<Pos>(other), Some(&Pos(2.0, 2.0)));

    // Replacing keeps the archetype.
    let archetypes = world.archetype_count();
    assert!(world.insert(e, Vel(4.0, 4.0)));
    assert_eq!(world.archetype_count(), archetypes);
    assert_eq!(world.get::<Vel>(e), Some(&Vel(4.0, 4.0)));

    assert_eq!(world.remove::<Pos>(e), Some(Pos(1.0, 1.0)));
    assert_eq!(world.remove::<Pos>(e), None);
    assert_eq!(world.get::<Vel>(e), Some(&Vel(4.0, 4.0)));
    assert!(!world.has::<Pos>(e));

    world.despawn(e);
    assert!(!world.insert(e, Pos(0.0, 0.0)));
    assert_eq!(world.remove::<Vel>(e), None);
}

#[test]
fn components_are_dropped_exactly_once() {
    let live = Arc::new(AtomicUsize::new(0));
    {
        let mut world = World::new();
        let mut es = Vec::new();
        for i in 0..50 {
            es.push(world.spawn((Tracked::new(&live), Name(format!("n{i}")))));
        }
        assert_eq!(live.load(Ordering::SeqCst), 50);
        for e in es.iter().step_by(5) {
            world.despawn(*e);
        }
        assert_eq!(live.load(Ordering::SeqCst), 40);
        // Replace: old value dropped.
        world.insert(es[1], Tracked::new(&live));
        assert_eq!(live.load(Ordering::SeqCst), 40);
        // Move to another archetype and back; nothing dropped or duplicated.
        world.insert(es[2], Pos(0.0, 0.0));
        world.remove::<Name>(es[3]);
        assert_eq!(live.load(Ordering::SeqCst), 40);
        // Removed value is handed back.
        let t = world.remove::<Tracked>(es[4]).unwrap();
        assert_eq!(live.load(Ordering::SeqCst), 40);
        drop(t);
        assert_eq!(live.load(Ordering::SeqCst), 39);
        // Dead entity: the component is dropped, not stored.
        world.insert(es[0], Tracked::new(&live));
        assert_eq!(live.load(Ordering::SeqCst), 39);
        // Name strings must still be intact after all the shifting.
        assert_eq!(world.get::<Name>(es[49]), Some(&Name("n49".into())));
    }
    assert_eq!(
        live.load(Ordering::SeqCst),
        0,
        "world drop releases everything"
    );
}

#[test]
fn panicking_destructor_leaves_the_world_consistent() {
    struct Bomb;
    impl Drop for Bomb {
        fn drop(&mut self) {
            if !std::thread::panicking() {
                panic!("boom");
            }
        }
    }
    let mut world = World::new();
    let a = world.spawn((Pos(1.0, 0.0), Name("a".into())));
    let b = world.spawn((Bomb, Pos(2.0, 0.0), Name("b".into())));
    let c = world.spawn((Bomb, Pos(3.0, 0.0), Name("c".into())));
    let r = panic::catch_unwind(AssertUnwindSafe(|| world.despawn(b)));
    assert!(r.is_err());
    assert!(!world.is_alive(b));
    assert_eq!(world.get::<Pos>(c), Some(&Pos(3.0, 0.0)));
    assert_eq!(world.get::<Name>(c), Some(&Name("c".into())));
    assert_eq!(world.get::<Name>(a), Some(&Name("a".into())));
    assert_eq!(world.query::<&Pos>().count(), 2);
    std::mem::forget(world.remove::<Bomb>(c));
}

#[test]
#[should_panic(expected = "twice")]
fn duplicate_bundle_component_panics() {
    let mut world = World::new();
    world.spawn((Pos(0.0, 0.0), Pos(1.0, 1.0)));
}

#[test]
fn iteration_follows_spawn_order_and_archetype_creation_order() {
    let mut world = World::new();
    let mut moving = Vec::new();
    let mut still = Vec::new();
    for i in 0..10u32 {
        if i.is_multiple_of(3) {
            still.push(world.spawn((Pos(i as f32, 0.0),)));
        } else {
            moving.push(world.spawn((Pos(i as f32, 0.0), Vel(1.0, 0.0))));
        }
    }
    // Archetype (Pos) was created first, then (Pos, Vel).
    let order: Vec<Entity> = world.query::<Entity>().with::<Pos>().iter().collect();
    let expected: Vec<Entity> = still.iter().chain(&moving).copied().collect();
    assert_eq!(order, expected);

    // Despawning keeps the order of the others.
    world.despawn(moving[2]);
    world.despawn(still[0]);
    let order: Vec<Entity> = world.query::<Entity>().iter().collect();
    let expected: Vec<Entity> = still[1..]
        .iter()
        .chain(&moving[..2])
        .chain(&moving[3..])
        .copied()
        .collect();
    assert_eq!(order, expected);

    // An entity moved by insert goes to the end of its new archetype.
    world.insert(still[1], Vel(0.0, 0.0));
    let order: Vec<Entity> = world
        .query::<(Entity, &Vel)>()
        .iter()
        .map(|(e, _)| e)
        .collect();
    let mut expected: Vec<Entity> = moving[..2].iter().chain(&moving[3..]).copied().collect();
    expected.push(still[1]);
    assert_eq!(order, expected);
    // And every remaining entity still finds its own data.
    for (e, p) in world.query::<(Entity, &Pos)>().iter() {
        let i = p.0 as usize;
        assert_eq!(
            e,
            if i.is_multiple_of(3) {
                still[i / 3]
            } else {
                moving[i - i / 3 - 1]
            }
        );
    }
}

#[test]
fn commands_apply_in_recording_order() {
    let mut world = World::new();
    let a = world.spawn((Pos(0.0, 0.0),));
    let b = world.spawn((Pos(1.0, 0.0),));
    let mut cmds = Commands::new();
    cmds.insert(a, Vel(1.0, 1.0));
    cmds.despawn(b);
    cmds.insert(b, Vel(2.0, 2.0)); // b is dead by then: no-op
    cmds.spawn((Name("new".into()),));
    cmds.remove::<Pos>(a);
    cmds.add(|w| {
        w.spawn((Tag,));
    });
    assert_eq!(cmds.len(), 6);
    cmds.apply(&mut world);
    assert!(cmds.is_empty());
    assert!(!world.is_alive(b));
    assert_eq!(world.get::<Vel>(a), Some(&Vel(1.0, 1.0)));
    assert!(!world.has::<Pos>(a));
    assert_eq!(world.query::<&Name>().count(), 1);
    assert_eq!(world.query::<&Tag>().count(), 1);
    // The spawn reused b's slot (LIFO free list), deterministically.
    let named: Vec<Entity> = world.query::<Entity>().with::<Name>().iter().collect();
    assert_eq!(named[0].index(), b.index());
}
