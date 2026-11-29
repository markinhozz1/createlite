//! Mundo de blocos. `solve` não avança o tempo; `tick` gira a manivela e a prensa.

use std::collections::BTreeMap;

use crate::block::{Block, Kind, Stack};
use crate::geom::Pos;
use crate::network::{solve, Limits, Solution};
use crate::press::step_press;
use crate::recipes::RecipeBook;

#[derive(Clone, Debug)]
pub struct World {
    blocks: BTreeMap<Pos, Block>,
    recipes: RecipeBook,
    limits: Limits,
    /// Create: `CRecipes.bulkPressing` começa em `false` (linha 7).
    pub bulk_pressing: bool,
}

impl World {
    #[must_use]
    pub fn new() -> Self {
        Self {
            blocks: BTreeMap::new(),
            recipes: RecipeBook::reference(),
            limits: Limits::default(),
            bulk_pressing: false,
        }
    }

    #[must_use]
    pub fn with_recipes(recipes: RecipeBook) -> Self {
        Self {
            recipes,
            ..Self::new()
        }
    }

    pub fn set(&mut self, pos: Pos, block: Block) {
        self.blocks.insert(pos, block);
    }

    pub fn remove(&mut self, pos: Pos) -> Option<Block> {
        self.blocks.remove(&pos)
    }

    #[must_use]
    pub fn get(&self, pos: Pos) -> Option<&Block> {
        self.blocks.get(&pos)
    }

    pub fn get_mut(&mut self, pos: Pos) -> Option<&mut Block> {
        self.blocks.get_mut(&pos)
    }

    /// Giro da manivela. `backwards` é o agachar do Create.
    pub fn turn_crank(&mut self, pos: Pos, backwards: bool) -> bool {
        self.blocks
            .get_mut(&pos)
            .is_some_and(|block| block.turn_crank(backwards))
    }

    pub fn set_flow(&mut self, pos: Pos, score: i32) -> bool {
        let Some(block) = self.blocks.get_mut(&pos) else {
            return false;
        };
        if block.kind != Kind::WaterWheel {
            return false;
        }
        block.flow_score = score;
        true
    }

    #[must_use]
    pub fn solve(&self) -> Solution {
        solve(&self.blocks, &self.limits)
    }

    /// Avança uma prensa sem descontar as manivelas. O RPM é o da solução atual.
    pub fn advance_press_at(&mut self, pos: Pos, rpm: f32) -> bool {
        let Some(press) = self.blocks.get(&pos) else {
            return false;
        };
        if press.kind != Kind::Press {
            return false;
        }
        let depot_at = pos.translate(0, -2, 0);
        let recipe_ready = self.depot_has_recipe(depot_at);
        let (mut running, mut ticks) = (press.press_running, press.press_ticks);
        if !running && rpm != 0.0 && recipe_ready {
            running = true;
            ticks = 0;
        }
        let step = step_press(running, ticks, rpm);
        if step.apply {
            self.apply_depot(depot_at);
        }
        if let Some(press) = self.blocks.get_mut(&pos) {
            press.press_running = step.running;
            press.press_ticks = step.ticks;
        }
        true
    }

    /// Um tick de servidor: lê a rede, prensa o que estiver na metade do ciclo
    /// e só então desconta o uso da manivela, como o `tick` do Create.
    pub fn tick(&mut self) -> Solution {
        let solution = self.solve();
        self.advance_presses(&solution);
        for block in self.blocks.values_mut() {
            if block.kind == Kind::HandCrank && block.crank_in_use > 0 {
                block.crank_in_use -= 1;
            }
        }
        solution
    }

    fn advance_presses(&mut self, solution: &Solution) {
        let presses: Vec<(Pos, f32)> = self
            .blocks
            .iter()
            .filter(|(_, block)| block.kind == Kind::Press)
            .map(|(pos, _)| (*pos, solution.effective_rpm(*pos)))
            .collect();
        for (pos, rpm) in presses {
            self.advance_press_at(pos, rpm);
        }
    }

    fn depot_has_recipe(&self, pos: Pos) -> bool {
        let Some(depot) = self.blocks.get(&pos) else {
            return false;
        };
        if depot.kind != Kind::Depot {
            return false;
        }
        depot
            .depot_stack
            .as_ref()
            .is_some_and(|stack| self.recipes.find(&stack.id).is_some())
    }

    fn apply_depot(&mut self, pos: Pos) {
        let bulk = self.bulk_pressing;
        let Some(depot) = self.blocks.get(&pos) else {
            return;
        };
        if depot.kind != Kind::Depot {
            return;
        }
        let Some(stack) = depot.depot_stack.clone() else {
            return;
        };
        let Some(recipe) = self.recipes.find(&stack.id).cloned() else {
            return;
        };
        let Some(depot) = self.blocks.get_mut(&pos) else {
            return;
        };
        let whole = bulk || stack.count == 1;
        if whole {
            depot.depot_stack = Some(Stack::new(
                recipe.result,
                recipe.result_count * stack.count.max(1),
            ));
            return;
        }
        depot.depot_stack = Some(Stack::new(stack.id, stack.count - 1));
        depot
            .depot_output
            .push(Stack::new(recipe.result, recipe.result_count));
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}
