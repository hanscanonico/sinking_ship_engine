//! A browser's end of the wire: its page holds the socket, so any worker may send.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use wasm_bindgen::prelude::*;

use crate::{Limits, Packet, Transport, WireError, SERVER_PEER};

mod js {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(js_namespace = shoal)]
    extern "C" {
        /// What comes of it is told by the `wire_*` below, under the same number.
        pub fn dial(wire: u32, url: &str);
        pub fn send(wire: u32, bytes: &[u8]);
        #[wasm_bindgen(js_name = hangUp)]
        pub fn hang_up(wire: u32);
    }
}

#[derive(Default)]
struct Told {
    opened: bool,
    closed: bool,
    came: Vec<Vec<u8>>,
}

type Shared = Arc<Mutex<Told>>;

struct Wires {
    next: u32,
    open: BTreeMap<u32, Shared>,
}

static WIRES: Mutex<Wires> = Mutex::new(Wires {
    next: 0,
    open: BTreeMap::new(),
});

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn tell(wire: u32, told: impl FnOnce(&mut Told)) {
    let open = lock(&WIRES).open.get(&wire).cloned();
    if let Some(open) = open {
        told(&mut lock(&open));
    }
}

#[wasm_bindgen]
pub fn wire_opened(wire: u32) {
    tell(wire, |told| told.opened = true);
}

#[wasm_bindgen]
pub fn wire_came(wire: u32, bytes: Vec<u8>) {
    tell(wire, |told| told.came.push(bytes));
}

#[wasm_bindgen]
pub fn wire_closed(wire: u32) {
    tell(wire, |told| told.closed = true);
}

struct Dialled {
    wire: u32,
    told: Shared,
    open: bool,
}

/// `dial`, then `poll` every frame, as the desktop's; a browser cannot listen.
#[derive(Default)]
pub struct WebSocketTransport {
    dialled: Option<Dialled>,
    opened: Vec<i32>,
    closed: Vec<i32>,
    inbox: Vec<Packet>,
}

impl WebSocketTransport {
    pub fn new() -> WebSocketTransport {
        WebSocketTransport::default()
    }

    /// A connection that cannot be made is told at a later `poll` as the server closed.
    pub fn dial(&mut self, url: &str, _limits: Limits) -> Result<(), WireError> {
        if !url.starts_with("ws://") && !url.starts_with("wss://") {
            return Err(WireError::NotAWebSocketUrl(url.to_owned()));
        }
        self.shut();
        let told = Shared::default();
        let mut wires = lock(&WIRES);
        wires.next += 1;
        let wire = wires.next;
        wires.open.insert(wire, Arc::clone(&told));
        drop(wires);
        js::dial(wire, url);
        self.dialled = Some(Dialled {
            wire,
            told,
            open: false,
        });
        Ok(())
    }

    /// Takes in what opened, came and closed since, in order.
    pub fn poll(&mut self) {
        let Some(dialled) = &mut self.dialled else {
            return;
        };
        let told = std::mem::take(&mut *lock(&dialled.told));
        if told.opened {
            dialled.open = true;
            self.opened.push(SERVER_PEER);
        }
        let came = told.came.into_iter();
        self.inbox
            .extend(came.map(|bytes| Packet::new(SERVER_PEER, bytes)));
        if told.closed {
            self.shut();
        }
    }

    pub fn pending(&self) -> usize {
        self.inbox.len()
    }

    pub fn shut(&mut self) {
        if let Some(dialled) = self.dialled.take() {
            lock(&WIRES).open.remove(&dialled.wire);
            js::hang_up(dialled.wire);
            self.closed.push(SERVER_PEER);
        }
    }
}

impl Drop for WebSocketTransport {
    fn drop(&mut self) {
        self.shut();
    }
}

impl Transport for WebSocketTransport {
    fn send(&mut self, peer: i32, bytes: &[u8]) {
        if let Some(dialled) = self.dialled.as_ref().filter(|d| d.open) {
            if peer == SERVER_PEER {
                js::send(dialled.wire, bytes);
            }
        }
    }

    fn receive(&mut self) -> Vec<Packet> {
        std::mem::take(&mut self.inbox)
    }

    fn opened(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.opened)
    }

    fn closed(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.closed)
    }

    fn close(&mut self, peer: i32) {
        if peer == SERVER_PEER {
            self.shut();
        }
    }
}
