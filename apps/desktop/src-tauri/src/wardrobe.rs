//! What a mascot can look like, read from the files of Ambit that come with the app.

use anone_core::types::CHARACTER;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::{collections::HashMap, fs, io, path::Path};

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
#[serde(rename_all = "camelCase")]
struct WearSlot {
    id: String,
    name: String,
    assets: Vec<Asset>,
    /// There are others, which the mascot has not come by yet.
    has_more: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Asset {
    id: String,
    name: String,
    /// How the mascot came by it. None: it was there from the first day, or nobody remembers.
    from: Option<String>,
    /// The person has not looked at it yet.
    is_new: bool,
}

/// What the mascot has come by since the first day. See things.rs of anone-mind.
pub type Things = HashMap<String, Found>;

#[derive(Clone, Default)]
pub struct Found {
    pub from: Option<String>,
    pub is_new: bool,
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
    /// In the order in which they are shown.
    assets: Vec<String>,
    /// Those of them that a mascot comes by while it lives.
    later: Vec<String>,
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
    /// `things`: what it has of what comes later. None: this mascot comes by nothing, so all of it is there.
    pub fn read(catalog: &Path, things: Option<&Things>) -> io::Result<Self> {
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
        let wear = chosen.into_iter().map(|ChosenSlot { id, name, assets, later }| {
            // One that this Ambit does not have is left out.
            let known = |asset: &String| accessories.iter().find(|a| a.id == *asset && a.slot.as_ref() == Some(&id));
            let all: Vec<_> = assets.iter().filter_map(known).collect();
            let has =
                |a: &&&Accessory| !later.contains(&a.id) || things.is_none_or(|things| things.contains_key(&a.id));
            let asset = |a: &&Accessory| {
                let Found { from, is_new } = things.and_then(|things| things.get(&a.id)).cloned().unwrap_or_default();
                Asset { id: a.id.clone(), name: a.name.clone(), from, is_new }
            };
            let assets: Vec<_> = all.iter().filter(has).map(asset).collect();
            WearSlot { id, name, has_more: assets.len() < all.len(), assets }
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
        let wardrobe = Wardrobe::read(Path::new(ambit::DEV_CATALOG), None).unwrap();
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

    #[test]
    fn what_comes_later_is_what_it_can_come_by() {
        let all = Wardrobe::read(Path::new(ambit::DEV_CATALOG), None).unwrap();
        let name =
            |id: &str| all.wear.slots.iter().flat_map(|slot| &slot.assets).find(|a| a.id == id).map(|a| &*a.name);
        let chosen: Chosen = serde_json::from_str(WEAR).unwrap();
        let mut later: Vec<String> = chosen.slots.into_iter().flat_map(|slot| slot.later).collect();
        let to_wear = || anone_mind::THINGS.iter().filter(|thing| !thing.is_toy);
        let mut things: Vec<String> = to_wear().map(|thing| thing.id.into()).collect();
        for thing in to_wear() {
            assert_eq!(name(thing.id), Some(thing.name), "the diary calls it what the wardrobe does");
        }
        later.sort();
        things.sort();
        assert_eq!(later, things);
    }

    #[test]
    fn only_what_it_has_is_there() {
        let how = "ポポにマフラーをもらった";
        let things = Things::from([("scarf".into(), Found { from: Some(how.into()), is_new: true })]);
        let neck = |things: &Things| {
            let wardrobe = Wardrobe::read(Path::new(ambit::DEV_CATALOG), Some(things)).unwrap();
            wardrobe.wear.slots.into_iter().find(|slot| slot.id == "neckwear").unwrap()
        };
        let first = neck(&Things::new());
        assert!(first.has_more && !first.assets.is_empty() && !first.assets.iter().any(|asset| asset.id == "scarf"));
        let later = neck(&things);
        let scarf = later.assets.iter().find(|asset| asset.id == "scarf").unwrap();
        assert_eq!((scarf.from.as_deref(), scarf.is_new, later.has_more), (Some(how), true, false));
    }
}
