use crate::entity::{Furniture, FurnitureKind};
use crate::item::{Inventory, Item, Resource, Tool, ToolKind};

#[derive(Clone, Debug)]
pub struct Recipe {
    pub result: Item,
    pub costs: Vec<(Resource, i32)>,
    /// Whether the player could afford it at the last check.
    pub can_craft: bool,
}

impl Recipe {
    fn new(result: Item, costs: &[(Resource, i32)]) -> Self {
        Recipe { result, costs: costs.to_vec(), can_craft: false }
    }

    pub fn check(&mut self, inventory: &Inventory) {
        self.can_craft = self.costs.iter().all(|&(r, n)| inventory.count_resource(r) >= n);
    }

    pub fn craft(&self, inventory: &mut Inventory) {
        for &(resource, n) in &self.costs {
            inventory.remove_resource(resource, n);
        }
        inventory.insert(0, self.result.clone());
    }
}

/// The recipes offered by a piece of furniture.
pub fn recipes(station: FurnitureKind) -> Vec<Recipe> {
    use Resource::*;
    let furniture =
        |kind, costs: &[_]| Recipe::new(Item::Furniture(Furniture::new(kind)), costs);
    let smelt = |r, costs: &[_]| Recipe::new(Item::Resource(r, 1), costs);

    match station {
        FurnitureKind::Workbench => {
            let mut list = vec![
                furniture(FurnitureKind::Lantern, &[(Wood, 5), (Slime, 10), (Glass, 4)]),
                furniture(FurnitureKind::Oven, &[(Stone, 15)]),
                furniture(FurnitureKind::Furnace, &[(Stone, 20)]),
                furniture(FurnitureKind::Workbench, &[(Wood, 20)]),
                furniture(FurnitureKind::Chest, &[(Wood, 20)]),
                furniture(FurnitureKind::Anvil, &[(IronIngot, 5)]),
            ];
            list.extend(tools(0, &[(Wood, 5)]));
            list.extend(tools(1, &[(Wood, 5), (Stone, 5)]));
            list
        }
        FurnitureKind::Anvil => {
            let mut list = tools(2, &[(Wood, 5), (IronIngot, 5)]);
            list.extend(tools(3, &[(Wood, 5), (GoldIngot, 5)]));
            list.extend(tools(4, &[(Wood, 5), (Gem, 50)]));
            list
        }
        FurnitureKind::Furnace => vec![
            smelt(IronIngot, &[(IronOre, 4), (Coal, 1)]),
            smelt(GoldIngot, &[(GoldOre, 4), (Coal, 1)]),
            smelt(Glass, &[(Sand, 4), (Coal, 1)]),
        ],
        FurnitureKind::Oven => vec![smelt(Bread, &[(Wheat, 4)])],
        FurnitureKind::Chest | FurnitureKind::Lantern => vec![],
    }
}

fn tools(level: i32, costs: &[(Resource, i32)]) -> Vec<Recipe> {
    use ToolKind::*;
    [Sword, Axe, Hoe, Pickaxe, Shovel]
        .into_iter()
        .map(|kind| Recipe::new(Item::Tool(Tool { kind, level }), costs))
        .collect()
}
