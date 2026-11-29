//! Razão de RPM entre dois blocos vizinhos.
//!
//! O desenho segue `RotationPropagator.getRotationSpeedModifier`
//! (`mc1.21.1-6.0.10`, linhas 44–119) e o modificador da caixa de engrenagens
//! em `getAxisModifier` (linhas 157–169).

use crate::block::{Block, Kind};
use crate::geom::{Axis, Dir, Pos};

/// RPM no destino dividido pelo RPM na origem. `None` se não há ligação.
#[must_use]
pub fn rotation_speed_modifier(
    from: &Block,
    from_pos: Pos,
    from_entry: Option<Dir>,
    to: &Block,
    to_pos: Pos,
    to_entry: Option<Dir>,
) -> Option<f32> {
    let ratio = modifier(from, from_pos, from_entry, to, to_pos, to_entry);
    if ratio == 0.0 {
        None
    } else {
        Some(ratio)
    }
}

fn modifier(
    from: &Block,
    from_pos: Pos,
    from_entry: Option<Dir>,
    to: &Block,
    to_pos: Pos,
    to_entry: Option<Dir>,
) -> f32 {
    if !from.kind.kinetic() || !to.kind.kinetic() {
        return 0.0;
    }
    let diff = (
        to_pos.x - from_pos.x,
        to_pos.y - from_pos.y,
        to_pos.z - from_pos.z,
    );
    let nonzero = [diff.0, diff.1, diff.2]
        .into_iter()
        .filter(|part| *part != 0)
        .count();
    let aligned = nonzero == 1;
    let direction =
        Dir::from_delta(diff.0.signum(), diff.1.signum(), diff.2.signum()).filter(|_| aligned);

    let connected_by_axis =
        direction.is_some_and(|dir| from.shaft_towards(dir) && to.shaft_towards(dir.opposite()));
    let connected_by_gears = from.kind == Kind::Cog && to.kind == Kind::Cog;

    // Eixo com eixo: linhas 75–80. A caixa aplica o modificador das metades.
    if connected_by_axis {
        let dir = direction.expect("eixo alinhado tem uma direção");
        let mut axis_to = axis_modifier(to, dir.opposite(), to_entry);
        if axis_to != 0.0 {
            axis_to = 1.0 / axis_to;
        }
        return axis_modifier(from, dir, from_entry) * axis_to;
    }

    // Engrenagem grande com engrenagem grande: linhas 89–97.
    if is_large_to_large(from, to, diff) {
        let source = from.rotation_axis().choose(diff.0, diff.1, diff.2);
        let target = to.rotation_axis().choose(diff.0, diff.1, diff.2);
        return if (source > 0) ^ (target > 0) {
            -1.0
        } else {
            1.0
        };
    }

    // Grande para pequena: linhas 99–105. A razão é −2 ou −0,5 e o sinal inverte.
    if from.kind == Kind::LargeCog && to.kind == Kind::Cog && is_large_to_small(from, to, diff) {
        return -2.0;
    }
    if to.kind == Kind::LargeCog
        && from.kind == Kind::Cog
        && is_large_to_small(to, from, (-diff.0, -diff.1, -diff.2))
    {
        return -0.5;
    }

    // Duas engrenagens pequenas lado a lado: linhas 107–116.
    if connected_by_gears {
        let manhattan = diff.0.abs() + diff.1.abs() + diff.2.abs();
        if manhattan != 1 {
            return 0.0;
        }
        let Some(dir) = direction else {
            return 0.0;
        };
        if dir.axis() == from.rotation_axis() {
            return 0.0;
        }
        if from.rotation_axis() == to.rotation_axis() {
            return -1.0;
        }
    }

    0.0
}

/// `getAxisModifier` para a caixa. Sem fonte conhecida, o Create devolve 1
/// (linhas 157–159): a caixa ainda não sabe de que face veio a rotação.
fn axis_modifier(block: &Block, direction: Dir, entry: Option<Dir>) -> f32 {
    if block.kind != Kind::Gearbox {
        return 1.0;
    }
    let Some(source) = entry else {
        return 1.0;
    };
    if direction.axis() == source.axis() {
        if direction == source {
            1.0
        } else {
            -1.0
        }
    } else if direction.positive() == source.positive() {
        -1.0
    } else {
        1.0
    }
}

fn is_large_to_large(from: &Block, to: &Block, diff: (i32, i32, i32)) -> bool {
    if from.kind != Kind::LargeCog || to.kind != Kind::LargeCog {
        return false;
    }
    let from_axis = from.rotation_axis();
    let to_axis = to.rotation_axis();
    if from_axis == to_axis {
        return false;
    }
    for axis in Axis::ALL {
        let axis_diff = axis.choose(diff.0, diff.1, diff.2);
        if axis == from_axis || axis == to_axis {
            if axis_diff == 0 {
                return false;
            }
        } else if axis_diff != 0 {
            return false;
        }
    }
    true
}

/// `isLargeToSmallCog`, linhas 172–184: mesmo eixo, deslocamento zero nesse eixo
/// e 1 nos outros dois (a diagonal do plano da engrenagem).
fn is_large_to_small(large: &Block, small: &Block, diff: (i32, i32, i32)) -> bool {
    let axis = large.rotation_axis();
    if axis != small.rotation_axis() {
        return false;
    }
    if axis.choose(diff.0, diff.1, diff.2) != 0 {
        return false;
    }
    for other in Axis::ALL {
        if other == axis {
            continue;
        }
        if other.choose(diff.0, diff.1, diff.2).abs() != 1 {
            return false;
        }
    }
    true
}

/// Casas que o Create inspeciona a partir de um bloco.
///
/// As seis faces vêm de `getPotentialNeighbourLocations`. A engrenagem grande
/// soma todo deslocamento com `distSqr == 2` (`SimpleKineticBlockEntity`, linhas
/// 25–34). A pequena soma só a diagonal do plano (`KineticBlockEntity`, linhas
/// 558–571, com `canPropagateDiagonally` verdadeiro para engrenagem pequena).
#[must_use]
pub fn neighbor_offsets(kind: Kind, axis: Axis) -> Vec<(i32, i32, i32)> {
    let mut offsets = vec![
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    let mut diagonals = Vec::new();
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if x * x + y * y + z * z == 2 {
                    diagonals.push((x, y, z));
                }
            }
        }
    }
    match kind {
        Kind::LargeCog => offsets.extend(diagonals),
        Kind::Cog => {
            for (x, y, z) in diagonals {
                if axis.choose(x, y, z) == 0 {
                    offsets.push((x, y, z));
                }
            }
        }
        _ => {}
    }
    offsets
}
