// What Horizon's mod API asks differently from Sunrise's, for the code both share. The Sunrise
// package (tools/make_sunrise.py) compiles sunrise/platform.rs (at the repository's root, outside
// the Horizon package) in this file's place: each has the
// same names, so the rest of the port is one source. Keep the two in step.

use crate::vault::{gate_facing, GatePlacement};
use mod_api::*;
use std::sync::Arc;

/// A menu screen's layout.
pub type Screen = mod_api::Screen;

/// Where a menu screen draws a slot: Horizon takes its top-left corner.
pub type Slot = [f32; 2];

pub fn slot(at: [f32; 2]) -> Slot {
    at
}

/// The stack a quick move is about, as the hook hands it.
pub type QuickStack = ItemStack;

/// The stack a quick move is about. On Horizon it is always there (a slot holds at least one).
pub fn quick_stack(stack: &mut ItemStack) -> Option<&mut ItemStack> {
    Some(stack)
}

/// An attachment snapshot.
pub fn batch(batch: AttachmentBatch) -> Option<AttachmentBatch> {
    Some(batch)
}

/// A random draw below a bound (`next_int_bound`), 0 for a bound it refuses.
pub fn below<E>(drawn: Result<i32, E>) -> i32 {
    drawn.unwrap_or(0)
}

/// The menu type a container opened or closed with.
pub fn opened_menu<'a>(event: &PlayerContainerOpenEvent<'a>) -> &'a str {
    event.menu
}

pub fn closed_menu<'a>(event: &PlayerContainerCloseEvent<'a>) -> &'a str {
    event.menu
}

/// Registrations only one of the two needs. Horizon asks the block entities' Parts for their
/// screens, which they answer themselves.
pub fn register(_r: &mut dyn Registrar, _s: &Arc<crate::State>) {}

#[mod_api::horizon_part]
impl BlockPart for GatePlacement {
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        level.state_with_property(event.state, "facing", gate_facing(event.context.face)).map(Some)
    }
}

/// The paste recipes' crafting kind (paste.rs).
impl CraftingRecipeKind for crate::paste::PasteKind {
    type Value = crate::paste::PasteRecipe;

    fn codec(&self) -> Option<CraftingRecipeCodec<Self::Value>> {
        Some(CraftingRecipeCodec::wire())
    }

    fn decode(&self, json: &str) -> Result<Self::Value, String> {
        self.read(json)
    }

    fn write(&self, value: &Self::Value) -> Result<String, String> {
        self.json(value)
    }

    fn matches(&self, value: &Self::Value, grid: CraftingGrid) -> bool {
        self.fits(value, &grid)
    }

    fn assemble(&self, value: &Self::Value, _grid: CraftingGrid) -> Option<ItemStack> {
        self.result(value)
    }

    fn remaining_items(&self, _value: &Self::Value, grid: CraftingGrid) -> Option<Vec<Option<ItemStack>>> {
        Some(self.left(&grid))
    }
}

/// What `living_incoming_damage` is given to act on the level (the APIs name it differently).
pub type DamageHost<'a> = dyn LevelRandomHost + 'a;

/// An entity of `kind` summoned at `at` in `dimension` from `nbt`: its entity id.
pub fn summon(host: &mut dyn ServerHost, dimension: &str, kind: &str, at: [f64; 3], nbt: Compound) -> Option<u32> {
    host.summon(dimension, kind, at, nbt)
}

/// Sets one property of the block at `pos` in the level in place.
pub fn set_block_property(host: &mut dyn ServerHost, pos: [i32; 3], key: &str, value: &str) -> bool {
    host.set_block_property(pos, key, value)
}

/// The loaded entity with `uuid` in the level in place.
pub fn entity_by_uuid(host: &dyn ServerHost, uuid: EntityUuid) -> Option<EntityRef> {
    host.entity_by_uuid(uuid)
}

/// The bytes of a pack file, the winning pack's.
pub fn resource(host: &dyn Host, pack: PackType, id: &Identifier) -> Option<Vec<u8>> {
    host.resource(pack, id)
}

/// A copy of what `living` holds in `hand`.
pub fn hand_item(living: LivingRef, host: &dyn Host, hand: Hand) -> Option<ItemStack> {
    living.hand_item(host, hand)
}

/// The effects on `living`.
pub fn effects(living: LivingRef, host: &dyn Host) -> Option<Vec<ActiveEffect>> {
    living.effects(host)
}

/// A copy of what `living` wears or holds in `slot`.
pub fn equipment(living: LivingRef, host: &dyn Host, slot: EquipmentSlot) -> Option<ItemStack> {
    living.equipment(host, slot)
}

/// A copy of a dropped item's stack.
pub fn dropped_stack(item: ItemEntityRef, host: &dyn Host) -> Option<ItemStack> {
    item.stack(host)
}

/// The entities whose boxes touch the box from `min` to `max` in `level`.
pub fn entities_in(level: LevelRef, host: &dyn Host, min: [f64; 3], max: [f64; 3]) -> Option<Vec<EntityRef>> {
    level.entities_in(host, min, max)
}

/// Copies of the stacks in `player`'s inventory.
pub fn inventory(player: PlayerRef, host: &dyn Host) -> Option<Vec<ItemStack>> {
    player.inventory(host)
}

/// Whether `block` is in block tag `tag`.
pub fn block_in_tag(host: &dyn Host, block: BlockKey, tag: &str) -> Option<bool> {
    host.block_in_tag(block, tag)
}

/// A sound at `at` in `level` for the players near it, made by no one.
pub fn play_sound(host: &mut dyn ServerHost, level: LevelRef, sound: &str, at: [f64; 3], source: SoundSource, volume: f32, pitch: f32) -> bool {
    level.play_sound(host, sound, at, source, volume, pitch)
}

/// Puts up to `amount` of `resource` in `items` wherever it goes: how much went in.
pub fn insert_any(items: &dyn ResourceHandler<ItemResource>, host: &mut dyn ServerHost, tx: &Transaction, resource: &ItemResource, amount: u32) -> u32 {
    items.insert_any(host, tx, resource, amount)
}

/// Puts up to `amount` of `resource` in index `index` of `items`: how much went in.
pub fn insert_at(items: &dyn ResourceHandler<ItemResource>, host: &mut dyn ServerHost, tx: &Transaction, index: usize, resource: &ItemResource, amount: u32) -> u32 {
    items.insert(host, tx, index, resource, amount)
}

/// Takes up to `amount` of `resource` out of index `index` of `items`: how much came out.
pub fn extract_at(items: &dyn ResourceHandler<ItemResource>, host: &mut dyn ServerHost, tx: &Transaction, index: usize, resource: &ItemResource, amount: u32) -> u32 {
    items.extract(host, tx, index, resource, amount)
}

/// A block entity's saved data, items and menu data, as the shared code reads and edits them in a
/// tick: Horizon lends the live entity itself.
pub type BlockEntity<'a> = ModBlockEntityView<'a>;

/// Runs `f` with the host, a block entity's position and its data. On Horizon a hook hands them
/// over together.
pub fn with_block_entity<R>(host: &mut dyn ServerHost, pos: [i32; 3], entity: &mut BlockEntity<'_>, f: impl FnOnce(&mut dyn ServerHost, [i32; 3], &mut BlockEntity<'_>) -> R) -> Option<R> {
    Some(f(host, pos, entity))
}

/// The saved data a block entity's client copy, update tag or drawing reads.
pub fn saved(entity: &ModBlockEntity) -> &Compound {
    &entity.nbt
}

/// Sends the block entity at `pos` to the players who see it.
pub fn sync(host: &mut dyn ServerHost, pos: [i32; 3]) {
    host.block_entity_sync(pos);
}

/// A working spirit's work, from its Part state (its default when it has none).
pub fn work(host: &dyn Host, spirit: EntityRef) -> Option<crate::workers::Work> {
    crate::workers::WorkerPart::state(host, spirit).ok()
}

/// A working spirit's work, only when it was given some.
pub fn work_existing(host: &dyn Host, spirit: EntityRef) -> Option<crate::workers::Work> {
    crate::workers::WorkerPart::state_existing(host, spirit).ok()?
}

/// A working spirit's work changed by `edit`.
pub fn edit_work<R>(host: &mut dyn ServerHost, spirit: EntityRef, edit: impl FnOnce(&mut crate::workers::Work) -> R) -> Option<R> {
    crate::workers::WorkerPart::edit_state(host, spirit, |_, w| edit(w)).ok()
}

/// The clients that see `spirit` draw it for `job`.
pub fn show_look(host: &mut dyn ServerHost, spirit: EntityRef, job: &str) {
    let look = &crate::workers::LOOK;
    let holder = Holder::Entity(spirit.id());
    if look.get_existing(host.attachments(), holder).ok().flatten().as_deref() != Some(job) {
        let _ = look.set(host.attachments(), holder, job.to_string());
    }
}

/// The jobs of the foliots this client sees, by entity id.
pub fn seen_looks(host: &dyn Host) -> std::collections::HashMap<u32, String> {
    let look = &crate::workers::LOOK;
    let Some(batch) = batch(host.attachment_query(look.namespace, look.name)) else { return Default::default() };
    let Ok(query) = batch.query(look) else { return Default::default() };
    query
        .iter()
        .filter_map(|row| {
            let row = row.ok()?;
            let AttachmentHolder::Entity(entity) = row.holder else { return None };
            Some((entity.id(), row.value.clone()))
        })
        .collect()
}

/// The item data components the mod declares.
pub fn component_types(event: &mut ComponentTypesEvent<'_>, ids: &[&str]) {
    event.types.extend(ids.iter().map(|id| id.to_string()));
}

/// The model layers the mod adds.
pub fn layers(event: &mut RegisterLayerDefinitionsEvent<'_>, layers: Vec<(String, LayerDefinition)>) {
    event.layers.extend(layers);
}

/// The id of the entity joining a level.
pub fn joining(event: &EntityJoinLevelEvent<'_>) -> u32 {
    event.entity
}

/// The names of an item, a block and an entity type.
pub fn item_name(host: &dyn Host, item: ItemKey) -> String {
    item.id(host)
}

pub fn block_name(host: &dyn Host, block: BlockKey) -> String {
    block.id(host)
}

pub fn entity_type_name(host: &dyn Host, kind: EntityTypeKey) -> String {
    kind.id(host)
}

/// The stack an item tooltip is for.
pub fn tooltip_stack(event: &ItemTooltipEvent<'_>) -> Option<ItemStack> {
    Some(event.stack.clone())
}

/// A line added to an item tooltip.
pub fn tooltip_line(event: &mut ItemTooltipEvent<'_>, line: Text, colour: u32) {
    event.lines.push((line, colour));
}

/// The player a container closed for.
pub fn closed_by(event: &PlayerContainerCloseEvent<'_>) -> u128 {
    event.player
}

/// A loot table's drops, as the shared code edits them.
pub fn with_drops(drops: &mut Vec<ItemStack>, edit: impl FnOnce(&mut Vec<ItemStack>)) {
    edit(drops)
}

/// An effect's name.
pub fn effect_name(host: &dyn Host, effect: EffectKey) -> String {
    effect.id(host)
}

/// An entity's scoreboard tags.
pub fn entity_tags(entity: EntityRef, host: &dyn Host) -> Option<Vec<String>> {
    entity.tags(host)
}

/// Whether `item` is in item tag `tag`.
pub fn item_in_tag(host: &dyn Host, item: ItemKey, tag: &str) -> Option<bool> {
    let tags = host.tags();
    tags.is_in_tag(item, tags.key(&Identifier::parse(tag).ok()?)?)
}

/// The last value block property `property` of `block` can take (its highest, for a number).
pub fn last_value(host: &dyn Host, block: BlockKey, property: &str) -> Option<String> {
    host.block_states().definition(block)?.into_iter().find(|p| p.name == property)?.values.last().cloned()
}

/// Replaces a dropped item's stack.
pub fn set_dropped_stack(item: ItemEntityRef, host: &mut dyn ServerHost, stack: ItemStack) -> bool {
    item.set_stack(host, stack).is_ok()
}

/// Breaks the block at `pos` as the game would, dropping its loot (for `tool`) when `drop` is set.
pub fn destroy_block(level: LevelRef, host: &mut dyn ServerHost, pos: [i32; 3], drop: bool, tool: Option<&ItemStack>, effects: bool) -> bool {
    level.destroy_block(host, pos, drop, tool, effects).is_ok()
}

/// Sets item data component `component` of the stack at `place`. Whether it changed.
pub fn set_component(place: &ItemPlace, host: &mut dyn ServerHost, tx: &Transaction, component: &'static str, value: Tag) -> bool {
    place.edit(host, tx, |s| {
        let _ = s.set(&crate::game::Nbt(component), value);
    })
}

/// Runs `paint` with what it draws cut to `rect` (`[x, y, w, h]`); unclipped when the clip is
/// refused.
pub fn clipped(draw: &mut dyn DrawContext, rect: [f32; 4], paint: &mut dyn FnMut(&mut dyn DrawContext)) {
    let pushed = draw.push_clip(rect).is_ok();
    paint(&mut *draw);
    if pushed {
        let _ = draw.pop_clip();
    }
}

/// The stack an inventory tick is for.
pub fn ticking_stack(_host: &mut dyn ServerHost, event: &InventoryTickEvent<'_>) -> Option<ItemStack> {
    Some(event.stack.clone())
}

/// `ServerLevel.mayInteract`: whether `player` may change the block at `pos` in the level in
/// place (spawn protection and the world border).
pub fn may_interact(player: PlayerRef, host: &dyn Host, pos: [i32; 3]) -> Option<bool> {
    player.may_interact(host, pos)
}

/// Whether ritual satchels build circles: each block they write is checked with [`may_interact`].
pub const SATCHEL_BUILDS: bool = true;

/// The mod's id, as its manifest names it: what its own screens are opened and known by.
pub const MOD_ID: &str = "occultism_horizon";
