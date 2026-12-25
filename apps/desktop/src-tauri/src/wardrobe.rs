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
        let Catalog { characters, parts } = read(catalog)?;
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
        Ok(Self { character_id, slots: slots.collect(), colors: colors.collect(), faces: faces.collect() })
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
        for slot in &wardrobe.slots {
            assert!(!slot.parts.is_empty(), "{}", slot.id);
            assert!(slot.first.is_some() || !slot.required, "{}", slot.id);
            for Choice { id, .. } in &slot.parts {
                let picture = format!("{}/../public/parts/{id}.png", env!("CARGO_MANIFEST_DIR"));
                assert!(Path::new(&picture).exists(), "`cargo run -p anone-stage --example parts` makes {picture}");
            }
        }
        assert!(!wardrobe.colors.is_empty() && !wardrobe.faces.is_empty());
    }
}
