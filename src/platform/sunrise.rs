// What Sunrise's mod API asks differently from Horizon's, for the code both share: compiled in
// mod/src/platform/horizon.rs's place in the Sunrise package (tools/make_sunrise.py). It lives
// outside mod/ so the Horizon package doesn't carry it. The same names as
// that file; keep the two in step.

use crate::vault::{gate_facing, GatePlacement};
use mod_api::*;
use std::sync::{Arc, OnceLock};

/// Where a menu screen draws a slot: Sunrise takes its corner and an optional empty-slot icon.
pub type Slot = ScreenSlot;

pub fn slot(at: [f32; 2]) -> Slot {
    ScreenSlot { position: at, no_item_icon: None }
}

/// The stack a quick move is about, as the hook hands it.
pub type QuickStack = Option<ItemStack>;

/// The stack a quick move is about: Sunrise's slot may be empty.
pub fn quick_stack(stack: &mut Option<ItemStack>) -> Option<&mut ItemStack> {
    stack.as_mut()
}

/// A random draw below a bound (`next_int_bound`).
pub fn below(drawn: i32) -> i32 {
    drawn
}

/// The menu type a container opened or closed with.
pub fn opened_menu<'a>(event: &PlayerContainerOpenEvent<'a>) -> &'a str {
    event.menu_type
}

pub fn closed_menu<'a>(event: &PlayerContainerCloseEvent<'a>) -> &'a str {
    event.menu_type
}

/// Registrations only one of the two needs. Sunrise registers each menu's screen with a factory,
/// and has every attachment the mod uses declared, with whether it syncs to clients.
pub fn register(r: &mut dyn Registrar, s: &Arc<crate::State>) {
    let work = AttachmentDescriptor::new("occultism:work", crate::workers::new_work)
        .serialize(AttachmentCodec::new(|w, _| crate::workers::encode(w).map(Some), |c, _| crate::workers::decode(c)));
    let look = AttachmentDescriptor::new("occultism:look", String::new)
        .serialize(AttachmentCodec::new(|j, _| crate::workers::encode_look(j).map(Some), |c, _| crate::workers::decode_look(c)))
        .sync(AttachmentSyncCodec::new(|j, _, _| crate::workers::encode_look(j).map(Some), |c, _| crate::workers::decode_look(c)));
    if let (Ok(work), Ok(look)) = (r.register_attachment_type(work), r.register_attachment_type(look)) {
        let _ = KEYS.set(Keys { work, look });
    }
    let _ = r.register_menu_screen(
        crate::mineshaft::MENU,
        Arc::new(|_: &dyn ClientHost, _: MenuScreenOpen<'_>| {
            Some(MenuScreen::new(crate::mineshaft::screen()).with_draw(|host, frame, draw| {
                crate::mineshaft::draw_screen(host, frame.data, draw, frame.origin);
            }))
        }),
    );
    r.menu_part(crate::vault::MENU, StoreMenu(s.clone()));
    let s = s.clone();
    let _ = r.register_menu_screen(
        crate::vault::MENU,
        Arc::new(move |_: &dyn ClientHost, _: MenuScreenOpen<'_>| Some(store_screen(&s))),
    );
}

/// Whether `id` is one of the storage terminal's buttons.
fn is_button(id: i32) -> bool {
    crate::terminal::grid_click(id).is_some() || crate::terminal_ui::upgrade_click(id).is_some() || id == crate::vault::CLEAR_GRID_BUTTON
}

/// The storage terminal's buttons, which Sunrise asks the menu's Part for, each id accepted first.
struct StoreMenu(Arc<crate::State>);

#[mod_api::sunrise_part]
impl MenuPart for StoreMenu {
    fn menu_button_valid(&self, _host: &dyn Host, event: &mut MenuButtonValidEvent<'_>) -> Flow {
        if is_button(event.id) { Flow::Cancel } else { Flow::Continue }
    }

    /// An Accessor's terminal has no block entity: its buttons act on the store alone.
    fn menu_button(&self, event: &mut MenuButtonEvent<'_>) {
        let (part, c) = (crate::vault::StorePart(self.0.clone()), event.context);
        if crate::platform::with_block_entity(&mut event.subject, |host, _, entity| part.press(host, c.player, c.pos.unwrap_or_default(), c.id, Some(entity))).is_none() {
            part.press(event.subject.host(), c.player, c.pos.unwrap_or_default(), c.id, None);
        }
    }
}

/// The storage terminal of an Actuator or a stable wormhole: its tooltips in Sunrise's lines, text
/// and a colour.
fn store_screen(s: &Arc<crate::State>) -> MenuScreen {
    let (draw, click, tooltip) = (s.clone(), s.clone(), s.clone());
    MenuScreen::new(s.ui.screen())
        .with_draw(move |host, frame, batch| draw.ui.draw(host, batch, frame.origin, frame.data))
        .with_click(move |_, frame, right| click.ui.click(frame.at, right))
        .with_tooltip(move |host, frame, _, lines| {
            let mut text = Vec::new();
            tooltip.ui.tooltip(host, frame.at, frame.data, &mut text);
            lines.extend(text.into_iter().map(|l| (Text::literal(&l), 0xFFFFFFFF)));
        })
}

/// A menu screen's layout.
pub type Screen = MenuScreenLayout;

#[mod_api::sunrise_part]
impl BlockPart for GatePlacement {
    fn state_for_placement(&self, level: LevelSide, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let (LevelSide::Server(level) | LevelSide::Client(level)) = level;
        level.state_with_property(event.state, "facing", gate_facing(event.context.face)).map(Some)
    }
}

/// The paste recipes' crafting kind (paste.rs). Sunrise hands each call the game's tags, which the
/// paste recipes don't need: their items are resolved when the mod is built.
impl CraftingRecipeKind for crate::paste::PasteKind {
    type Value = crate::paste::PasteRecipe;

    fn decode(&self, json: &str) -> Result<Self::Value, String> {
        self.read(json)
    }

    fn write(&self, value: &Self::Value) -> Result<String, String> {
        self.json(value)
    }

    fn matches(&self, _context: &dyn LoopContext, value: &Self::Value, grid: CraftingGrid) -> bool {
        self.fits(value, &grid)
    }

    fn assemble(&self, _context: &dyn LoopContext, value: &Self::Value, _grid: CraftingGrid) -> Option<ItemStack> {
        self.result(value)
    }

    fn remaining_items(&self, _context: &dyn CraftingRemainders, _value: &Self::Value, grid: CraftingGrid) -> Option<Vec<Option<ItemStack>>> {
        Some(self.left(&grid))
    }
}

/// A block entity's saved data, items and menu data, as the shared code reads and edits them in a
/// tick. Sunrise lends the live entity and the host one at a time, so the tick works on this copy
/// and [`with_block_entity`] writes back what changed.
#[derive(Clone, PartialEq)]
pub struct BlockEntity<'a> {
    pub nbt: Compound,
    pub items: Vec<Option<ItemStack>>,
    pub data: Vec<i32>,
    lent: std::marker::PhantomData<&'a ()>,
}

impl BlockEntity<'_> {
    fn of(view: &BlockEntityView<'_>) -> Self {
        BlockEntity {
            nbt: view.nbt().clone(),
            items: (0..view.item_slots() as u32).map(|i| view.item_slot(i).and_then(|s| s.to_owned())).collect(),
            data: view.data_slots().to_vec(),
            lent: std::marker::PhantomData,
        }
    }

    /// Writes what changed since `before` to the live entity.
    fn write(&self, view: &mut BlockEntityView<'_>, before: &BlockEntity<'_>) {
        for (key, value) in self.nbt.iter() {
            if before.nbt.get(key) != Some(value) {
                view.set_nbt(key.clone(), Some(value.clone()));
            }
        }
        for key in before.nbt.keys() {
            if !self.nbt.contains_key(key) {
                view.set_nbt(key.clone(), None);
            }
        }
        for (slot, stack) in self.items.iter().enumerate() {
            if before.items.get(slot) != Some(stack) {
                let _ = view.set_item_slot(slot as u32, stack.clone());
            }
        }
        if self.data != before.data {
            view.set_data_slots(&self.data);
        }
    }
}

/// Runs `f` with the host, a block entity's position and a copy of its data, which is written
/// back, and the chunk marked unsaved, when `f` changed it. None when the scope lends no block
/// entity (a blockless menu, or one removed meanwhile).
pub fn with_block_entity<R>(scope: &mut BlockEntityScope<'_>, f: impl FnOnce(&mut dyn ServerHost, [i32; 3], &mut BlockEntity<'_>) -> R) -> Option<R> {
    let (pos, handle, before) = scope.with_view(|view| (view.position(), view.handle(), BlockEntity::of(&view)))?;
    let mut entity = before.clone();
    let result = f(scope.host(), pos, &mut entity);
    if entity != before {
        scope.with_view(|mut view| entity.write(&mut view, &before));
        let _ = handle.set_changed(scope.host());
    }
    Some(result)
}

/// The saved data a block entity's client copy, update tag or drawing reads.
pub fn saved<'a>(entity: &'a BlockEntityDataView<'_>) -> &'a Compound {
    entity.nbt()
}

/// Sends the block entity at `pos` to the players who see it.
pub fn sync(host: &mut dyn ServerHost, pos: [i32; 3]) {
    if let Some(entity) = here(&*host).and_then(|level| host.block_entity(level, pos)) {
        let _ = entity.sync(host);
    }
}

/// What `living_incoming_damage` is given to act on the level (the APIs name it differently).
pub type DamageHost<'a> = dyn HitHost + 'a;

/// The level in place for this hook (Horizon's host calls act on it; Sunrise's take it).
fn here(host: &dyn Host) -> Option<LevelRef> {
    host.level(host.dimension())
}

/// An entity of `kind` summoned at `at` in `dimension` from `nbt`: its entity id.
pub fn summon(host: &mut dyn ServerHost, dimension: &str, kind: &str, at: [f64; 3], nbt: Compound) -> Option<u32> {
    let level = host.level(dimension)?;
    level.summon(host, kind, at, nbt).ok().flatten().map(EntityRef::id)
}

/// Sets one property of the block at `pos` in the level in place, telling neighbours and
/// clients as Horizon's call does.
pub fn set_block_property(host: &mut dyn ServerHost, pos: [i32; 3], key: &str, value: &str) -> bool {
    let Some(level) = here(&*host) else { return false };
    level
        .set_block_property(host, pos, key, value, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS)
        .unwrap_or(false)
}

/// The loaded entity with `uuid` in the level in place.
pub fn entity_by_uuid(host: &dyn ServerHost, uuid: EntityUuid) -> Option<EntityRef> {
    here(host)?.entity_by_uuid(host, uuid)
}

/// The bytes of a pack file, the winning pack's.
pub fn resource(host: &dyn Host, pack: PackType, id: &Identifier) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut host.open_resource(pack, id).ok()??, &mut bytes).ok()?;
    Some(bytes)
}

/// A copy of what `living` holds in `hand`.
pub fn hand_item(living: LivingRef, host: &dyn Host, hand: Hand) -> Option<ItemStack> {
    living.with_hand_item(host, hand, |stack| stack.project()).flatten()
}

/// The effects on `living`.
pub fn effects(living: LivingRef, host: &dyn Host) -> Option<Vec<ActiveEffect>> {
    let mut all = Vec::new();
    let _visited = living
        .visit_effects(host, &mut |effect| {
            all.push(effect);
            std::ops::ControlFlow::Continue(())
        })
        .ok()?;
    Some(all)
}

/// A copy of what `living` wears or holds in `slot`.
pub fn equipment(living: LivingRef, host: &dyn Host, slot: EquipmentSlot) -> Option<ItemStack> {
    living.with_equipment(host, slot, |stack| stack.project()).flatten()
}

/// A copy of a dropped item's stack.
pub fn dropped_stack(item: ItemEntityRef, host: &dyn Host) -> Option<ItemStack> {
    item.with_stack(host, |stack| stack.project()).flatten()
}

/// The entities whose boxes touch the box from `min` to `max` in `level`.
pub fn entities_in(level: LevelRef, host: &dyn Host, min: [f64; 3], max: [f64; 3]) -> Option<Vec<EntityRef>> {
    let mut all = Vec::new();
    let _visited = level
        .visit_entities_in(host, min, max, &mut |entity| {
            all.push(entity);
            std::ops::ControlFlow::Continue(())
        })
        .ok()?;
    Some(all)
}

/// Copies of the stacks in `player`'s inventory.
pub fn inventory(player: PlayerRef, host: &dyn Host) -> Option<Vec<ItemStack>> {
    player.with_inventory(host, |slots| slots.iter().filter_map(|(_, stack)| stack.project()).collect())
}

/// Whether `block` is in block tag `tag`.
pub fn block_in_tag(host: &dyn Host, block: BlockKey, tag: &str) -> Option<bool> {
    let tags = host.tags();
    let key = tags.key(&Identifier::parse(tag).ok()?)?;
    block.is_in_tag(tags, key.typed())
}

/// A sound at `at` in `level` for the players near it, made by no one (Sunrise names who made it).
pub fn play_sound(host: &mut dyn ServerHost, level: LevelRef, sound: &str, at: [f64; 3], source: SoundSource, volume: f32, pitch: f32) -> bool {
    level.play_sound(host, sound, at, source, volume, pitch, None)
}

/// Puts up to `amount` of `resource` in `items` wherever it goes: how much went in.
pub fn insert_any(items: &dyn ResourceHandler<ItemResource>, host: &mut dyn ServerHost, tx: &TransactionContext, resource: &ItemResource, amount: u32) -> u32 {
    items.insert(host, tx, resource, amount).unwrap_or(0)
}

/// Puts up to `amount` of `resource` in index `index` of `items`: how much went in.
pub fn insert_at(items: &dyn ResourceHandler<ItemResource>, host: &mut dyn ServerHost, tx: &TransactionContext, index: usize, resource: &ItemResource, amount: u32) -> u32 {
    items.insert_at(host, tx, index, resource, amount).unwrap_or(0)
}

/// Takes up to `amount` of `resource` out of index `index` of `items`: how much came out.
pub fn extract_at(items: &dyn ResourceHandler<ItemResource>, host: &mut dyn ServerHost, tx: &TransactionContext, index: usize, resource: &ItemResource, amount: u32) -> u32 {
    items.extract_at(host, tx, index, resource, amount).unwrap_or(0)
}

/// The keys Sunrise issued for the attachments registered in [`register`].
struct Keys {
    work: AttachmentKey<crate::workers::Work>,
    look: AttachmentKey<String>,
}

static KEYS: OnceLock<Keys> = OnceLock::new();

/// A working spirit's work, from its Part state (its default when it has none).
pub fn work(host: &dyn Host, spirit: EntityRef) -> Option<crate::workers::Work> {
    let key = &KEYS.get()?.work;
    read_state(host, spirit, key, |w| w.cloned().unwrap_or_else(crate::workers::new_work)).ok()
}

/// A working spirit's work, only when it was given some.
pub fn work_existing(host: &dyn Host, spirit: EntityRef) -> Option<crate::workers::Work> {
    read_state(host, spirit, &KEYS.get()?.work, |w| w.cloned()).ok()?
}

/// A working spirit's work changed by `edit`.
pub fn edit_work<R>(host: &mut dyn ServerHost, spirit: EntityRef, edit: impl FnOnce(&mut crate::workers::Work) -> R) -> Option<R> {
    edit_part_state(host, spirit, &KEYS.get()?.work, |_, _, w| edit(w)).ok()
}

/// The clients that see `spirit` draw it for `job`.
pub fn show_look(host: &mut dyn ServerHost, spirit: EntityRef, job: &str) {
    let Some(keys) = KEYS.get() else { return };
    let holder = Holder::Entity(spirit.id());
    if keys.look.get_existing(host, holder, |j| j.map(String::as_str) != Some(job)).unwrap_or(true) {
        let _ = keys.look.set(host, holder, job.to_string());
    }
}

/// The jobs of the foliots this client sees, by entity id.
pub fn seen_looks(host: &dyn Host) -> std::collections::HashMap<u32, String> {
    let mut seen = std::collections::HashMap::new();
    let (Some(keys), Ok(scope)) = (KEYS.get(), host.attachment_read_scope()) else { return seen };
    let Ok(query) = host.query(&keys.look) else { return seen };
    let mut rows = query.iter();
    while let Ok(Some(row)) = rows.try_next() {
        if let AttachmentHolder::Entity(entity) = row.holder
            && let Ok(job) = row.with_value(scope, String::clone)
        {
            seen.insert(entity.id(), job);
        }
    }
    seen
}

/// The item data components the mod declares.
pub fn component_types(event: &mut ComponentTypesEvent<'_>, ids: &[&str]) {
    for id in ids {
        event.register(ComponentType::new(*id));
    }
}

/// The model layers the mod adds.
pub fn layers(event: &mut RegisterLayerDefinitionsEvent<'_>, layers: Vec<(String, LayerDefinition)>) {
    for (name, layer) in layers {
        event.register(name, move || layer.clone());
    }
}

/// The id of the entity joining a level.
pub fn joining(event: &EntityJoinLevelEvent<'_>) -> u32 {
    event.subject.id()
}

/// The names of an item, a block and an entity type.
pub fn item_name(host: &dyn Host, item: ItemKey) -> String {
    item.id(host).unwrap_or_default().to_string()
}

pub fn block_name(host: &dyn Host, block: BlockKey) -> String {
    block.id(host).unwrap_or_default().to_string()
}

pub fn entity_type_name(host: &dyn Host, kind: EntityTypeKey) -> String {
    kind.id(host).map(|n| n.as_str().to_string()).unwrap_or_default()
}

/// The stack an item tooltip is for.
pub fn tooltip_stack(event: &ItemTooltipEvent<'_>) -> Option<ItemStack> {
    event.stack.project()
}

/// A line added to an item tooltip.
pub fn tooltip_line(event: &mut ItemTooltipEvent<'_>, line: Text, colour: u32) {
    let _ = event.lines.push(line, colour);
}

/// The player a container closed for.
pub fn closed_by(event: &PlayerContainerCloseEvent<'_>) -> u128 {
    event.player.uuid()
}

/// A loot table's drops, as the shared code edits them: a copy, written back when it changed.
pub fn with_drops(drops: &mut HookList<'_, ItemStack, StackWriteError>, edit: impl FnOnce(&mut Vec<ItemStack>)) {
    let before: Vec<ItemStack> = drops.iter().collect();
    let mut after = before.clone();
    edit(&mut after);
    if after != before {
        drops.clear();
        for stack in after {
            let _ = drops.push(stack);
        }
    }
}

/// An effect's name.
pub fn effect_name(host: &dyn Host, effect: EffectKey) -> String {
    effect.id(host).unwrap_or_default().to_string()
}

/// An entity's scoreboard tags.
pub fn entity_tags(entity: EntityRef, host: &dyn Host) -> Option<Vec<String>> {
    Some(entity.tags(host)?.iter_utf16().map(String::from_utf16_lossy).collect())
}

/// Whether `item` is in item tag `tag`.
pub fn item_in_tag(host: &dyn Host, item: ItemKey, tag: &str) -> Option<bool> {
    let tags = host.tags();
    tags.is_in_tag(item, tags.key(&Identifier::parse(tag).ok()?)?.typed())
}

/// The last value block property `property` of `block` can take (its highest, for a number).
pub fn last_value(host: &dyn Host, block: BlockKey, property: &str) -> Option<String> {
    host.block_states().definition(block)?.iter().find(|p| p.name == property)?.values.last().cloned()
}

/// Replaces a dropped item's stack.
pub fn set_dropped_stack(item: ItemEntityRef, host: &mut dyn ServerHost, stack: ItemStack) -> bool {
    item.set_stack(host, Some(stack)).is_ok()
}

/// Breaks the block at `pos` as the game would, dropping its loot (for `tool`) when `drop` is
/// set. No entity breaks it.
pub fn destroy_block(level: LevelRef, host: &mut dyn ServerHost, pos: [i32; 3], drop: bool, tool: Option<&ItemStack>, effects: bool) -> bool {
    level.destroy_block(host, pos, drop, tool, None, effects).is_ok()
}

/// Sets item data component `component` of the stack at `place`. Whether it changed.
pub fn set_component(place: &ItemPlace, host: &mut dyn ServerHost, tx: &TransactionContext, component: &'static str, value: Tag) -> bool {
    place
        .edit(host, tx, |s| {
            let _ = s.set(&crate::game::Nbt(component), value);
        })
        .is_ok()
}

/// Runs `paint` with what it draws cut to `rect` (`[x, y, w, h]`).
pub fn clipped(draw: &mut dyn DrawContext, rect: [f32; 4], paint: &mut dyn FnMut(&mut dyn DrawContext)) {
    let _ = draw.with_scissor(rect, paint);
}

/// The stack an inventory tick is for: a copy of what its place holds.
pub fn ticking_stack(host: &mut dyn ServerHost, event: &InventoryTickEvent<'_>) -> Option<ItemStack> {
    event.place.resource(host)?.to_stack(1)
}

/// The key of a working spirit's work, which [`register`] registered before any Part needs it.
pub fn work_key() -> &'static AttachmentKey<crate::workers::Work> {
    &KEYS.get().expect("occultism:work is registered with the mod").work
}

/// `ServerLevel.mayInteract`, as far as this SDK can tell it: the world border (Sunrise's mod API
/// has no spawn-protection check yet, sunrise-org/sunrise#8009).
pub fn may_interact(_player: PlayerRef, host: &dyn Host, pos: [i32; 3]) -> Option<bool> {
    let border = here(host)?.world_border(host)?;
    Some(crate::ritual::inside_border(border, pos))
}

/// Whether ritual satchels build circles: not until spawn protection can be checked per block.
pub const SATCHEL_BUILDS: bool = false;

/// The mod's id, as its manifest names it: what its own screens are opened and known by.
pub const MOD_ID: &str = "occultism";
