//! Regras cinéticas do Create Lite.
//!
//! Este crate não fala com o Horizon nem com o Minecraft. Ele reproduz, em Rust,
//! o comportamento do Create Java `mc1.21.1-6.0.10` (MIT) para eixo, engrenagem,
//! caixa de engrenagens, manivela, roda d'água, prensa e depósito. Os números e
//! os pontos do código Java estão citados nos testes de paridade.

#![forbid(unsafe_code)]

mod block;
mod geom;
mod link;
mod network;
mod press;
mod recipes;
mod world;

pub use block::{Block, Kind, Stack};
pub use geom::{Axis, Dir, Pos};
pub use link::{neighbor_offsets, rotation_speed_modifier};
pub use network::{Fault, Limits, NetworkState, NodeState, Solution};
pub use press::{running_tick_speed, PRESS_CYCLE};
pub use recipes::{Recipe, RecipeBook};
pub use world::World;

/// RPM da manivela enquanto está em uso.
///
/// Create: `HandCrankBlock.getRotationSpeed`, `mc1.21.1-6.0.10`, linha 55.
pub const HAND_CRANK_RPM: f32 = 32.0;

/// SU por RPM da manivela.
///
/// Create: `AllBlocks.HAND_CRANK` → `CStress.setCapacity(8.0)`, linha 649.
pub const HAND_CRANK_CAPACITY: f32 = 8.0;

/// Ticks em que a manivela permanece gerando depois de um giro.
///
/// Create: `HandCrankBlockEntity.turn` atribui `inUse = 10`, linha 45.
pub const HAND_CRANK_USE_TICKS: u8 = 10;

/// RPM da roda d'água pequena com `|flowScore| >= 1`.
///
/// Create: `WaterWheelBlockEntity.getGeneratedSpeed` faz `clamp(flowScore,-1,1) * 8 / getSize()`
/// e `getSize` da roda pequena é 1 (linhas 224–226 e 81–83). O registro também anuncia
/// `setGeneratorSpeed(8)` em `AllBlocks.WATER_WHEEL`, linha 581.
pub const WATER_WHEEL_RPM: f32 = 8.0;

/// SU por RPM da roda d'água pequena.
///
/// Create: `AllBlocks.WATER_WHEEL` → `CStress.setCapacity(32)`, linha 580.
pub const WATER_WHEEL_CAPACITY: f32 = 32.0;

/// SU por RPM da prensa mecânica.
///
/// Create: `AllBlocks.MECHANICAL_PRESS` → `CStress.setImpact(8.0)`, linha 717.
pub const PRESS_IMPACT: f32 = 8.0;

/// RPM máximo de uma rede, acima do qual o Create quebra o bloco.
///
/// Create: `CKinetics.maxRotationSpeed`, valor inicial 256, linha 14.
/// A comparação é estrita em `RotationPropagator`, linhas 235–236.
pub const MAX_RPM: f32 = 256.0;

/// `KineticBlockEntity.convertToDirection`: eixo positivo mantém o sinal.
///
/// Create, linhas 508–509.
#[must_use]
pub fn convert_to_direction(axis_speed: f32, facing: Dir) -> f32 {
    if facing.positive() {
        axis_speed
    } else {
        -axis_speed
    }
}
