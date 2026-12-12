//! WebSocketTransportTests.RoomsAreServedOverTheSocket: `RoomServer`'s rooms over a real socket
//! on this machine's loopback, as a server process serves them: a client is welcomed and makes a
//! room another joins. The socket's own tests are `shoal_net`'s.

use crate::room_fixtures::{default_rules, net, LETTERS_SEED, SEED};
use net::shared_source::held;
use net::{ClientState, RoomClient, RoomServer, SeededDraws, ServerRules, Transport};
use shoal_net::{Limits, WebSocketTransport};
use sim::sim_rng::SimRng;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a step of the exchange may take over the socket before the test fails.
const PATIENCE: Duration = Duration::from_secs(5);

type Socket = Arc<Mutex<WebSocketTransport>>;

fn rules() -> ServerRules {
    ServerRules::load_default(&crate::common::data_root()).unwrap()
}

struct Served {
    ends: Vec<Socket>,
    server: RoomServer,
    host: RoomClient,
    guest: RoomClient,
}

impl Served {
    fn beat(&mut self) {
        for end in &self.ends {
            held(end).poll();
        }

        self.host.poll();
        self.guest.poll();
        self.server.step();
        self.host.poll();
        self.guest.poll();
    }

    /// Beats until a test holds, or `PATIENCE` is out: whether it held.
    fn beats(&mut self, test: impl Fn(&Served) -> bool) -> bool {
        let started = Instant::now();
        while started.elapsed() < PATIENCE {
            self.beat();
            if test(self) {
                return true;
            }

            std::thread::sleep(Duration::from_millis(2));
        }

        false
    }
}

fn client_of(server_end: &Socket, name: &str) -> (Socket, RoomClient) {
    let mut client = WebSocketTransport::new();
    let url = format!("ws://127.0.0.1:{}/ws", held(server_end).port());
    client.dial(&url, Limits::default()).expect("a dial");
    let end = Arc::new(Mutex::new(client));
    let wire: Arc<Mutex<dyn Transport + Send>> = end.clone();
    let rules = Arc::new(default_rules());
    (
        end,
        RoomClient::new(wire, rules, net(), name).expect("a client of readable data"),
    )
}

#[test]
fn rooms_are_served_over_the_socket() {
    let rules = rules();
    let mut listening = WebSocketTransport::new();
    listening
        .listen(0, "127.0.0.1", rules.limits())
        .expect("a port");
    assert!(listening.port() > 0, "the system gave a port");
    let server_end = Arc::new(Mutex::new(listening));
    let wire: Arc<Mutex<dyn Transport + Send>> = server_end.clone();
    let server = RoomServer::new(
        wire,
        rules,
        net(),
        Arc::new(default_rules()),
        Box::new(SeededDraws::new(SimRng::new(SEED))),
        Box::new(SeededDraws::new(SimRng::new(LETTERS_SEED))),
        None,
    )
    .expect("a server of readable data");
    let (host_end, host) = client_of(&server_end, "Host");
    let (guest_end, guest) = client_of(&server_end, "Guest");
    let mut served = Served {
        ends: vec![server_end, host_end, guest_end],
        server,
        host,
        guest,
    };
    let welcomed = served.beats(|served| {
        served.host.state == ClientState::Lobby && served.guest.state == ClientState::Lobby
    });
    assert!(welcomed, "both welcomed");
    served.host.create_room();
    assert!(
        served.beats(|served| served.host.state == ClientState::Room),
        "the room made"
    );
    let code = served.host.roster.as_ref().unwrap().code.clone();
    served.guest.join_room(&code);
    let joined = served.beats(|served| {
        served.guest.state == ClientState::Room
            && served.server.room_of(&code).unwrap().members.len() == 2
    });
    assert!(joined, "the guest in the room");
    assert_eq!(served.guest.roster.as_ref().unwrap().code, code);
    assert_eq!(served.server.room_of(&code).unwrap().members.len(), 2);
    for end in &served.ends {
        held(end).shut();
    }
}
