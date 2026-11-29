//! O que o servidor dedicado do `f1bb66f` recusou na primeira carga.
//!
//! O carregador aborta o mundo se um JSON em `data/<mod>/recipe/` cita um
//! serializer que o `register` não declarou. O block entity não entra no loop
//! sem `block_entity_ticks` marcando `ticks`. A prensa só vê o lingote que a
//! receita nomeia, e o depósito do teste guarda `minecraft:iron_ingot`.

use std::fs;
use std::path::PathBuf;

use create_lite_kinetics::RecipeBook;
use hmod_load::check_block_parts;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load_dir(path: &std::path::Path) -> RecipeBook {
    let mut book = RecipeBook::new();
    let mut paths: Vec<_> = fs::read_dir(path)
        .unwrap_or_else(|err| panic!("lendo {}: {err}", path.display()))
        .map(|entry| entry.expect("entrada").path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "nenhum JSON em {}", path.display());
    for path in paths {
        let text = fs::read_to_string(&path).expect("json");
        book.load_json(&text)
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    }
    book
}

#[test]
fn pressing_json_uses_vanilla_inputs_and_own_sheets() {
    let root = repo_root();
    let packed = load_dir(&root.join("mod/data/create_lite/recipe/pressing"));
    let reference = load_dir(&root.join("crates/create-lite-kinetics/data"));
    assert_eq!(packed, reference);
    assert_eq!(
        packed
            .find("minecraft:iron_ingot")
            .map(|recipe| recipe.result.as_str()),
        Some("create_lite:iron_sheet")
    );
    assert_eq!(
        packed
            .find("minecraft:copper_ingot")
            .map(|recipe| recipe.result.as_str()),
        Some("create_lite:copper_sheet")
    );
    assert_eq!(
        packed
            .find("minecraft:gold_ingot")
            .map(|recipe| recipe.result.as_str()),
        Some("create_lite:golden_sheet")
    );
    assert_eq!(
        packed
            .find("minecraft:sugar_cane")
            .map(|recipe| recipe.result.as_str()),
        Some("minecraft:paper")
    );
    assert!(packed.find("create_lite:iron_ingot").is_none());
    assert!(packed.find("create_lite:paper").is_none());
    assert!(packed.recipes().iter().all(|recipe| {
        recipe.ingredient.starts_with("minecraft:")
            && (recipe.result.starts_with("create_lite:") || recipe.result == "minecraft:paper")
    }));
}

#[test]
fn wasm_source_registers_the_serializer_the_tick_and_the_click() {
    let source = fs::read_to_string(repo_root().join("mod/src/lib.rs")).expect("mod/src/lib.rs");
    for needle in [
        r#"register_recipe_type("create_lite:pressing")"#,
        r#"register_raw_recipe_serializer("create_lite:pressing", "create_lite:pressing")"#,
        r#"recipes_of_type("create_lite:pressing")"#,
        "fn block_entity_ticks",
        "event.ticks = true",
        "fn use_without_item",
        "fn use_item_on",
    ] {
        assert!(source.contains(needle), "mod/src/lib.rs perdeu `{needle}`");
    }
    let check = check_block_parts(&source);
    assert!(
        check.refused.is_empty(),
        "o servidor recusaria o mod:\n{}",
        check.refused.join("\n")
    );
    for block in ["create_lite:hand_crank", "create_lite:water_wheel"] {
        assert_eq!(
            check.blocks.get(block).map(Vec::as_slice),
            Some(["create_lite::Machine".to_string()].as_slice()),
            "{block} precisa do Machine uma vez, pela expansão do block entity"
        );
    }
}

#[test]
fn the_server_refuses_machine_attached_twice_to_the_crank_and_the_wheel() {
    // O que a carga 240bdbc1 fez: block_entity_part(Machine) nos blocos do
    // tipo, e de novo block_part do mesmo Machine. expand_block_entity_parts
    // corre depois do register e encontra o tipo já anexado.
    let broken = r#"
        registrar.block_entity_type("machine")
            .blocks(&["hand_crank", "water_wheel"])
            .build();
        registrar.block_entity_part(&kind, Machine);
        let hand_crank = registrar.block_key("create_lite:hand_crank");
        let water_wheel = registrar.block_key("create_lite:water_wheel");
        registrar.block_part(hand_crank, Machine);
        registrar.block_part(water_wheel, Machine);
    "#;
    let check = check_block_parts(broken);
    assert_eq!(
        check.refused,
        vec![
            "create_lite::Machine is attached to create_lite:hand_crank twice, by create_lite and create_lite".to_string(),
            "create_lite::Machine is attached to create_lite:water_wheel twice, by create_lite and create_lite".to_string(),
        ]
    );
}

#[test]
fn a_different_block_part_type_on_the_same_block_is_kept() {
    let source = r#"
        registrar.block_entity_type("machine").blocks(&["hand_crank"]).build();
        registrar.block_entity_part(&kind, Machine);
        let hand_crank = registrar.block_key("create_lite:hand_crank");
        registrar.block_part(hand_crank, Crank);
    "#;
    let check = check_block_parts(source);
    assert!(check.refused.is_empty(), "{:?}", check.refused);
    assert_eq!(
        check
            .blocks
            .get("create_lite:hand_crank")
            .map(Vec::as_slice),
        Some(
            [
                "create_lite::Crank".to_string(),
                "create_lite::Machine".to_string()
            ]
            .as_slice()
        )
    );
}
