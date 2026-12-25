//! What a mascot can look like, read from the files of Ambit that come with the app.

use anone_core::types::CHARACTER;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::{fs, io, path::Path};

/// For the window where the person chooses. Its lists are in the order of the files.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wardrobe {
    character_id: String,
    slots: Vec<Slot>,
    colors: Vec<Color>,
    faces: Vec<Face>,
    wear: Wear,
}

/// What there is to put on, apart from what the mascot is made of.
#[derive(Serialize)]
struct Wear {
    /// The material that the color is for. Every one of them has it.
    material: String,
    swatches: Vec<String>,
    slots: Vec<WearSlot>,
}

#[derive(Serialize)]
struct WearSlot {
    id: String,
    name: String,
    assets: Vec<Asset>,
}

#[derive(Serialize)]
struct Asset {
    id: String,
    name: String,
}

/// Which of the accessories of Ambit suit these mascots. Some are made for others.
const WEAR: &str = include_str!("../wear.json");

#[derive(Deserialize)]
struct Chosen {
    material: String,
    swatches: Vec<String>,
    slots: Vec<ChosenSlot>,
}

#[derive(Deserialize)]
struct ChosenSlot {
    id: String,
    name: String,
    assets: Vec<String>,
}

#[derive(Deserialize)]
struct Accessory {
    id: String,
    name: String,
    slot: Option<String>,
}

#[derive(Serialize)]
struct Slot {
    id: String,
    name: String,
    /// The part that a new mascot has.
    first: Option<String>,
    required: bool,
    parts: Vec<Choice>,
}

#[derive(Serialize)]
struct Choice {
    id: String,
    /// How a look names it: the ID with the revision.
    part: String,
    name: String,
}

#[derive(Serialize)]
struct Color {
    id: String,
    name: String,
    /// The slot it belongs to, if it is not for the whole mascot.
    slot: Option<String>,
    swatches: Vec<String>,
}

#[derive(Serialize)]
struct Face {
    name: String,
    morphs: Value,
}

#[derive(Deserialize)]
struct Catalog {
    characters: Vec<String>,
    accessories: Vec<String>,
    parts: Map<String, Value>,
}

#[derive(Deserialize)]
struct Character {
    id: String,
    customization: String,
}

#[derive(Deserialize)]
struct Customization {
    family: String,
    slots: Map<String, Value>,
    materials: Map<String, Value>,
    presets: Map<String, Value>,
}

#[derive(Deserialize)]
struct SlotRules {
    name: String,
    default: Option<String>,
    required: bool,
}

#[derive(Deserialize)]
struct Material {
    name: String,
    slot: Option<String>,
    swatches: Vec<String>,
}

#[derive(Deserialize)]
struct Preset {
    name: String,
    morphs: Value,
}

#[derive(Deserialize)]
struct Part {
    id: String,
    revision: u32,
    name: String,
    family: String,
    slot: String,
}

fn read<T: DeserializeOwned>(file: &Path) -> io::Result<T> {
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}

fn each<T: DeserializeOwned>(all: Map<String, Value>) -> io::Result<Vec<(String, T)>> {
    all.into_iter().map(|(id, value)| Ok((id, serde_json::from_value(value)?))).collect()
}

impl Wardrobe {
    pub fn read(catalog: &Path) -> io::Result<Self> {
        let folder = catalog.parent().unwrap_or(catalog);
        let Catalog { characters, accessories, parts } = read(catalog)?;
        let file = characters
            .iter()
            .map(|file| folder.join(file))
            .find(|file| read::<Character>(file).is_ok_and(|character| character.id == CHARACTER))
            .ok_or(io::ErrorKind::NotFound)?;
        let Character { id: character_id, customization } = read(&file)?;
        let rules: Customization = read(&file.with_file_name(customization))?;

        let parts = each::<String>(parts)?
            .into_iter()
            .map(|(_, file)| read::<Part>(&folder.join(file)))
            .filter(|part| part.as_ref().map_or(true, |part| part.family == rules.family))
            .collect::<io::Result<Vec<_>>>()?;
        let slots = each::<SlotRules>(rules.slots)?.into_iter().map(|(id, SlotRules { name, default, required })| {
            let choices = parts.iter().filter(|part| part.slot == id).map(|part| Choice {
                id: part.id.clone(),
                part: format!("{}@{}", part.id, part.revision),
                name: part.name.clone(),
            });
            let parts: Vec<_> = choices.collect();
            let first = parts.iter().find(|choice| Some(&choice.id) == default.as_ref()).map(|c| c.part.clone());
            Slot { id, name, first, required, parts }
        });
        let colors = each::<Material>(rules.materials)?
            .into_iter()
            .map(|(id, Material { name, slot, swatches })| Color { id, name, slot, swatches });
        let faces =
            each::<Preset>(rules.presets)?.into_iter().map(|(_, Preset { name, morphs })| Face { name, morphs });
        let accessories =
            accessories.iter().map(|file| read::<Accessory>(&folder.join(file))).collect::<io::Result<Vec<_>>>()?;
        let Chosen { material, swatches, slots: chosen } = serde_json::from_str(WEAR)?;
        let wear = chosen.into_iter().map(|ChosenSlot { id, name, assets }| {
            // One that this Ambit does not have is left out.
            let known = |asset: &String| accessories.iter().find(|a| a.id == *asset && a.slot.as_ref() == Some(&id));
            let assets =
                assets.iter().filter_map(known).map(|a| Asset { id: a.id.clone(), name: a.name.clone() }).collect();
            WearSlot { id, name, assets }
        });
        let wear = Wear { material, swatches, slots: wear.collect() };
        Ok(Self { character_id, slots: slots.collect(), colors: colors.collect(), faces: faces.collect(), wear })
    }
}

#[cfg(all(test, feature = "ambit"))]
mod tests {
    use super::*;

    #[test]
    fn reads_what_there_is() {
        let wardrobe = Wardrobe::read(Path::new(ambit::DEV_CATALOG)).unwrap();
        assert_eq!(wardrobe.character_id, "human-v1");
        assert_eq!(wardrobe.slots[0].id, "hair", "in the order of the file");
        let picture = |id: &str| {
            let picture = format!("{}/../public/parts/{id}.png", env!("CARGO_MANIFEST_DIR"));
            assert!(Path::new(&picture).exists(), "`cargo run -p anone-stage --example parts` makes {picture}");
        };
        let chosen: Chosen = serde_json::from_str(WEAR).unwrap();
        for (slot, chosen) in wardrobe.wear.slots.iter().zip(chosen.slots) {
            assert_eq!(slot.assets.iter().map(|a| &a.id).collect::<Vec<_>>(), chosen.assets.iter().collect::<Vec<_>>());
            slot.assets.iter().for_each(|asset| picture(&asset.id));
        }
        for slot in &wardrobe.slots {
            assert!(!slot.parts.is_empty(), "{}", slot.id);
            assert!(slot.first.is_some() || !slot.required, "{}", slot.id);
            for Choice { id, .. } in &slot.parts {
                picture(id);
            }
        }
        assert!(!wardrobe.colors.is_empty() && !wardrobe.faces.is_empty());
    }
}
