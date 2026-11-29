//! Blocos que entram na rede ou seguram o item da prensa.

use crate::geom::{Axis, Dir};
use crate::{
    convert_to_direction, HAND_CRANK_CAPACITY, HAND_CRANK_RPM, HAND_CRANK_USE_TICKS, PRESS_IMPACT,
    WATER_WHEEL_CAPACITY, WATER_WHEEL_RPM,
};

/// Peça colocável. O depósito não gira; os outros entram no grafo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Shaft,
    Cog,
    LargeCog,
    Gearbox,
    HandCrank,
    WaterWheel,
    Press,
    Depot,
}

impl Kind {
    #[must_use]
    pub fn kinetic(self) -> bool {
        self != Self::Depot
    }

    /// SU por RPM que uma fonte acrescenta. Zero nos transmissores e na prensa.
    #[must_use]
    pub fn capacity_per_rpm(self) -> f32 {
        match self {
            Self::HandCrank => HAND_CRANK_CAPACITY,
            Self::WaterWheel => WATER_WHEEL_CAPACITY,
            _ => 0.0,
        }
    }

    /// SU por RPM que um consumidor gasta. Eixo e engrenagem não gastam.
    ///
    /// Create: `CStress.setNoImpact()` em `AllBlocks.SHAFT` (linha 373) e nas
    /// engrenagens (linhas 384 e 398).
    #[must_use]
    pub fn impact_per_rpm(self) -> f32 {
        match self {
            Self::Press => PRESS_IMPACT,
            _ => 0.0,
        }
    }
}

/// Uma pilha de item, só com id e quantidade. Sem NBT de item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: String,
    pub count: u32,
}

impl Stack {
    #[must_use]
    pub fn new(id: impl Into<String>, count: u32) -> Self {
        Self {
            id: id.into(),
            count,
        }
    }
}

/// Estado de um bloco. Campos que não pertencem ao tipo ficam no valor neutro.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: Kind,
    /// Eixo do bloco pilar (`axis`). Na caixa de engrenagens é o eixo *sem* eixos.
    pub axis: Axis,
    /// Face da manivela, da roda, da prensa. Nos outros, `Up`.
    pub facing: Dir,
    pub crank_in_use: u8,
    pub crank_backwards: bool,
    /// Pontuação de fluxo da roda, antes do `clamp` do Create.
    pub flow_score: i32,
    pub depot_stack: Option<Stack>,
    pub depot_output: Vec<Stack>,
    pub press_running: bool,
    pub press_ticks: i32,
}

impl Block {
    #[must_use]
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            axis: Axis::Y,
            facing: Dir::Up,
            crank_in_use: 0,
            crank_backwards: false,
            flow_score: 0,
            depot_stack: None,
            depot_output: Vec::new(),
            press_running: false,
            press_ticks: 0,
        }
    }

    #[must_use]
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    #[must_use]
    pub fn facing(mut self, facing: Dir) -> Self {
        self.facing = facing;
        self
    }

    #[must_use]
    pub fn flow(mut self, score: i32) -> Self {
        self.flow_score = score;
        self
    }

    #[must_use]
    pub fn holding(mut self, stack: Stack) -> Self {
        self.depot_stack = Some(stack);
        self
    }

    /// Eixo de rotação que o Create lê em `IRotate.getRotationAxis`.
    #[must_use]
    pub fn rotation_axis(&self) -> Axis {
        match self.kind {
            Kind::Shaft | Kind::Cog | Kind::LargeCog | Kind::Gearbox => self.axis,
            Kind::HandCrank | Kind::WaterWheel | Kind::Press => self.facing.axis(),
            Kind::Depot => Axis::Y,
        }
    }

    /// `IRotate.hasShaftTowards` dos blocos deste MVP.
    #[must_use]
    pub fn shaft_towards(&self, face: Dir) -> bool {
        match self.kind {
            Kind::Shaft | Kind::Cog | Kind::LargeCog => face.axis() == self.axis,
            // GearboxBlock.java, linhas 60–62: há eixo em toda face que não é o `AXIS`.
            Kind::Gearbox => face.axis() != self.axis,
            // HandCrankBlock.java, linhas 126–128: só na face oposta à manivela.
            Kind::HandCrank => face == self.facing.opposite(),
            // WaterWheelBlock.java, linhas 94–96: as duas pontas do eixo.
            Kind::WaterWheel => face.axis() == self.facing.axis(),
            // MechanicalPressBlock.java, linhas 52–60: o eixo horizontal da face.
            Kind::Press => face.axis() == self.facing.axis(),
            Kind::Depot => false,
        }
    }

    /// RPM que a peça geraria sozinha. Transmissores e a prensa geram 0.
    ///
    /// Manivela: `HandCrankBlockEntity.getGeneratedSpeed`, linhas 59–64.
    /// Roda: `WaterWheelBlockEntity.getGeneratedSpeed`, linhas 224–226.
    #[must_use]
    pub fn generated_speed(&self) -> f32 {
        match self.kind {
            Kind::HandCrank => {
                if self.crank_in_use == 0 {
                    0.0
                } else {
                    let signed = if self.crank_backwards {
                        -HAND_CRANK_RPM
                    } else {
                        HAND_CRANK_RPM
                    };
                    convert_to_direction(signed, self.facing)
                }
            }
            Kind::WaterWheel => {
                let flow = self.flow_score.clamp(-1, 1) as f32;
                flow * WATER_WHEEL_RPM
            }
            _ => 0.0,
        }
    }

    /// `isSource`: gera RPM diferente de zero (`KineticBlockEntity`, linhas 285–287).
    #[must_use]
    pub fn is_source(&self) -> bool {
        self.generated_speed() != 0.0
    }

    /// Um giro da manivela. `HandCrankBlockEntity.turn`, linhas 39–48.
    pub fn turn_crank(&mut self, backwards: bool) -> bool {
        if self.kind != Kind::HandCrank {
            return false;
        }
        self.crank_in_use = HAND_CRANK_USE_TICKS;
        self.crank_backwards = backwards;
        true
    }
}
