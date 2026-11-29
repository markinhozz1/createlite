//! Paridade com o Create Java `mc1.21.1-6.0.10` (MIT).
//!
//! Cada teste nomeia o arquivo e a linha do comportamento que está conferindo.
//! O código Java não entra neste repositório; os números foram lidos da tag.

use create_lite_kinetics::{
    running_tick_speed, Block, Dir, Fault, Kind, Pos, RecipeBook, Stack, World,
    HAND_CRANK_CAPACITY, HAND_CRANK_RPM, HAND_CRANK_USE_TICKS, MAX_RPM, PRESS_IMPACT,
    WATER_WHEEL_CAPACITY, WATER_WHEEL_RPM,
};

fn pos(x: i32, y: i32, z: i32) -> Pos {
    Pos::new(x, y, z)
}

fn crank_facing(facing: Dir) -> Block {
    Block::new(Kind::HandCrank).facing(facing)
}

#[test]
fn hand_crank_generates_32_rpm_for_ten_ticks() {
    // HandCrankBlock.getRotationSpeed linha 55: 32.
    // HandCrankBlockEntity.turn linha 45: inUse = 10.
    // getGeneratedSpeed linhas 59–64, com convertToDirection linhas 508–509.
    // Facing leste é eixo positivo, então o sinal fica +32.
    let mut world = World::new();
    let at = pos(0, 0, 0);
    world.set(at, crank_facing(Dir::East));
    assert!(world.turn_crank(at, false));

    for tick in 0..HAND_CRANK_USE_TICKS {
        let solved = world.tick();
        assert_eq!(
            solved.effective_rpm(at),
            HAND_CRANK_RPM,
            "tick {tick} ainda está dentro dos 10 de uso"
        );
    }
    let stopped = world.tick();
    assert_eq!(stopped.effective_rpm(at), 0.0);
}

#[test]
fn hand_crank_facing_and_sneak_flip_the_sign() {
    // getGeneratedSpeed: (backwards ? -1 : 1) * 32, depois convertToDirection.
    // Oeste é eixo negativo, então +32 vira -32. Agachar troca de novo.
    let mut forward = World::new();
    let at = pos(0, 0, 0);
    forward.set(at, crank_facing(Dir::West));
    forward.turn_crank(at, false);
    assert_eq!(forward.solve().effective_rpm(at), -HAND_CRANK_RPM);

    let mut backward = World::new();
    backward.set(at, crank_facing(Dir::West));
    backward.turn_crank(at, true);
    assert_eq!(backward.solve().effective_rpm(at), HAND_CRANK_RPM);
}

#[test]
fn water_wheel_speed_follows_clamped_flow() {
    // WaterWheelBlockEntity.getGeneratedSpeed linhas 224–226:
    // clamp(flowScore, -1, 1) * 8 / getSize(), e getSize da roda pequena é 1
    // (linhas 81–83). Capacidade 32 SU/RPM em AllBlocks linha 580.
    let mut world = World::new();
    let at = pos(0, 1, 0);
    world.set(at, Block::new(Kind::WaterWheel).facing(Dir::East).flow(5));
    let solved = world.solve();
    assert_eq!(solved.effective_rpm(at), WATER_WHEEL_RPM);
    let network = &solved.networks[0];
    assert_eq!(network.capacity, WATER_WHEEL_CAPACITY * WATER_WHEEL_RPM);
    assert!(!network.overstressed);

    world.set_flow(at, -3);
    assert_eq!(world.solve().effective_rpm(at), -WATER_WHEEL_RPM);
    world.set_flow(at, 0);
    assert_eq!(world.solve().effective_rpm(at), 0.0);
}

#[test]
fn small_to_large_cog_halves_speed_and_reverses() {
    // RotationPropagator linhas 103–105: engrenagem pequena para grande, na
    // diagonal do plano, devolve -0,5. O eixo em linha reta não inverte
    // (linhas 75–80, modificador 1).
    let mut world = World::new();
    let crank = pos(0, 0, 0);
    let shaft = pos(-1, 0, 0);
    let small = pos(-2, 0, 0);
    let large = pos(-2, 1, 1);
    world.set(crank, crank_facing(Dir::East));
    world.set(
        shaft,
        Block::new(Kind::Shaft).axis(create_lite_kinetics::Axis::X),
    );
    world.set(
        small,
        Block::new(Kind::Cog).axis(create_lite_kinetics::Axis::X),
    );
    world.set(
        large,
        Block::new(Kind::LargeCog).axis(create_lite_kinetics::Axis::X),
    );
    world.turn_crank(crank, false);

    let solved = world.solve();
    assert_eq!(solved.effective_rpm(small), HAND_CRANK_RPM);
    assert_eq!(solved.effective_rpm(large), -HAND_CRANK_RPM / 2.0);
    assert!(solved.networks[0].fault.is_none());
}

#[test]
fn large_to_small_cog_doubles_and_reverses() {
    // Linhas 100–102: grande para pequena devolve -2.
    let mut world = World::new();
    let crank = pos(0, 0, 0);
    let large = pos(-1, 0, 0);
    let small = pos(-1, 1, 1);
    world.set(crank, crank_facing(Dir::East));
    world.set(
        large,
        Block::new(Kind::LargeCog).axis(create_lite_kinetics::Axis::X),
    );
    world.set(
        small,
        Block::new(Kind::Cog).axis(create_lite_kinetics::Axis::X),
    );
    world.turn_crank(crank, false);

    let solved = world.solve();
    assert_eq!(solved.effective_rpm(large), HAND_CRANK_RPM);
    assert_eq!(solved.effective_rpm(small), -HAND_CRANK_RPM * 2.0);
}

#[test]
fn gearbox_reverses_the_opposite_face() {
    // getAxisModifier linhas 162–164. A rotação entra pelo oeste.
    // A face oposta (leste) recebe -1. Norte tem o mesmo sentido de eixo que
    // o oeste (negativo) e recebe -1; sul, sentido oposto, recebe +1.
    let mut world = World::new();
    let source = pos(-1, 0, 0);
    let box_at = pos(0, 0, 0);
    let east = pos(1, 0, 0);
    let north = pos(0, 0, -1);
    let south = pos(0, 0, 1);
    world.set(
        source,
        Block::new(Kind::WaterWheel).facing(Dir::East).flow(1),
    );
    world.set(box_at, Block::new(Kind::Gearbox));
    world.set(
        east,
        Block::new(Kind::Shaft).axis(create_lite_kinetics::Axis::X),
    );
    world.set(
        north,
        Block::new(Kind::Shaft).axis(create_lite_kinetics::Axis::Z),
    );
    world.set(
        south,
        Block::new(Kind::Shaft).axis(create_lite_kinetics::Axis::Z),
    );

    let solved = world.solve();
    assert_eq!(solved.effective_rpm(box_at), WATER_WHEEL_RPM);
    assert_eq!(solved.effective_rpm(east), -WATER_WHEEL_RPM);
    assert_eq!(solved.effective_rpm(north), -WATER_WHEEL_RPM);
    assert_eq!(solved.effective_rpm(south), WATER_WHEEL_RPM);
    assert!(solved.networks[0].fault.is_none());
}

#[test]
fn opposite_cranks_break_the_network() {
    // RotationPropagator linhas 232–248: sinais diferentes destroem o bloco
    // que estava propagando. A rede não fica com um RPM único.
    let mut world = World::new();
    let left = pos(0, 0, 0);
    let shaft = pos(1, 0, 0);
    let right = pos(2, 0, 0);
    // Leste é positivo: +32, e o eixo sai para o oeste — não liga no shaft.
    // As duas manivelas apontam para o shaft e os convertToDirection discordam.
    world.set(left, crank_facing(Dir::West));
    world.set(
        shaft,
        Block::new(Kind::Shaft).axis(create_lite_kinetics::Axis::X),
    );
    world.set(right, crank_facing(Dir::East));
    world.turn_crank(left, false);
    world.turn_crank(right, false);

    let solved = world.solve();
    assert!(matches!(solved.networks[0].fault, Fault::Conflict { .. }));
    assert_eq!(solved.effective_rpm(left), 0.0);
    assert_eq!(solved.effective_rpm(shaft), 0.0);
    assert_eq!(solved.effective_rpm(right), 0.0);
}

#[test]
fn two_presses_overload_one_hand_crank() {
    // Capacidade = 8 * |32| = 256 (AllBlocks 649 e KineticNetwork 165–175).
    // Uma prensa gasta 8 * |32| = 256 (AllBlocks 717). Igualdade não estoura:
    // a comparação é capacidade < uso (KineticBlockEntity linha 160).
    // Duas prensas gastam 512 e a rede para (getSpeed linhas 289–292).
    let mut alone = powered_crank_line();
    alone.set(pos(-2, 0, 0), Block::new(Kind::Press).facing(Dir::East));
    let one = alone.solve();
    let network = &one.networks[0];
    assert_eq!(network.capacity, HAND_CRANK_CAPACITY * HAND_CRANK_RPM);
    assert_eq!(network.usage, PRESS_IMPACT * HAND_CRANK_RPM);
    assert!(!network.overstressed);
    assert_eq!(one.effective_rpm(pos(0, 0, 0)), HAND_CRANK_RPM);

    let mut crowded = powered_crank_line();
    crowded.set(pos(-2, 0, 0), Block::new(Kind::Press).facing(Dir::East));
    crowded.set(pos(-3, 0, 0), Block::new(Kind::Press).facing(Dir::East));
    let two = crowded.solve();
    assert!(two.networks[0].overstressed);
    assert_eq!(two.networks[0].usage, PRESS_IMPACT * HAND_CRANK_RPM * 2.0);
    assert_eq!(two.effective_rpm(pos(0, 0, 0)), 0.0);
    assert_eq!(two.theoretical_rpm(pos(-2, 0, 0)), HAND_CRANK_RPM);
}

#[test]
fn geared_press_overloads_when_the_small_cog_spins_at_64() {
    // Grande a 32 RPM leva a pequena a -64 (razão -2). A prensa na pequena
    // gasta 8 * 64 = 512, e a manivela só oferece 256.
    let mut world = World::new();
    world.set(pos(0, 0, 0), crank_facing(Dir::East));
    world.set(
        pos(-1, 0, 0),
        Block::new(Kind::LargeCog).axis(create_lite_kinetics::Axis::X),
    );
    world.set(
        pos(-1, 1, 1),
        Block::new(Kind::Cog).axis(create_lite_kinetics::Axis::X),
    );
    world.set(pos(-2, 1, 1), Block::new(Kind::Press).facing(Dir::East));
    world.turn_crank(pos(0, 0, 0), false);
    let solved = world.solve();
    assert_eq!(solved.theoretical_rpm(pos(-1, 1, 1)), -64.0);
    assert!(solved.networks[0].overstressed);
    assert_eq!(solved.effective_rpm(pos(-2, 1, 1)), 0.0);
}

#[test]
fn doubling_past_256_rpm_is_too_fast() {
    // CKinetics.maxRotationSpeed linha 14 vale 256. A comparação é estrita
    // (RotationPropagator linhas 235–236): 256 passa, 512 quebra.
    let mut world = World::new();
    world.set(pos(0, 0, 0), crank_facing(Dir::East));
    world.turn_crank(pos(0, 0, 0), false);
    // Três dobras: 32 → 64 → 128 → 256.
    place_doubling_chain(&mut world, 3);
    let at_limit = world.solve();
    assert!(at_limit.networks[0].fault.is_none());
    let last = chain_small(3);
    assert_eq!(at_limit.effective_rpm(last).abs(), MAX_RPM);

    place_doubling_chain(&mut world, 4);
    let too_fast = world.solve();
    assert!(matches!(
        too_fast.networks[0].fault,
        Fault::TooFast { rpm, .. } if rpm.abs() == MAX_RPM * 2.0
    ));
    assert_eq!(too_fast.effective_rpm(pos(0, 0, 0)), 0.0);
}

#[test]
fn press_above_depot_applies_a_data_driven_recipe() {
    // PressingBehaviour.CYCLE linha 33 e getRunningTickSpeed linhas 241–246.
    // O depósito consulta a prensa dois blocos acima (DepotBehaviour linha 130).
    // bulkPressing começa falso (CRecipes linha 7): de uma pilha sai um item.
    let mut book = RecipeBook::new();
    book.load_json(
        r#"{
            "type": "create_lite:pressing",
            "ingredients": [{ "item": "minecraft:iron_ingot" }],
            "results": [{ "id": "create_lite:iron_sheet", "count": 1 }]
        }"#,
    )
    .expect("json");
    let mut world = World::with_recipes(book);
    world.set(pos(0, 2, 0), crank_facing(Dir::East));
    world.set(pos(-1, 2, 0), Block::new(Kind::Press).facing(Dir::East));
    world.set(
        pos(-1, 0, 0),
        Block::new(Kind::Depot).holding(Stack::new("minecraft:iron_ingot", 3)),
    );
    // Um clique dura 10 ticks (HandCrankBlockEntity linha 45). A cabeça anda
    // 4 por tick a 32 RPM e só prensa na metade do ciclo (120), então o teste
    // gira de novo, como quem segura a manivela.
    let step = running_tick_speed(HAND_CRANK_RPM);
    assert_eq!(step, 4, "lerp(32/512, 1, 60) trunca para 4");
    let mut saw_sheet = false;
    for _ in 0..80 {
        world.turn_crank(pos(0, 2, 0), false);
        world.tick();
        if let Some(output) = &world
            .get(pos(-1, 0, 0))
            .and_then(|d| d.depot_output.first())
        {
            assert_eq!(output.id, "create_lite:iron_sheet");
            assert_eq!(output.count, 1);
            let left = world
                .get(pos(-1, 0, 0))
                .unwrap()
                .depot_stack
                .as_ref()
                .unwrap();
            assert_eq!(left.count, 2);
            saw_sheet = true;
            break;
        }
    }
    assert!(saw_sheet, "a cabeça precisa chegar na metade do ciclo");
}

#[test]
fn reference_recipes_cover_the_create_pressing_set() {
    let book = RecipeBook::reference();
    assert_eq!(
        book.find("minecraft:iron_ingot").map(|r| r.result.as_str()),
        Some("create_lite:iron_sheet")
    );
    assert_eq!(
        book.find("minecraft:gold_ingot").map(|r| r.result.as_str()),
        Some("create_lite:golden_sheet")
    );
    assert_eq!(
        book.find("minecraft:copper_ingot")
            .map(|r| r.result.as_str()),
        Some("create_lite:copper_sheet")
    );
    // Create 6.0.10, data/create/recipe/pressing/sugar_cane.json: o resultado é
    // minecraft:paper, não uma chapa do mod.
    assert_eq!(
        book.find("minecraft:sugar_cane").map(|r| r.result.as_str()),
        Some("minecraft:paper")
    );
    assert!(book.find("create_lite:iron_ingot").is_none());
    assert!(book.find("create_lite:paper").is_none());
    assert!(book.recipes().iter().all(|recipe| {
        recipe.ingredient.starts_with("minecraft:")
            && (recipe.result.starts_with("create_lite:") || recipe.result == "minecraft:paper")
    }));
}

fn powered_crank_line() -> World {
    let mut world = World::new();
    world.set(pos(0, 0, 0), crank_facing(Dir::East));
    world.set(
        pos(-1, 0, 0),
        Block::new(Kind::Shaft).axis(create_lite_kinetics::Axis::X),
    );
    world.turn_crank(pos(0, 0, 0), false);
    world
}

fn chain_small(doublings: i32) -> Pos {
    // Cada dobra ocupa uma grande em x negativo e uma pequena na diagonal.
    let x = -doublings;
    pos(x, doublings, doublings)
}

fn place_doubling_chain(world: &mut World, doublings: i32) {
    // A manivela em (0,0,0) aponta para leste, então o eixo sai em (−1,0,0).
    // Cada dobra põe uma grande nesse eixo e uma pequena na diagonal do plano.
    for step in 1..=doublings {
        let large = pos(-step, step - 1, step - 1);
        let small = pos(-step, step, step);
        world.set(
            large,
            Block::new(Kind::LargeCog).axis(create_lite_kinetics::Axis::X),
        );
        world.set(
            small,
            Block::new(Kind::Cog).axis(create_lite_kinetics::Axis::X),
        );
    }
}
