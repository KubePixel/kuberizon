//! The exploration maps a loot roll makes (`ExplorationMapFunction.run`): the roll searches and
//! takes the map's id, and the game stores the map's data once it is back.
use super::{Game, MapData, target_decoration};
use horizon_client::vanillagen::VanillaTerrain;
use horizon_core::nbt::Tag;
use horizon_world::loot::{ExplorationMap, world::set_map_maker};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
    rc::Rc,
    sync::{Arc, Weak},
};

/// What the game shares with the rolls of its thread.
#[derive(Default)]
pub(super) struct RollMaps {
    /// The highest map id handed out (`maps/last_id.dat`), loaded on first use.
    pub(super) last_id: Cell<Option<i32>>,
    /// Structure tag -> its structures, for the tags the loot data names.
    targets: RefCell<HashMap<String, Vec<String>>>,
    /// The maps with an id and no data yet.
    made: RefCell<Vec<Made>>,
}
struct Made {
    id: i32,
    at: [i32; 3],
    zoom: u8,
    dimension: String,
}

impl RollMaps {
    pub(super) fn take_id(&self) -> i32 {
        let id = self.last_id.get().unwrap_or(-1) + 1;
        self.last_id.set(Some(id));
        id
    }
    fn make(
        &self,
        terrain: Option<&VanillaTerrain>,
        dimension: &str,
        map: &ExplorationMap,
        from: [i32; 3],
    ) -> Option<(i32, Tag)> {
        let targets = self.targets.borrow();
        let names = targets.get(&map.destination).filter(|n| !n.is_empty())?;
        let (_, at) =
            terrain?.locate_for_map(names, from, map.search_radius, map.skip_existing_chunks)?;
        let id = self.take_id();
        self.made.borrow_mut().push(Made {
            id,
            at,
            zoom: map.zoom,
            dimension: dimension.to_owned(),
        });
        Some((id, target_decoration(&map.decoration, at)))
    }
}

impl Game<'_> {
    /// Gives the rolls that follow the structure search of the level in place, for the
    /// `destination` tags in `asked`.
    pub(in crate::game) fn publish_map_maker(&self, asked: &BTreeSet<String>) {
        let shared = Rc::clone(&self.maps.roll);
        for tag in asked {
            if !shared.targets.borrow().contains_key(tag) {
                let names = self.structure_tag(tag);
                shared.targets.borrow_mut().insert(tag.clone(), names);
            }
        }
        self.load_last_map_id();
        // Weak: the maker stays in its thread after the world, whose save closes with the terrain.
        let terrain = self.end.locator().map(|t| Arc::downgrade(&t));
        let dimension = self.dim.id().to_owned();
        let maker = {
            let dimension = dimension.clone();
            move |map: &ExplorationMap, from| {
                let terrain = terrain.as_ref().and_then(Weak::upgrade);
                shared.make(terrain.as_deref(), &dimension, map, from)
            }
        };
        set_map_maker(Some((dimension, Rc::new(maker))));
    }
    /// Forgets the tags' structures: the data packs changed.
    pub(in crate::game) fn forget_map_targets(&self) {
        self.maps.roll.targets.borrow_mut().clear();
    }
    /// Stores the data of the maps the last rolls made (`MapItem.applyNewSavedData`: tracking,
    /// unlimited tracking) and draws their preview.
    pub(in crate::game) fn register_rolled_maps(&mut self) {
        if self.maps.roll.made.borrow().is_empty() {
            return;
        }
        for made in self.maps.roll.made.take() {
            let (x, z) = (f64::from(made.at[0]), f64::from(made.at[2]));
            let mut data = MapData::fresh(x, z, made.zoom, &made.dimension);
            data.unlimited = true;
            self.maps.data.insert(made.id, data);
            self.map_created(made.id);
            self.render_biome_preview(made.id);
        }
    }
}
