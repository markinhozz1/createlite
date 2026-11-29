//! Camada WASM do Create Lite para o Horizon `f1bb66f`.
//!
//! As regras ficam em `create-lite-kinetics`. Aqui só se registram blocos e
//! block entities, e o tick lê o mundo pela API real (`LevelHost::block_state`,
//! `BlockEntitiesHost::block_entity`, `block_entity_merge_data`,
//! `block_entity_sync`).

use create_lite_kinetics::{
    neighbor_offsets, Axis, Block, Dir, Kind, Pos, RecipeBook, World, HAND_CRANK_USE_TICKS,
};
use mod_api::{
    BlockEntityPart, BlockEntityTickReply, BlockPart, BlocksEvent, Compound, Hooks,
    InteractionResult, Registrar, RegistrationContext, RenderShape, ServerHost, ServerTickEvent,
    ServerTickPhase, Tag, Text, UseItemOnEvent, UseWithoutItemEvent,
};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

const MOD_ID: &str = "create_lite";

#[derive(Default)]
struct Mod;

struct Machine;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        event.blocks.extend(declare_blocks());
    }

    fn items(&self, _: &RegistrationContext, event: &mut mod_api::ItemsEvent<'_>) {
        for (id, template) in [
            ("iron_sheet", "minecraft:iron_ingot"),
            ("golden_sheet", "minecraft:gold_ingot"),
            ("copper_sheet", "minecraft:copper_ingot"),
        ] {
            event.items.push(mod_api::Item::new(id, template));
        }
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        // O campo `type` do JSON é o id do serializer. Sem este par, o
        // carregador recusa o data pack inteiro (`unregistered recipe serializer`).
        registrar.register_recipe_type("create_lite:pressing");
        registrar.register_raw_recipe_serializer("create_lite:pressing", "create_lite:pressing");
        let kind = registrar
            .block_entity_type("machine")
            .blocks(&[
                "shaft",
                "cogwheel",
                "large_cogwheel",
                "gearbox",
                "hand_crank",
                "water_wheel",
                "mechanical_press",
                "depot",
            ])
            .build();
        registrar
            .block_entity_part(&kind, Machine)
            .expect("block entity da máquina");
        // `expand_block_entity_parts` copia este BlockEntityPart para cada
        // bloco do tipo, como BlockPart, com o mesmo type_name. O clique
        // (`use_without_item`) é hook de bloco e acha essa cópia. Um
        // `block_part` do mesmo Machine nesses blocos é o segundo anexo e
        // o servidor recusa a carga.
    }

    fn tags_updated(
        &self,
        host: mod_api::HostSide<'_>,
        event: &mut mod_api::TagsUpdatedEvent,
    ) {
        if !matches!(
            event.cause,
            mod_api::TagsUpdateCause::ServerDataLoad { .. }
        ) {
            return;
        }
        let mod_api::HostSide::Server(server) = host else {
            return;
        };
        let book = book_from(&server.recipes_of_type("create_lite:pressing"));
        *RECIPES.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(book);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            return;
        }
        let ticks = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
        if ticks % 200 == 0 {
            let _ = host
                .messages()
                .broadcast(Text::literal(format!("create_lite: {ticks} server ticks")));
        }
    }
}

#[mod_api::horizon_part]
impl BlockPart for Machine {
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        on_use(host, event.click.pos, false)
    }

    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        // `BlockClick` neste commit não traz o agachar. A mão secundária pede
        // o giro inverso, que as regras já implementam (`turn(backwards)`).
        let backwards = event.click.hand == mod_api::Hand::Off;
        on_use(host, event.click.pos, backwards)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Machine {
    fn block_entity_ticks(
        &self,
        _: &dyn mod_api::Host,
        event: &mut mod_api::BlockEntityTicksEvent<'_>,
    ) {
        // `EntityBlock.getTicker`: o tipo só entra no loop se `ticks` ficar true.
        // Não se apaga um true que um mod anterior já tenha marcado.
        event.ticks = true;
    }

    fn block_entity_tick(
        &self,
        host: &mut dyn ServerHost,
        event: &mut mod_api::BlockEntityTickEvent<'_>,
    ) {
        let Some(level) = host.level(host.dimension()) else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        let origin = event.pos;
        let own = event.entity.nbt.clone();
        let Some(mut world) = read_component(host, level, origin, &own) else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        let here = Pos::new(origin[0], origin[1], origin[2]);
        let Some(kind) = world.get(here).map(|block| block.kind) else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        if kind == Kind::Depot {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        }
        let solved = world.solve();
        let rpm = solved.effective_rpm(here);
        let fault = solved
            .networks
            .first()
            .map(|network| network.fault)
            .unwrap_or(create_lite_kinetics::Fault::None);
        if kind == Kind::Press {
            let _ = world.advance_press_at(here, rpm);
            if let Some(depot) = world.get(here.translate(0, -2, 0)) {
                write_depot(host, level, here.translate(0, -2, 0), depot);
            }
        }
        let block = world.get(here).cloned();
        let mut saved = own;
        put_common(&mut saved, rpm, fault_code(fault));
        if let Some(block) = block {
            if kind == Kind::HandCrank && block.crank_in_use > 0 {
                saved.insert("InUse".into(), Tag::Int(i32::from(block.crank_in_use) - 1));
            }
            if kind == Kind::Press {
                saved.insert(
                    "PressRunning".into(),
                    Tag::Byte(i8::from(block.press_running)),
                );
                saved.insert("PressTicks".into(), Tag::Int(block.press_ticks));
            }
        }
        let changed = saved != event.entity.nbt;
        if changed {
            event.entity.nbt = saved.clone();
            event.entity.set_client_update_fields(saved);
            host.block_entity_sync(origin);
        } else {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }
}

fn on_use(host: &mut dyn ServerHost, pos: [i32; 3], backwards: bool) -> Option<InteractionResult> {
    let level = host.level(host.dimension())?;
    let id = level.block(host, pos)?.id(host);
    let name = id.rsplit(':').next().unwrap_or("");
    let entity = host.block_entity(level, pos)?;
    let mut data = Compound::new();
    match name {
        "hand_crank" => {
            data.insert("InUse".into(), Tag::Int(i32::from(HAND_CRANK_USE_TICKS)));
            data.insert("Backwards".into(), Tag::Byte(i8::from(backwards)));
        }
        "water_wheel" => {
            let current = entity
                .data(host)
                .map(|saved| nbt_int(&saved, "FlowScore"))
                .unwrap_or(0);
            let next = match current {
                0 => 1,
                1 => -1,
                _ => 0,
            };
            data.insert("FlowScore".into(), Tag::Int(next));
        }
        _ => return None,
    }
    let _ = entity.merge_data(host, data);
    host.block_entity_sync(pos);
    Some(InteractionResult::Success)
}

fn declare_blocks() -> Vec<mod_api::Block> {
    let wood = "minecraft:oak_planks";
    let metal = "minecraft:iron_block";
    [
        ("shaft", "minecraft:oak_log", metal, 1.5),
        ("cogwheel", "minecraft:oak_log", wood, 1.5),
        ("large_cogwheel", "minecraft:oak_log", wood, 1.5),
        ("gearbox", "minecraft:oak_log", wood, 1.5),
        ("hand_crank", "minecraft:end_rod", wood, 1.5),
        ("water_wheel", "minecraft:end_rod", wood, 1.5),
        ("mechanical_press", "minecraft:furnace", metal, 1.5),
        ("depot", "minecraft:smooth_stone", metal, 1.5),
    ]
    .into_iter()
    .map(|(id, template, sounds, hardness)| {
        let mut block = mod_api::Block::new(id, template);
        block.properties.hardness = Some(hardness);
        block.properties.sounds = Some(sounds.to_string());
        block.properties.render_shape = Some(RenderShape::Model);
        block.properties.occludes = Some(false);
        block
    })
    .collect()
}

fn read_component(
    host: &mut dyn ServerHost,
    level: mod_api::LevelRef,
    origin: [i32; 3],
    own: &Compound,
) -> Option<World> {
    let mut world = World::with_recipes(pressing_book(host));
    let mut seen = BTreeMap::<[i32; 3], ()>::new();
    let mut queue = VecDeque::from([origin]);
    while let Some(pos) = queue.pop_front() {
        if seen.insert(pos, ()).is_some() {
            continue;
        }
        let nbt = if pos == origin {
            Some(own.clone())
        } else {
            host.block_entity(level, pos)
                .and_then(|entity| entity.data(host))
        };
        let Some(block) = block_at(host, level, pos, nbt.as_ref()) else {
            continue;
        };
        let kinetic = block.kind.kinetic();
        let kind = block.kind;
        let axis = block.rotation_axis();
        world.set(Pos::new(pos[0], pos[1], pos[2]), block);
        if !kinetic {
            continue;
        }
        for (dx, dy, dz) in neighbor_offsets(kind, axis) {
            queue.push_back([pos[0] + dx, pos[1] + dy, pos[2] + dz]);
        }
        if kind == Kind::Press {
            queue.push_back([pos[0], pos[1] - 2, pos[2]]);
        }
    }
    Some(world)
}

fn block_at(
    host: &dyn ServerHost,
    level: mod_api::LevelRef,
    pos: [i32; 3],
    nbt: Option<&Compound>,
) -> Option<Block> {
    let id = level.block(host, pos)?.id(host);
    let name = id.strip_prefix(&format!("{MOD_ID}:"))?;
    let kind = kind_of(name)?;
    let axis = level
        .block_property(host, pos, "axis")
        .as_deref()
        .and_then(Axis::parse)
        .unwrap_or(Axis::Y);
    let facing = level
        .block_property(host, pos, "facing")
        .as_deref()
        .and_then(Dir::parse)
        .unwrap_or(Dir::Up);
    let mut block = Block::new(kind).axis(axis).facing(facing);
    if let Some(nbt) = nbt {
        block.crank_in_use = nbt_int(nbt, "InUse").clamp(0, 255) as u8;
        block.crank_backwards = nbt_int(nbt, "Backwards") != 0;
        block.flow_score = nbt_int(nbt, "FlowScore");
        block.press_running = nbt_int(nbt, "PressRunning") != 0;
        block.press_ticks = nbt_int(nbt, "PressTicks");
        if let Some(item) = nbt_string(nbt, "Item") {
            let count = nbt_int(nbt, "Count").max(0) as u32;
            if count > 0 {
                block.depot_stack = Some(create_lite_kinetics::Stack::new(item, count));
            }
        }
        if let Some(item) = nbt_string(nbt, "Output") {
            let count = nbt_int(nbt, "OutputCount").max(0) as u32;
            if count > 0 {
                block
                    .depot_output
                    .push(create_lite_kinetics::Stack::new(item, count));
            }
        }
    }
    Some(block)
}

fn write_depot(host: &mut dyn ServerHost, level: mod_api::LevelRef, pos: Pos, depot: &Block) {
    let mut data = Compound::new();
    if let Some(stack) = &depot.depot_stack {
        data.insert("Item".into(), Tag::String(stack.id.as_str().into()));
        data.insert("Count".into(), Tag::Int(stack.count as i32));
    } else {
        data.insert("Item".into(), Tag::String("".into()));
        data.insert("Count".into(), Tag::Int(0));
    }
    if let Some(stack) = depot.depot_output.first() {
        data.insert("Output".into(), Tag::String(stack.id.as_str().into()));
        data.insert("OutputCount".into(), Tag::Int(stack.count as i32));
    }
    let at = [pos.x, pos.y, pos.z];
    if let Some(entity) = host.block_entity(level, at) {
        let _ = entity.merge_data(host, data);
        host.block_entity_sync(at);
    }
}

fn put_common(nbt: &mut Compound, rpm: f32, fault: i32) {
    nbt.insert("Rpm".into(), Tag::Float(rpm.to_bits()));
    nbt.insert("Fault".into(), Tag::Int(fault));
}

fn fault_code(fault: create_lite_kinetics::Fault) -> i32 {
    match fault {
        create_lite_kinetics::Fault::None => 0,
        create_lite_kinetics::Fault::Conflict { .. } => 1,
        create_lite_kinetics::Fault::TooFast { .. } => 2,
    }
}

fn kind_of(name: &str) -> Option<Kind> {
    Some(match name {
        "shaft" => Kind::Shaft,
        "cogwheel" => Kind::Cog,
        "large_cogwheel" => Kind::LargeCog,
        "gearbox" => Kind::Gearbox,
        "hand_crank" => Kind::HandCrank,
        "water_wheel" => Kind::WaterWheel,
        "mechanical_press" => Kind::Press,
        "depot" => Kind::Depot,
        _ => return None,
    })
}

fn nbt_int(nbt: &Compound, key: &str) -> i32 {
    match nbt.get(&key.into()) {
        Some(Tag::Int(value)) => *value,
        Some(Tag::Byte(value)) => i32::from(*value),
        Some(Tag::Short(value)) => i32::from(*value),
        _ => 0,
    }
}

fn nbt_string(nbt: &Compound, key: &str) -> Option<String> {
    match nbt.get(&key.into()) {
        Some(Tag::String(value)) => {
            let text = value.to_string_lossy();
            if text.is_empty() {
                None
            } else {
                Some(text)
            }
        }
        _ => None,
    }
}

static TICKS: AtomicU64 = AtomicU64::new(0);

/// Receitas publicadas por `recipes_of_type`, preenchidas em `tags_updated`
/// (`ServerDataLoad`) e, se o tick chegar antes, na primeira prensa.
static RECIPES: Mutex<Option<RecipeBook>> = Mutex::new(None);

fn pressing_book(host: &dyn ServerHost) -> RecipeBook {
    let mut slot = RECIPES.lock().unwrap_or_else(|poison| poison.into_inner());
    if slot.is_none() {
        *slot = Some(book_from(&host.recipes_of_type("create_lite:pressing")));
    }
    slot.clone().unwrap_or_default()
}

fn book_from(recipes: &[mod_api::Recipe]) -> RecipeBook {
    let mut book = RecipeBook::new();
    for recipe in recipes {
        let _ = book.load_json(&recipe.json.to_string());
    }
    book
}
