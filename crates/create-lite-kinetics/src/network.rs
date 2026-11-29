//! Propagação de RPM, conflito, limite e stress.
//!
//! O stress segue `KineticNetwork`: capacidade é Σ capacidade×|RPM gerado|
//! (`getActualCapacityOf`, linhas 165–167 e 173–175) e uso é Σ impacto×|RPM
//! teórico| (`getActualStressOf`, linhas 169–171). A rede sobrecarrega quando
//! capacidade < uso (`KineticBlockEntity.updateFromNetwork`, linha 160). Com
//! sobrecarga, `getSpeed` devolve 0 (linhas 289–292).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::block::Block;
use crate::geom::{Dir, Pos};
use crate::link::{neighbor_offsets, rotation_speed_modifier};
use crate::MAX_RPM;

#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    pub max_rpm: f32,
}

impl Default for Limits {
    fn default() -> Self {
        Self { max_rpm: MAX_RPM }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    None,
    /// Sinais opostos, ou um ciclo que aumentaria o RPM.
    ///
    /// Create: `RotationPropagator`, linhas 232–248, destrói o bloco
    /// (`world.destroyBlock`) quando os sinais não batem. Aqui a rede inteira
    /// para, que é o efeito de jogo: nada continua girando no conflito.
    Conflict {
        at: Pos,
    },
    /// `|rpm|` passaria de `maxRotationSpeed`.
    ///
    /// Create: linhas 235–243, também destrói o bloco.
    TooFast {
        at: Pos,
        rpm: f32,
    },
}

impl Fault {
    #[must_use]
    pub fn is_none(self) -> bool {
        matches!(self, Self::None)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NodeState {
    pub theoretical_rpm: f32,
    pub effective_rpm: f32,
    pub network: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NetworkState {
    pub members: Vec<Pos>,
    pub capacity: f32,
    pub usage: f32,
    pub overstressed: bool,
    pub fault: Fault,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Solution {
    pub nodes: BTreeMap<Pos, NodeState>,
    pub networks: Vec<NetworkState>,
}

impl Solution {
    #[must_use]
    pub fn node(&self, pos: Pos) -> Option<&NodeState> {
        self.nodes.get(&pos)
    }

    #[must_use]
    pub fn effective_rpm(&self, pos: Pos) -> f32 {
        self.node(pos).map(|node| node.effective_rpm).unwrap_or(0.0)
    }

    #[must_use]
    pub fn theoretical_rpm(&self, pos: Pos) -> f32 {
        self.node(pos)
            .map(|node| node.theoretical_rpm)
            .unwrap_or(0.0)
    }
}

#[must_use]
pub fn solve(blocks: &BTreeMap<Pos, Block>, limits: &Limits) -> Solution {
    let kinetic: Vec<Pos> = blocks
        .iter()
        .filter(|(_, block)| block.kind.kinetic())
        .map(|(pos, _)| *pos)
        .collect();
    let mut seen = BTreeSet::new();
    let mut nodes = BTreeMap::new();
    let mut networks = Vec::new();

    for start in kinetic {
        if !seen.insert(start) {
            continue;
        }
        let mut members = Vec::new();
        let mut queue = VecDeque::from([start]);
        while let Some(pos) = queue.pop_front() {
            members.push(pos);
            for next in component_neighbors(blocks, pos) {
                if seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        members.sort();
        let network_index = networks.len();
        let network = propagate(&members, blocks, limits);
        let broken = !network.fault.is_none();
        let stopped = broken || network.overstressed;
        for pos in &network.members {
            let theoretical = if broken {
                0.0
            } else {
                network.speed.get(pos).copied().unwrap_or(0.0)
            };
            nodes.insert(
                *pos,
                NodeState {
                    theoretical_rpm: theoretical,
                    effective_rpm: if stopped { 0.0 } else { theoretical },
                    network: network_index,
                },
            );
        }
        networks.push(NetworkState {
            members: network.members,
            capacity: if broken { 0.0 } else { network.capacity },
            usage: if broken { 0.0 } else { network.usage },
            overstressed: !broken && network.overstressed,
            fault: network.fault,
        });
    }

    Solution { nodes, networks }
}

fn component_neighbors(blocks: &BTreeMap<Pos, Block>, pos: Pos) -> Vec<Pos> {
    let Some(block) = blocks.get(&pos) else {
        return Vec::new();
    };
    neighbor_offsets(block.kind, block.rotation_axis())
        .into_iter()
        .filter_map(|(dx, dy, dz)| {
            let next = pos.translate(dx, dy, dz);
            let other = blocks.get(&next)?;
            let forward = rotation_speed_modifier(block, pos, None, other, next, None).is_some();
            let back = rotation_speed_modifier(other, next, None, block, pos, None).is_some();
            (forward || back).then_some(next)
        })
        .collect()
}

struct Propagated {
    members: Vec<Pos>,
    speed: BTreeMap<Pos, f32>,
    capacity: f32,
    usage: f32,
    overstressed: bool,
    fault: Fault,
}

fn propagate(members: &[Pos], blocks: &BTreeMap<Pos, Block>, limits: &Limits) -> Propagated {
    let mut generators: Vec<Pos> = members
        .iter()
        .copied()
        .filter(|pos| blocks[pos].is_source())
        .collect();
    generators.sort_by(|left, right| {
        let left_speed = blocks[left].generated_speed().abs();
        let right_speed = blocks[right].generated_speed().abs();
        right_speed
            .total_cmp(&left_speed)
            .then_with(|| left.cmp(right))
    });

    if generators.is_empty() {
        return idle(members);
    }

    let root = generators[0];
    let root_speed = blocks[&root].generated_speed();
    if root_speed.abs() > limits.max_rpm {
        return failed(
            members,
            Fault::TooFast {
                at: root,
                rpm: root_speed,
            },
        );
    }

    let mut speed = BTreeMap::from([(root, root_speed)]);
    let mut entry: BTreeMap<Pos, Option<Dir>> = BTreeMap::from([(root, None)]);
    let mut queue = VecDeque::from([root]);

    while let Some(current) = queue.pop_front() {
        let current_block = &blocks[&current];
        let current_speed = speed[&current];
        let current_entry = entry[&current];
        for (dx, dy, dz) in neighbor_offsets(current_block.kind, current_block.rotation_axis()) {
            let next = current.translate(dx, dy, dz);
            if !members.contains(&next) {
                continue;
            }
            let other = &blocks[&next];
            let next_entry = entry.get(&next).copied().flatten();
            let Some(ratio) = rotation_speed_modifier(
                current_block,
                current,
                current_entry,
                other,
                next,
                next_entry,
            ) else {
                continue;
            };
            let new_speed = current_speed * ratio;
            if new_speed.abs() > limits.max_rpm {
                return failed(
                    members,
                    Fault::TooFast {
                        at: next,
                        rpm: new_speed,
                    },
                );
            }
            let incoming = Dir::from_delta(-dx, -dy, -dz);
            if let Some(&existing) = speed.get(&next) {
                if signs_conflict(new_speed, existing)
                    || signs_conflict(new_speed, other.generated_speed())
                {
                    return failed(members, Fault::Conflict { at: next });
                }
                let epsilon = existing.abs() / 256.0 / 256.0;
                if new_speed.abs() > existing.abs() + epsilon {
                    return failed(members, Fault::Conflict { at: current });
                }
            } else {
                if signs_conflict(new_speed, other.generated_speed()) {
                    return failed(members, Fault::Conflict { at: next });
                }
                speed.insert(next, new_speed);
                entry.insert(next, incoming);
                queue.push_back(next);
            }
        }
    }

    for pos in members {
        speed.entry(*pos).or_insert(0.0);
    }

    let mut capacity = 0.0;
    let mut usage = 0.0;
    for pos in members {
        let block = &blocks[pos];
        let generated = block.generated_speed();
        if generated != 0.0 {
            capacity += block.kind.capacity_per_rpm() * generated.abs();
        }
        let theoretical = speed[pos];
        usage += block.kind.impact_per_rpm() * theoretical.abs();
    }
    let overstressed = capacity < usage;
    Propagated {
        members: members.to_vec(),
        speed,
        capacity,
        usage,
        overstressed,
        fault: Fault::None,
    }
}

fn signs_conflict(left: f32, right: f32) -> bool {
    left != 0.0 && right != 0.0 && left.signum() != right.signum()
}

fn idle(members: &[Pos]) -> Propagated {
    Propagated {
        members: members.to_vec(),
        speed: members.iter().map(|pos| (*pos, 0.0)).collect(),
        capacity: 0.0,
        usage: 0.0,
        overstressed: false,
        fault: Fault::None,
    }
}

fn failed(members: &[Pos], fault: Fault) -> Propagated {
    Propagated {
        members: members.to_vec(),
        speed: BTreeMap::new(),
        capacity: 0.0,
        usage: 0.0,
        overstressed: false,
        fault,
    }
}
