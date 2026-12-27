//! The hands that play by themselves: random keys and presses, a random seat, one that fights.

/// xorshift64*, 0…1.
pub(super) fn random(state: &mut u64) -> f64 {
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
}

/// Never quit, nor the window's mode (it would take the screen), in any of the languages.
pub(super) fn monkey_may_press(label: &str) -> bool {
    let label = label.to_lowercase();
    ![
        "quit",
        "quitter",
        "salir",
        "fullscreen",
        "windowed",
        "plein écran",
        "fenêtr",
        "pantalla",
        "ventana",
        "beenden",
        "vollbild",
        "fenster",
        "esci",
        "schermo intero",
        "finestra",
    ]
    .iter()
    .any(|no| label.contains(no))
}
