//! Ciclo da prensa.
//!
//! Create: `PressingBehaviour.CYCLE` é 240 (linha 33) e cada tick anda
//! `(int) Mth.lerp(clamp(|rpm| / 512, 0, 1), 1, 60)` (linhas 241–246).
//! O item é prensado quando `runningTicks == CYCLE / 2` (linha 171) e o ciclo
//! termina quando passa de `CYCLE` (linha 188). Ao cruzar a metade, o servidor
//! trava o contador em `CYCLE / 2` (linhas 199–200) e a aplicação fica para o
//! tick seguinte.

use crate::MAX_RPM;

pub const PRESS_CYCLE: i32 = 240;

/// Avanço do contador num tick, em ticks de animação.
#[must_use]
pub fn running_tick_speed(rpm: f32) -> i32 {
    if rpm == 0.0 {
        return 0;
    }
    let along = (rpm.abs() / (MAX_RPM * 2.0)).clamp(0.0, 1.0);
    let lerped = 1.0 + along * 59.0;
    trunc_toward_zero(lerped)
}

fn trunc_toward_zero(value: f32) -> i32 {
    value as i32
}

/// Estado do ciclo depois de um tick de jogo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressStep {
    pub running: bool,
    pub ticks: i32,
    /// Este tick aplica a receita (a cabeça chegou na metade).
    pub apply: bool,
    /// Este tick passou do fim e a prensa parou.
    pub finished: bool,
}

#[must_use]
pub fn step_press(running: bool, ticks: i32, rpm: f32) -> PressStep {
    if !running {
        return PressStep {
            running: false,
            ticks: 0,
            apply: false,
            finished: false,
        };
    }
    let apply = ticks == PRESS_CYCLE / 2 && rpm != 0.0;
    if ticks > PRESS_CYCLE {
        return PressStep {
            running: false,
            ticks: 0,
            apply: false,
            finished: true,
        };
    }
    let prev = ticks;
    let mut next = ticks + running_tick_speed(rpm);
    if prev < PRESS_CYCLE / 2 && next >= PRESS_CYCLE / 2 {
        next = PRESS_CYCLE / 2;
    }
    PressStep {
        running: true,
        ticks: next,
        apply,
        finished: false,
    }
}
