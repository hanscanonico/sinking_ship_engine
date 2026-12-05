//! Typed queries: matching, Option, filters, and the aliasing rules.

use std::panic::{self, AssertUnwindSafe};

use shoal_ecs::{Entity, World};
use shoal_jobs::JobPool;

#[derive(Debug, Clone, Copy, PartialEq)]
struct A(u32);
#[derive(Debug, Clone, Copy, PartialEq)]
struct B(u32);
#[derive(Debug, Clone, Copy, PartialEq)]
struct C(u32);

fn world() -> World {
    let mut w = World::new();
    w.spawn((A(0),));
    w.spawn((A(1), B(10)));
    w.spawn((A(2), B(20), C(200)));
    w.spawn((B(30), C(300)));
    w.spawn((A(4), C(400)));
    w
}

#[test]
fn queries_match_required_components() {
    let mut w = world();
    let ab: Vec<(u32, u32)> = w
        .query::<(&A, &B)>()
        .iter()
        .map(|(a, b)| (a.0, b.0))
        .collect();
    assert_eq!(ab, [(1, 10), (2, 20)]);
    assert_eq!(w.query::<&C>().count(), 3);
    assert_eq!(w.query::<()>().count(), 5);
}

#[test]
fn optional_components() {
    let mut w = world();
    let v: Vec<(u32, Option<u32>)> = w
        .query::<(&A, Option<&C>)>()
        .iter()
        .map(|(a, c)| (a.0, c.map(|c| c.0)))
        .collect();
    assert_eq!(v, [(0, None), (1, None), (2, Some(200)), (4, Some(400))]);
    w.query::<(&A, Option<&mut B>)>().for_each(|_, (a, b)| {
        if let Some(b) = b {
            b.0 += a.0;
        }
    });
    let bs: Vec<u32> = w.query::<&B>().iter().map(|b| b.0).collect();
    assert_eq!(bs, [11, 22, 30]);
}

#[test]
fn with_and_without_filters() {
    let mut w = world();
    let v: Vec<u32> = w.query::<&A>().with::<C>().iter().map(|a| a.0).collect();
    assert_eq!(v, [2, 4]);
    let v: Vec<u32> = w.query::<&A>().without::<B>().iter().map(|a| a.0).collect();
    assert_eq!(v, [0, 4]);
    let v: Vec<u32> = w
        .query::<&A>()
        .with::<B>()
        .without::<C>()
        .iter()
        .map(|a| a.0)
        .collect();
    assert_eq!(v, [1]);
    // Unknown types: `with` matches nothing, `without` everything.
    struct Never;
    assert_eq!(w.query::<&A>().with::<Never>().count(), 0);
    assert_eq!(w.query::<&A>().without::<Never>().count(), 4);
    assert_eq!(w.query::<&Never>().count(), 0);
    assert_eq!(w.query::<Option<&Never>>().count(), 5);
}

#[test]
fn mutation_through_queries() {
    let mut w = world();
    for (a, b) in w.query::<(&mut A, &B)>().iter() {
        a.0 += b.0;
    }
    let v: Vec<u32> = w.query::<&A>().iter().map(|a| a.0).collect();
    assert_eq!(v, [0, 11, 22, 4]);
}

#[test]
fn read_only_queries_coexist() {
    let w = world();
    let mut q1 = w.query_ref::<(Entity, &A)>();
    let mut q2 = w.query_ref::<&B>();
    let total: u32 = q1
        .iter()
        .map(|(e, a)| a.0 + w.get::<B>(e).map_or(0, |b| b.0))
        .sum();
    assert_eq!(total, 7 + 30);
    assert_eq!(q2.iter().len(), 3);
}

fn panics(f: impl FnOnce()) -> String {
    let payload = panic::catch_unwind(AssertUnwindSafe(f)).expect_err("expected a panic");
    match payload.downcast::<String>() {
        Ok(s) => *s,
        Err(p) => p
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .unwrap_or_default(),
    }
}

#[test]
fn aliasing_access_panics_at_query_creation() {
    let mut w = world();
    let msg = panics(|| {
        w.query::<(&A, &mut A)>();
    });
    assert!(msg.contains("more than once"), "{msg}");
    assert!(msg.contains("A"), "{msg}");
    panics(|| {
        w.query::<(&mut A, &A)>();
    });
    panics(|| {
        w.query::<(&mut B, &mut B)>();
    });
    panics(|| {
        w.query::<(Option<&mut A>, &A)>();
    });
    panics(|| {
        w.query::<(&mut A, Option<&A>)>();
    });
    panics(|| {
        w.query::<(Entity, (&B, (&C, &mut B)))>();
    });
    // Aliasing is rejected even when the type was never registered.
    struct Unknown;
    panics(|| {
        w.query::<(&Unknown, &mut Unknown)>();
    });
}

#[test]
fn shared_duplicate_access_is_allowed() {
    let mut w = world();
    let v: Vec<(u32, u32)> = w
        .query::<(&A, &A)>()
        .iter()
        .map(|(x, y)| (x.0, y.0))
        .collect();
    assert_eq!(v.len(), 4);
    assert!(v.iter().all(|(x, y)| x == y));
    assert_eq!(w.query::<(&A, Option<&A>, &mut B)>().count(), 2);
}

#[test]
fn par_for_each_visits_every_entity_once() {
    let pool = JobPool::new(6);
    let mut w = World::new();
    for i in 0..10_000u32 {
        match i % 3 {
            0 => w.spawn((A(i),)),
            1 => w.spawn((A(i), B(0))),
            _ => w.spawn((A(i), C(0))),
        };
    }
    for grain in [0, 1, 7, 100, 100_000] {
        w.query::<&mut A>()
            .par_for_each(&pool, grain, |_, a| a.0 += 1);
    }
    let v: Vec<u32> = w.query::<&A>().iter().map(|a| a.0).collect();
    let mut expected: Vec<u32> = (0..10_000u32)
        .filter(|i| i.is_multiple_of(3))
        .map(|i| i + 5)
        .collect();
    expected.extend((0..10_000).filter(|i| i % 3 == 1).map(|i| i + 5));
    expected.extend((0..10_000).filter(|i| i % 3 == 2).map(|i| i + 5));
    assert_eq!(v, expected);
}

#[test]
fn par_for_each_panic_propagates() {
    let pool = JobPool::new(4);
    let mut w = world();
    let msg = panics(|| {
        w.query::<(Entity, &A)>()
            .par_for_each(&pool, 1, |_, (_, a)| assert!(a.0 != 2, "bad A"));
    });
    assert_eq!(msg, "bad A");
    // Still usable.
    assert_eq!(w.query::<&A>().count(), 4);
}

#[test]
fn parallel_reads_of_other_entities() {
    // Bots read other entities through `get` while iterating in parallel.
    let pool = JobPool::new(4);
    let mut w = World::new();
    let first = w.spawn((A(7),));
    for i in 0..100 {
        w.spawn((A(i), B(0)));
    }
    let w = &w;
    let sum = std::sync::atomic::AtomicU32::new(0);
    w.query_ref::<(&A, &B)>()
        .par_for_each(&pool, 8, |_, (a, _)| {
            let target = w.get::<A>(first).unwrap();
            sum.fetch_add(a.0 * target.0, std::sync::atomic::Ordering::Relaxed);
        });
    assert_eq!(sum.into_inner(), 7 * 4950);
}
