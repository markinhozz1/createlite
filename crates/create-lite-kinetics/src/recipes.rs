//! Receitas de prensagem lidas de JSON.
//!
//! A forma acompanha a receita do Create (`type`, `ingredients`, `results`).
//! A entrada é o item vanilla (`minecraft:iron_ingot` e os outros). Lingote vira
//! chapa deste mod (`create_lite:iron_sheet`); cana-de-açúcar vira
//! `minecraft:paper`, como em `pressing/sugar_cane.json` do Create 6.0.10.
//! Os arquivos do Create não são copiados: lá o tipo é `create:pressing` e o
//! resultado do lingote é `create:iron_sheet`
//! (`data/create/recipe/pressing/iron_ingot.json`).

use serde::Deserialize;

/// Uma receita: um item de entrada vira uma pilha de saída.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub ingredient: String,
    pub result: String,
    pub result_count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecipeBook {
    recipes: Vec<Recipe>,
}

#[derive(Debug)]
pub struct RecipeError(pub String);

impl std::fmt::Display for RecipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RecipeError {}

#[derive(Deserialize)]
struct FileRecipe {
    #[serde(default)]
    ingredients: Vec<IngredientJson>,
    #[serde(default)]
    results: Vec<ResultJson>,
}

#[derive(Deserialize)]
struct IngredientJson {
    item: String,
}

#[derive(Deserialize)]
struct ResultJson {
    id: String,
    #[serde(default = "one")]
    count: u32,
}

fn one() -> u32 {
    1
}

impl RecipeBook {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// As quatro prensagens de referência, lidas dos JSON em `data/`.
    ///
    /// A ideia é a de `pressing/iron_ingot.json`, `gold_ingot.json`,
    /// `copper_ingot.json` e `sugar_cane.json` do Create 6.0.10.
    /// A entrada é vanilla. Lingote vira chapa deste mod; cana vira `minecraft:paper`.
    #[must_use]
    pub fn reference() -> Self {
        let mut book = Self::new();
        for text in [
            include_str!("../data/iron_ingot.json"),
            include_str!("../data/gold_ingot.json"),
            include_str!("../data/copper_ingot.json"),
            include_str!("../data/sugar_cane.json"),
        ] {
            book.load_json(text)
                .expect("os JSON de referência do crate são válidos");
        }
        book
    }

    /// Lê um objeto de receita ou uma lista deles.
    pub fn load_json(&mut self, text: &str) -> Result<(), RecipeError> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|err| RecipeError(err.to_string()))?;
        if let Some(list) = value.as_array() {
            for item in list {
                self.push_value(item)?;
            }
            return Ok(());
        }
        self.push_value(&value)
    }

    fn push_value(&mut self, value: &serde_json::Value) -> Result<(), RecipeError> {
        let parsed: FileRecipe =
            serde_json::from_value(value.clone()).map_err(|err| RecipeError(err.to_string()))?;
        let ingredient = parsed
            .ingredients
            .first()
            .ok_or_else(|| RecipeError("receita sem ingredients[0].item".into()))?;
        let result = parsed
            .results
            .first()
            .ok_or_else(|| RecipeError("receita sem results[0].id".into()))?;
        if ingredient.item.is_empty() || result.id.is_empty() || result.count == 0 {
            return Err(RecipeError(
                "item, resultado e quantidade precisam existir".into(),
            ));
        }
        self.recipes.push(Recipe {
            ingredient: ingredient.item.clone(),
            result: result.id.clone(),
            result_count: result.count,
        });
        Ok(())
    }

    #[must_use]
    pub fn recipes(&self) -> &[Recipe] {
        &self.recipes
    }

    #[must_use]
    pub fn find(&self, item_id: &str) -> Option<&Recipe> {
        self.recipes
            .iter()
            .find(|recipe| recipe.ingredient == item_id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.recipes.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.recipes.is_empty()
    }
}
