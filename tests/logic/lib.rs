// Tests of the port's pure rules, compiled by path so they run without Horizon. Expected values
// come from Occultism's own numbers (its config defaults and recipe files), worked out by hand, not
// from the code under test.
#[path = "../../mod/src/logic.rs"]
pub mod logic;

#[cfg(test)]
mod tests {
    use super::logic::*;

    fn trade(trader: &str, input: &str, result: &str, count: u32, weight: u32) -> Trade {
        Trade { trader: trader.into(), inputs: vec![input.into()], result: result.into(), count, weight }
    }

    /// A trader works a round of its time, then trades up to its round's count, each by weight.
    #[test]
    fn a_trader_trades_a_round_at_a_time_by_weight() {
        let trades = vec![
            trade("occultism:trader_otherstone", "minecraft:stone", "occultism:otherstone", 2, 1),
            trade("occultism:gambler", "minecraft:diamond", "minecraft:gold_nugget", 1, 8),
            trade("occultism:gambler", "minecraft:diamond", "minecraft:emerald", 1, 1),
        ];
        assert!(tradable(&trades, "occultism:trader_otherstone", "minecraft:stone"));
        assert!(!tradable(&trades, "occultism:gambler", "minecraft:stone"));
        let mut timer = 0;
        let stone = "occultism:trader_otherstone";
        for t in 1..10 {
            assert_eq!(trade_step(&mut timer, Some(("minecraft:stone", 6)), &trades, stone, 10, 4, |_| 0), TradeStep::Working { timer: t });
        }
        let done = trade_step(&mut timer, Some(("minecraft:stone", 6)), &trades, stone, 10, 4, |_| 0);
        assert_eq!(done, TradeStep::Done { used: 4, results: vec![("occultism:otherstone".into(), 2); 4] });
        // Fewer than a round's count: all of them.
        for _ in 1..10 {
            trade_step(&mut timer, Some(("minecraft:stone", 2)), &trades, stone, 10, 4, |_| 0);
        }
        assert!(matches!(trade_step(&mut timer, Some(("minecraft:stone", 2)), &trades, stone, 10, 4, |_| 0), TradeStep::Done { used: 2, .. }));
        // By weight: 0..8 is the nugget, 8 the emerald.
        let mut rolls = [0, 7, 8].into_iter();
        let mut t = 0;
        let got = trade_step(&mut t, Some(("minecraft:diamond", 3)), &trades, "occultism:gambler", 1, 16, |n| {
            assert_eq!(n, 9);
            rolls.next().unwrap()
        });
        let names: Vec<_> = match got { TradeStep::Done { results, .. } => results.into_iter().map(|r| r.0).collect(), _ => vec![] };
        assert_eq!(names, ["minecraft:gold_nugget", "minecraft:gold_nugget", "minecraft:emerald"]);
        // Nothing it trades, or empty hands.
        assert_eq!(trade_step(&mut t, Some(("minecraft:dirt", 1)), &trades, stone, 10, 4, |_| 0), TradeStep::NoTrade);
        assert_eq!(trade_step(&mut t, None, &trades, stone, 10, 4, |_| 0), TradeStep::Idle);
    }

    /// Time magic ends at the next dawn or nightfall, reached evenly over the casting.
    #[test]
    fn time_magic_eases_the_clock_to_the_next_dawn_or_nightfall() {
        assert_eq!(next_time_of_day(6000, DAWN), 24000);
        assert_eq!(next_time_of_day(0, DAWN), 24000);
        assert_eq!(next_time_of_day(23999, DAWN), 24000);
        assert_eq!(next_time_of_day(6000, NIGHTFALL), 13000);
        assert_eq!(next_time_of_day(13000, NIGHTFALL), 37000);
        assert_eq!(next_time_of_day(50000, NIGHTFALL), 61000);
        // Five seconds of casting: a fifth of the way, then the rest, never past the target.
        assert_eq!(time_step(6000, 24000, 100), 6180);
        assert_eq!(time_step(23990, 24000, 1), 24000);
        assert_eq!(time_step(24000, 24000, 5), 24000);
        let (mut now, target) = (6000, 24000);
        for done in 1..=100 {
            now = time_step(now, target, 100 - done + 1);
        }
        assert_eq!(now, target);
    }

    /// occultism:crushing/iron_dust_from_raw: raw iron -> 2 iron dust, default time.
    fn raw_iron() -> CrushingRecipe {
        CrushingRecipe {
            id: "occultism:crushing/iron_dust_from_raw".into(),
            inputs: vec!["minecraft:raw_iron".into()],
            result: "occultism:iron_dust".into(),
            count: 2,
            time: DEFAULT_CRUSHING_TIME,
            min_tier: -1,
            max_tier: -1,
            ignore_multiplier: false,
        }
    }

    /// occultism:crushing/iron_dust_from_ingot: ingot -> 1 dust, multiplier ignored.
    fn iron_ingot() -> CrushingRecipe {
        CrushingRecipe {
            id: "occultism:crushing/iron_dust_from_ingot".into(),
            inputs: vec!["minecraft:iron_ingot".into()],
            result: "occultism:iron_dust".into(),
            count: 1,
            time: DEFAULT_CRUSHING_TIME,
            min_tier: -1,
            max_tier: -1,
            ignore_multiplier: true,
        }
    }

    /// occultism:crushing/ice_dust: ice -> 1 crushed ice, from the djinni's rank up, multiplier ignored.
    fn ice() -> CrushingRecipe {
        CrushingRecipe {
            id: "occultism:crushing/ice_dust".into(),
            inputs: vec!["minecraft:ice".into()],
            result: "occultism:crushed_ice".into(),
            count: 1,
            time: DEFAULT_CRUSHING_TIME,
            min_tier: 2,
            max_tier: -1,
            ignore_multiplier: true,
        }
    }

    /// Ticks a crusher holding `held` until it finishes an operation: how many it took, and what it made.
    fn until_done(state: &mut Crushing, held: (&str, u32), recipes: &[CrushingRecipe], tier: Tier) -> (u32, u32, String, u32) {
        for n in 1..=10_000 {
            if let Step::Done { used, result, produced } = crush_step(state, Some(held), recipes, Job::Crusher, tier) {
                return (n, used, result, produced);
            }
        }
        panic!("never finished");
    }

    // Occultism's crusher: Foliot time x2.0 out x1.0, Djinni x1.0/x1.5, Afrit x0.5/x2.0,
    // Marid x0.3/x3.0, on raw iron's 200 ticks and 2 dust.
    #[test]
    fn each_tier_takes_occultisms_time_and_gives_its_yield() {
        // 200*2.0=400; 200*1.0=200; 200*0.5=100; 200*0.3f is 60.000004 in Java's float math, so
        // the counter has to reach 61 before it passes. 2 dust times 1.0, 1.5, 2.0 and 3.0.
        let expected = [(Tier::Foliot, 400, 2), (Tier::Djinni, 200, 3), (Tier::Afrit, 100, 4), (Tier::Marid, 61, 6)];
        for (tier, ticks, dust) in expected {
            let mut state = Crushing::default();
            let done = until_done(&mut state, ("minecraft:raw_iron", 8), &[raw_iron()], tier);
            assert_eq!(done, (ticks, 1, "occultism:iron_dust".to_string(), dust), "{tier:?}");
        }
    }

    #[test]
    fn ingot_recipes_ignore_the_output_multiplier() {
        let mut state = Crushing::default();
        let (_, used, _, produced) = until_done(&mut state, ("minecraft:iron_ingot", 3), &[iron_ingot()], Tier::Marid);
        assert_eq!((used, produced), (1, 1));
    }

    #[test]
    fn tier_bounds_filter_what_a_crusher_takes() {
        let recipes = [raw_iron(), ice()];
        assert!(crushable(&recipes, "minecraft:raw_iron", Tier::Foliot));
        assert!(!crushable(&recipes, "minecraft:ice", Tier::Foliot));
        assert!(crushable(&recipes, "minecraft:ice", Tier::Djinni));
        assert!(!crushable(&recipes, "minecraft:dirt", Tier::Marid));
    }

    #[test]
    fn what_has_no_recipe_at_its_rank_is_dropped() {
        let mut state = Crushing::default();
        assert_eq!(crush_step(&mut state, Some(("minecraft:ice", 1)), &[ice()], Job::Crusher, Tier::Foliot), Step::NoRecipe);
        assert_eq!(state, Crushing::default());
    }

    #[test]
    fn an_empty_hand_does_nothing_and_forgets_its_recipe() {
        let mut state = Crushing::default();
        assert_eq!(crush_step(&mut state, None, &[raw_iron()], Job::Crusher, Tier::Djinni), Step::Idle);
        crush_step(&mut state, Some(("minecraft:raw_iron", 1)), &[raw_iron()], Job::Crusher, Tier::Djinni);
        assert!(state.recipe.is_some());
        assert_eq!(crush_step(&mut state, None, &[raw_iron()], Job::Crusher, Tier::Djinni), Step::Idle);
        assert_eq!(state.recipe, None);
    }

    #[test]
    fn swapping_what_it_holds_starts_over() {
        let recipes = [raw_iron(), iron_ingot()];
        let mut state = Crushing::default();
        for _ in 0..150 {
            crush_step(&mut state, Some(("minecraft:raw_iron", 4)), &recipes, Job::Crusher, Tier::Djinni);
        }
        assert_eq!(state.timer, 150);
        // The ingot doesn't match the cached recipe: the recipe is dropped, then found anew.
        assert_eq!(crush_step(&mut state, Some(("minecraft:iron_ingot", 4)), &recipes, Job::Crusher, Tier::Djinni), Step::Idle);
        assert_eq!(crush_step(&mut state, Some(("minecraft:iron_ingot", 4)), &recipes, Job::Crusher, Tier::Djinni), Step::Working { timer: 1, total: 200 });
    }

    // Occultism's smelter: no output multiplier, cooking time x1.0, x0.5, x0.1, x0.01; on iron
    // ore's 200 ticks: 200, 100, 20, and 2 (200 * 0.01f is 2.0 in Java's float math).
    #[test]
    fn a_smelter_takes_its_ranks_time_and_never_multiplies() {
        let iron = CrushingRecipe { id: "minecraft:iron_ingot_from_smelting_iron_ore".into(), inputs: vec!["minecraft:iron_ore".into()],
            result: "minecraft:iron_ingot".into(), count: 1, time: 200, min_tier: -1, max_tier: -1, ignore_multiplier: false };
        for (tier, ticks) in [(Tier::Foliot, 200), (Tier::Djinni, 100), (Tier::Afrit, 20), (Tier::Marid, 2)] {
            assert_eq!((iron.ticks(Job::Smelter, tier), iron.result_count(Job::Smelter, tier, 1)), (ticks, 1), "{tier:?}");
        }
    }

    // Occultism's crystallizer: time x1.0, x0.5, x0.3, x0.1, output x1, x1.5, x2, x3. In Java's float
    // math 200 * 0.3f is just over 60 (61 ticks) and 200 * 0.1f is 20.0 exactly (20 ticks).
    #[test]
    fn a_crystallizer_takes_its_ranks_time_and_yield() {
        let quartz = CrushingRecipe { id: "occultism:crystallize/quartz_from_dust".into(), inputs: vec!["occultism:quartz_dust".into()],
            result: "minecraft:quartz".into(), count: 2, time: 200, min_tier: -1, max_tier: -1, ignore_multiplier: false };
        let expected = [(Tier::Foliot, 200, 2), (Tier::Djinni, 100, 3), (Tier::Afrit, 61, 4), (Tier::Marid, 20, 6)];
        for (tier, ticks, made) in expected {
            assert_eq!((quartz.ticks(Job::Crystallizer, tier), quartz.result_count(Job::Crystallizer, tier, 1)), (ticks, made), "{tier:?}");
        }
    }

    #[test]
    fn the_recipe_stays_for_the_next_operation() {
        let mut state = Crushing::default();
        assert_eq!(until_done(&mut state, ("minecraft:raw_iron", 2), &[raw_iron()], Tier::Afrit).0, 100);
        assert_eq!(state, Crushing { recipe: Some("occultism:crushing/iron_dust_from_raw".into()), timer: 0 });
        assert_eq!(until_done(&mut state, ("minecraft:raw_iron", 1), &[raw_iron()], Tier::Afrit).0, 100);
    }
}

#[path = "../../mod/src/ritual.rs"]
pub mod ritual;

#[cfg(test)]
mod ritual_tests {
    #[test]
    fn a_chalk_draws_its_own_colours_glyph() {
        assert_eq!(chalk_glyph("occultism:chalk_white").as_deref(), Some("occultism:chalk_glyph_white"));
        assert_eq!(chalk_glyph("occultism:chalk_light_blue").as_deref(), Some("occultism:chalk_glyph_light_blue"));
        assert_eq!(chalk_glyph("occultism:chalk_white_impure"), None);
        assert_eq!(chalk_glyph("occultism:chalk_rainbow").as_deref(), Some("occultism:chalk_glyph_rainbow"));
        assert_eq!(chalk_glyph("occultism:chalk_void").as_deref(), Some("occultism:chalk_glyph_void"));
        assert_eq!(chalk_glyph("occultism:chalk_glyph_white"), None);
        assert_eq!(chalk_glyph("minecraft:paper"), None);
        assert_eq!(CHALK_USES, 256);
    }

    #[test]
    fn a_chalk_draws_into_grass_or_on_a_sturdy_top_face_only() {
        // ChalkItem.useOn: a replaceable clicked block takes the glyph itself...
        assert_eq!(glyph_target([4, 64, 9], [1, 0, 0], true, false), Some([4, 64, 9]));
        // ...else only the top face of a sturdy block, the glyph going above it.
        assert_eq!(glyph_target([4, 64, 9], [0, 1, 0], false, true), Some([4, 65, 9]));
        assert_eq!(glyph_target([4, 64, 9], [0, 1, 0], false, false), None);
        assert_eq!(glyph_target([4, 64, 9], [0, 0, 1], false, true), None);
    }

    use super::ritual::*;

    /// A ritual satchel's click is checked on the server: within reach of the player's eyes,
    /// inside the world border.
    #[test]
    fn a_satchel_builds_only_within_reach_and_the_border() {
        let eye = [0.5, 65.62, 0.5];
        assert!(in_satchel_reach(eye, [0, 64, 0]));
        assert!(in_satchel_reach(eye, [4, 63, 3]));
        assert!(!in_satchel_reach(eye, [6, 64, 3]));
        assert!(!in_satchel_reach(eye, [100_000, 64, 0]));
        assert!(!in_satchel_reach(eye, [0, -2000, 0]));
        let border = [-10.0, -10.0, 10.0, 10.0];
        assert!(inside_border(border, [9, 64, -10]));
        assert!(!inside_border(border, [10, 64, 0]));
        assert!(!inside_border(border, [0, 64, -11]));
    }
    use std::collections::HashMap;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// Occultism's summon_foliot pentacle, its glyph layer and the display-only floor below.
    fn summon_foliot() -> Pentacle {
        let pattern = vec![
            ids(&[
                "_________", "___WWW___", "__W_W_W__", "_W_1W1_W_", "_WWW0WWW_",
                "_W_1W1_W_", "__W_W_W__", "___WWW___", "_________",
            ]),
            ids(&["*+*+*+*+*"; 9]),
        ];
        let keys = vec![
            ('_', Accept::Any),
            ('*', Accept::Any),
            ('+', Accept::Any),
            ('0', Accept::OneOf(ids(&["occultism:golden_sacrificial_bowl"]))),
            ('1', Accept::OneOf(ids(&["minecraft:candle", "minecraft:red_candle"]))),
            ('W', Accept::OneOf(ids(&["occultism:chalk_glyph_white", "occultism:chalk_glyph_gray"]))),
        ];
        Pentacle::new(&pattern, &keys).unwrap()
    }

    /// A world holding `summon_foliot` drawn around a bowl at the origin, turned `rotation` times.
    fn world_with_circle(rotation: u8) -> HashMap<[i32; 3], String> {
        let rows = [
            "_________", "___WWW___", "__W_W_W__", "_W_1W1_W_", "_WWW0WWW_",
            "_W_1W1_W_", "__W_W_W__", "___WWW___", "_________",
        ];
        let mut world = HashMap::new();
        for (z, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let block = match ch {
                    '0' => "occultism:golden_sacrificial_bowl",
                    '1' => "minecraft:candle",
                    'W' => "occultism:chalk_glyph_white",
                    _ => continue,
                };
                world.insert(rotate([x as i32 - 4, 0, z as i32 - 4], rotation), block.to_string());
            }
        }
        world
    }

    fn reader(world: &HashMap<[i32; 3], String>) -> impl Fn([i32; 3]) -> String + '_ {
        move |p| world.get(&p).cloned().unwrap_or_else(|| "minecraft:stone".into())
    }

    #[test]
    fn a_complete_circle_matches_in_every_rotation() {
        let p = summon_foliot();
        for r in 0..4 {
            assert!(p.matches(&reader(&world_with_circle(r))), "rotation {r}");
        }
        // The outermost glyphs are 3 from the bowl; the floor layer is display-only, so nothing below.
        assert_eq!((p.reach, p.below, p.above), (3, 0, 0));
    }

    #[test]
    fn a_missing_glyph_or_candle_breaks_the_circle_and_is_named() {
        let p = summon_foliot();
        let mut world = world_with_circle(0);
        world.remove(&[0, 0, -3]); // the top glyph of the circle
        world.insert([-1, 0, -1], "minecraft:torch".into()); // a candle's place
        assert!(!p.matches(&reader(&world)));
        let missing: Vec<[i32; 3]> = p.closest(&reader(&world)).into_iter().map(|(at, _)| at).collect();
        assert_eq!(missing.len(), 2);
        assert!(missing.contains(&[0, 0, -3]) && missing.contains(&[-1, 0, -1]));
    }

    #[test]
    fn any_glyph_in_the_key_counts() {
        let p = summon_foliot();
        let mut world = world_with_circle(1);
        world.insert(rotate([-3, 0, 0], 1), "occultism:chalk_glyph_gray".into());
        assert!(p.matches(&reader(&world)));
        world.insert(rotate([-3, 0, 0], 1), "occultism:chalk_glyph_red".into());
        assert!(!p.matches(&reader(&world)));
    }

    fn foliot_crusher() -> Ritual {
        Ritual {
            id: "occultism:ritual/summon_foliot_crusher".into(),
            activation: ids(&["occultism:book_of_binding_bound_foliot"]),
            duration: 40,
            ingredients: vec![
                ids(&["minecraft:iron_ingot"]),
                ids(&["minecraft:gold_ingot"]),
                ids(&["minecraft:copper_ingot"]),
                ids(&["occultism:silver_ingot"]),
            ],
            pentacle: "occultism:summon_foliot".into(),
            result: "occultism:crusher_core_foliot".into(),
            count: 1,
            effect: None,
            sacrifice: Vec::new(),
            sacrifice_name: None,
            summon: Vec::new(),
            summon_number: 1,
            job: None,
            max_age: None,
            item_use: Vec::new(),
        }
    }

    #[test]
    fn a_ritual_with_a_sacrifice_waits_for_it() {
        let r = Ritual { sacrifice: ids(&["minecraft:goat"]), ..foliot_crusher() };
        let mut state = RitualState::default();
        for _ in 0..2000 {
            assert_eq!(advance(&mut state, &r), Step::Wait);
        }
        assert_eq!(state.ticks, 0);
        state.sacrificed = true;
        for _ in 0..160 {
            advance(&mut state, &r);
        }
        assert_eq!(state.ticks, 160);
    }

    /// Run until done, taking each ingredient as asked: the ticks it took.
    fn ticks_to_finish(r: &Ritual, speed: u32) -> u32 {
        let mut state = RitualState::default();
        for tick in 1..=100_000 {
            match advance_by(&mut state, r, speed) {
                Step::Take(_) => taken(&mut state),
                Step::Done => return tick,
                Step::Wait => {}
            }
        }
        panic!("never finished");
    }

    /// An iesnium bowl runs a ritual's time four times as fast (a second every 5 ticks), taking
    /// every ingredient all the same.
    #[test]
    fn an_iesnium_bowl_runs_a_ritual_four_times_as_fast() {
        let r = foliot_crusher();
        let golden = ticks_to_finish(&r, 1);
        assert_eq!(golden, 40 * 20);
        assert_eq!(ticks_to_finish(&r, 4), golden / 4);
    }

    /// An eldritch chalice runs a ritual's time all at once (`getTier` 3): it takes an ingredient a
    /// tick and is done the tick after the last, whatever the duration. A sacrifice still waits.
    #[test]
    fn a_chalice_does_a_ritual_at_once() {
        let r = foliot_crusher();
        assert_eq!(ticks_to_finish(&r, INSTANT), r.ingredients.len() as u32 + 1);
        let slow = Ritual { duration: 412, ..foliot_crusher() };
        assert_eq!(ticks_to_finish(&slow, INSTANT), r.ingredients.len() as u32 + 1);
        let waits = Ritual { sacrifice: ids(&["minecraft:witch"]), ..foliot_crusher() };
        let mut state = RitualState::default();
        assert_eq!(advance_by(&mut state, &waits, INSTANT), Step::Wait);
        assert_eq!(state.ticks, 0);
    }

    /// summon_unbound_marid: its 140 s don't start until a trident is used, nor until both its
    /// sacrifice and its use are made when it asks for both.
    #[test]
    fn a_ritual_with_an_item_use_waits_for_it() {
        let r = Ritual { item_use: ids(&["minecraft:trident"]), ..foliot_crusher() };
        let mut state = RitualState::default();
        for _ in 0..2000 {
            assert_eq!(advance(&mut state, &r), Step::Wait);
        }
        state.item_used = true;
        advance(&mut state, &r);
        assert_eq!(state.ticks, 1);
        let both = Ritual { sacrifice: ids(&["minecraft:cow"]), ..r };
        let mut state = RitualState { item_used: true, ..RitualState::default() };
        advance(&mut state, &both);
        assert_eq!(state.ticks, 0);
        state.sacrificed = true;
        advance(&mut state, &both);
        assert_eq!(state.ticks, 1);
    }

    /// `ITEM_USE_DETECTION_RANGE` is 16, by squared distance.
    #[test]
    fn an_item_use_counts_within_16_blocks() {
        let tridents = ids(&["minecraft:trident"]);
        let bowl = [0, 64, 0];
        assert!(is_item_use(&tridents, "minecraft:trident", bowl, [16, 64, 0]));
        assert!(is_item_use(&tridents, "minecraft:trident", bowl, [9, 64, 13])); // 81 + 169 = 250
        assert!(!is_item_use(&tridents, "minecraft:trident", bowl, [16, 65, 0]));
        assert!(!is_item_use(&tridents, "minecraft:bow", bowl, [1, 64, 0]));
    }

    #[test]
    fn only_a_players_kill_near_the_bowl_is_a_sacrifice() {
        let goats = ids(&["minecraft:goat"]);
        let bowl = [0, 64, 0];
        assert!(is_sacrifice(&goats, "minecraft:goat", true, bowl, [8, 64, 0]));
        assert!(is_sacrifice(&goats, "minecraft:goat", true, bowl, [4, 60, 4]));
        assert!(!is_sacrifice(&goats, "minecraft:goat", true, bowl, [8, 65, 0])); // 65 > 64
        assert!(!is_sacrifice(&goats, "minecraft:cow", true, bowl, [1, 64, 0]));
        assert!(!is_sacrifice(&goats, "minecraft:goat", false, bowl, [1, 64, 0]));
        assert!(killed_by_player(Some("minecraft:player"), "minecraft:player_attack"));
        assert!(killed_by_player(Some("minecraft:player"), "minecraft:arrow"));
        assert!(killed_by_player(None, "minecraft:arrow"));
        assert!(!killed_by_player(Some("minecraft:wolf"), "minecraft:mob_attack"));
        assert!(!killed_by_player(Some("minecraft:skeleton"), "minecraft:arrow"));
        assert!(!killed_by_player(None, "minecraft:fall"));
        assert!(!killed_by_player(None, "minecraft:generic_kill"));
    }

    #[test]
    fn ingredients_are_taken_evenly_and_the_ritual_ends_on_time() {
        // 40 s over 4 ingredients + 1: one every 8 s, at 8, 16, 24 and 32 s; done at 40 s.
        let r = foliot_crusher();
        assert_eq!(r.seconds_per_ingredient(), 8.0);
        let mut state = RitualState { ritual: Some(r.id.clone()), ..Default::default() };
        let mut takes = Vec::new();
        let mut done_at = None;
        for _ in 0..(45 * TICKS_PER_SECOND) {
            match advance(&mut state, &r) {
                Step::Take(i) => {
                    takes.push((i, state.ticks));
                    taken(&mut state);
                }
                Step::Done => {
                    done_at = Some(state.ticks);
                    break;
                }
                Step::Wait => {}
            }
        }
        assert_eq!(takes, vec![(0, 160), (1, 320), (2, 480), (3, 640)]);
        assert_eq!(done_at, Some(800));
    }

    #[test]
    fn a_ritual_waits_while_its_ingredient_cannot_be_taken() {
        let r = foliot_crusher();
        let mut state = RitualState::default();
        for _ in 0..160 {
            advance(&mut state, &r);
        }
        // Not taken: the next tick asks again, and the ritual never finishes without it.
        assert_eq!(advance(&mut state, &r), Step::Take(0));
        state.ticks = 2000;
        assert_eq!(advance(&mut state, &r), Step::Take(0));
    }

    #[test]
    fn each_bowl_counts_for_one_ingredient() {
        let r = foliot_crusher();
        let full = ids(&["minecraft:iron_ingot", "minecraft:gold_ingot", "minecraft:copper_ingot", "occultism:silver_ingot"]);
        assert!(ingredients_present(&r.ingredients, &full));
        let mut extra = full.clone();
        extra.push("minecraft:dirt".into());
        assert!(ingredients_present(&r.ingredients, &extra));
        let two_iron = vec![
            ids(&["minecraft:iron_ingot"]),
            ids(&["minecraft:iron_ingot"]),
        ];
        assert!(!ingredients_present(&two_iron, &ids(&["minecraft:iron_ingot"])));
        assert!(ingredients_present(&two_iron, &ids(&["minecraft:iron_ingot", "minecraft:iron_ingot"])));
        let bowls = vec![None, Some("minecraft:gold_ingot".to_string()), Some("minecraft:iron_ingot".to_string())];
        assert_eq!(bowl_for(&r.ingredients[0], &bowls), Some(2));
        assert_eq!(bowl_for(&r.ingredients[2], &bowls), None);
    }

    #[test]
    fn glyphs_get_a_drawn_sign_and_cycle_when_drawn_over() {
        assert_eq!(glyph_sign(0, None), 1); // the preview sign 0 is never drawn
        assert_eq!(glyph_sign(7, None), 7);
        assert_eq!(glyph_sign(14 + 15, None), 14);
        assert_eq!(glyph_sign(3, Some(5)), 6);
        assert_eq!(glyph_sign(3, Some(14)), 1); // wraps past 14, skipping 0
    }

    #[test]
    fn a_glyph_faces_the_one_drawing_it() {
        // yaw 0 looks south, 90 west, 180 north, -90 east.
        assert_eq!(glyph_facing(0.0), "north");
        assert_eq!(glyph_facing(90.0), "east");
        assert_eq!(glyph_facing(180.0), "south");
        assert_eq!(glyph_facing(-90.0), "west");
        assert_eq!(glyph_facing(44.0), "north");
        assert_eq!(glyph_facing(46.0), "east");
    }

    #[test]
    fn iesnium_shows_in_silver_ore_only_to_the_third_eye_and_more_with_goggles() {
        assert_eq!(iesnium_chance(false, false), 0.0);
        assert_eq!(iesnium_chance(true, false), 0.20);
        assert_eq!(iesnium_chance(false, true), 0.40);
        assert_eq!(iesnium_chance(true, true), 0.40);
    }
}

// Tests of the storage rules (mod/src/storage.rs). The scale tests pin the design's rule:
// the cost of an operation depends on what changed, never on how much is stored.
#[path = "../../mod/src/storage.rs"]
pub mod storage;

#[cfg(test)]
mod storage_tests {
    use super::storage::*;

    /// Store ids name files: only `new_id`'s form passes, never a path or an empty name.
    #[test]
    fn only_new_ids_name_store_files() {
        assert!(valid_id("18a2f3c4b5d6e7f8-0"));
        assert!(valid_id(&"a".repeat(64)));
        for bad in ["", "../../x", "..", "a/b", "a\\b", "A1", "x.txt", "a b", "\u{e9}"] {
            assert!(!valid_id(bad), "{bad:?}");
        }
        assert!(!valid_id(&"a".repeat(65)));
    }
    use std::time::{Duration, Instant};

    const ROOMY: Limits = Limits { types: u32::MAX, total: u64::MAX };

    /// A worn sword as a store sees it: its own bytes, like a real tool's encoded components.
    fn sword(n: u32) -> Vec<u8> {
        let mut key = b"minecraft:diamond_sword{damage:".to_vec();
        key.extend_from_slice(&n.to_le_bytes());
        key.extend_from_slice(&[7u8; 96]);
        key
    }

    #[test]
    fn capacity_is_occultisms_base_plus_each_plate() {
        assert_eq!(Limits::with_plates(&[]), Limits { types: 128, total: 256_000 });
        assert_eq!(Limits::with_plates(&[1]), Limits { types: 192, total: 768_000 });
        assert_eq!(Limits::with_plates(&[1, 4, 4]), Limits { types: 128 + 64 + 1024, total: 256_000 + 512_000 + 8_192_000 });
        assert_eq!(Limits::with_plates(&[9, 0]), Limits::with_plates(&[]));
        // The eldritch stabilizer: 1024 types, 8,192,000 items.
        assert_eq!(Limits::with_plates(&[5]), Limits { types: 128 + 1024, total: 256_000 + 8_192_000 });
    }

    /// A stabilized store holds eight tier 5 plates' worth (`stabilizedControllerStabilizers`).
    #[test]
    fn a_stabilized_store_holds_eight_eldritch_plates() {
        assert_eq!(Limits::stabilized(), Limits { types: 128 + 8 * 1024, total: 256_000 + 8 * 8_192_000 });
    }

    /// The Actuator's screen gets its limits through 16-bit data slots, items in `ITEM_UNIT`s: each
    /// limit, six tier 5 plates and a stabilized store among them, comes through whole.
    #[test]
    fn every_limit_fits_the_menu_data() {
        let biggest = [Limits::with_plates(&[5; 6]), Limits::stabilized()];
        for limits in biggest.into_iter().chain((0..=5).map(|t| Limits::with_plates(&[t]))) {
            assert_eq!(limits.total % ITEM_UNIT, 0, "{limits:?}");
            assert!(limits.total / ITEM_UNIT <= 32_767 && limits.types <= 32_767, "{limits:?}");
        }
    }

    #[test]
    fn exact_items_stay_apart_and_counts_add_up() {
        let mut s = Store::new(ROOMY);
        assert_eq!(s.insert("minecraft:diamond_sword", &sword(1), 1), 1);
        assert_eq!(s.insert("minecraft:diamond_sword", &sword(2), 1), 1);
        assert_eq!(s.insert("minecraft:cobblestone", b"cobble", 64), 64);
        assert_eq!(s.insert("minecraft:cobblestone", b"cobble", 36), 36);
        assert_eq!((s.types(), s.total()), (3, 102));
        assert_eq!(s.count_of(b"cobble"), 100);
        assert_eq!(s.count_item("minecraft:diamond_sword"), 2);
        assert_eq!(s.extract(&sword(1), 5), 1);
        assert_eq!(s.count_of(&sword(1)), 0);
        assert_eq!(s.count_item("minecraft:diamond_sword"), 1);
        assert_eq!(s.extract(b"nothing", 5), 0);
    }

    #[test]
    fn any_variant_of_an_item_can_be_taken() {
        let mut s = Store::new(ROOMY);
        s.insert("minecraft:diamond_sword", &sword(1), 1);
        s.insert("minecraft:diamond_sword", &sword(2), 1);
        s.insert("minecraft:stone", b"stone", 5);
        let (key, took) = s.extract_any("minecraft:diamond_sword", 1).unwrap();
        assert_eq!(took, 1);
        assert!(*key == *sword(1) || *key == *sword(2));
        assert_eq!(s.count_item("minecraft:diamond_sword"), 1);
        assert!(s.extract_any("minecraft:dirt", 1).is_none());
    }

    #[test]
    fn what_was_taken_goes_back_even_into_a_full_store() {
        let mut store = Store::new(Limits { types: 1, total: 10 });
        assert_eq!(store.insert("minecraft:stone", b"stone", 10), 10);
        // The last of a type comes out, can't be handed over, and goes back past the limits.
        assert_eq!(store.extract(b"stone", 10), 10);
        assert_eq!(store.insert("minecraft:dirt", b"dirt", 10), 10);
        store.put_back("minecraft:stone", b"stone", 10);
        assert_eq!((store.count_of(b"stone"), store.total()), (10, 20));
    }

    #[test]
    fn limits_stop_new_types_and_total_but_never_lose_items() {
        let mut s = Store::new(Limits { types: 2, total: 100 });
        assert_eq!(s.insert("a", b"a", 60), 60);
        assert_eq!(s.insert("b", b"b", 60), 40); // only 40 of room
        assert_eq!(s.insert("c", b"c", 1), 0);
        s.extract(b"a", 10);
        assert_eq!(s.insert("c", b"c", 1), 0); // two types already
        assert_eq!(s.insert("a", b"a", 5), 5); // more of a known type fits
        s.set_limits(Limits { types: 1, total: 10 }); // plates removed
        assert_eq!((s.types(), s.total()), (2, 95)); // what's stored stays
        assert_eq!(s.insert("a", b"a", 1), 0);
    }

    #[test]
    fn a_burst_of_changes_to_one_item_is_one_record() {
        let mut s = Store::new(ROOMY);
        for _ in 0..1000 {
            s.insert("minecraft:stone", b"stone", 1);
        }
        s.extract(b"stone", 400);
        let saves = s.drain_saves();
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].count, 600);
        assert!(s.drain_saves().is_empty());
        assert_eq!(s.drain_viewers().len(), 1); // viewers keep their own place
    }

    #[test]
    fn a_save_log_comes_back_exactly_even_cut_off() {
        let mut s = Store::new(ROOMY);
        s.insert("minecraft:diamond_sword", &sword(1), 1);
        s.insert("minecraft:stone", b"stone", 500);
        let mut log = Vec::new();
        write_records(&s.drain_saves(), &mut log);
        s.extract(&sword(1), 1); // gone
        s.extract(b"stone", 100);
        s.insert("minecraft:dirt", b"dirt", 7);
        write_records(&s.drain_saves(), &mut log);

        let back = Store::load(ROOMY, &log);
        assert_eq!((back.types(), back.total()), (2, 407));
        assert_eq!(back.count_of(b"stone"), 400);
        assert_eq!(back.count_of(&sword(1)), 0);
        assert_eq!(back.count_item("minecraft:dirt"), 7);

        // A crash mid-write loses only the record being written.
        let cut = Store::load(ROOMY, &log[..log.len() - 3]);
        assert!(cut.total() > 0);
        assert!(!should_compact(log.len(), log.len()));
    }

    #[test]
    fn the_live_size_is_known_without_looking_at_the_store() {
        let mut s = Store::new(ROOMY);
        for n in 0..50 {
            s.insert("minecraft:diamond_sword", &sword(n), 1);
        }
        s.insert("minecraft:stone", b"stone", 500);
        s.extract(&sword(3), 1);
        s.extract(b"stone", 100);
        let mut live = Vec::new();
        write_records(&s.snapshot(), &mut live);
        assert_eq!(s.live_bytes(), live.len());
        let mut log = Vec::new();
        write_records(&s.drain_saves(), &mut log);
        assert_eq!(Store::load(ROOMY, &live).live_bytes(), live.len());
        // A log four times past the live data is worth rewriting; a small one never is.
        assert!(should_compact(5 << 20, 1 << 20));
        assert!(!should_compact(3 << 20, 1 << 20));
        assert!(!should_compact(1000, 10));
    }

    /// 300,000 unique tools: a store far past anything Occultism's survives.
    fn huge() -> Store {
        let mut s = Store::new(ROOMY);
        for n in 0..300_000 {
            s.insert("minecraft:diamond_sword", &sword(n), 1);
        }
        s.drain_saves();
        s.drain_viewers();
        s
    }

    #[test]
    fn exact_operations_dont_slow_down_with_size() {
        let mut s = huge();
        let start = Instant::now();
        for n in 0..10_000 {
            s.extract(&sword(n), 1);
            s.insert("minecraft:diamond_sword", &sword(n), 1);
            s.count_of(&sword(n + 1));
        }
        // 30,000 operations on 300,000 unique items; a slot scan would take minutes.
        assert!(start.elapsed() < Duration::from_millis(500), "{:?}", start.elapsed());
    }

    #[test]
    fn a_change_saves_and_syncs_only_itself() {
        let mut s = huge();
        s.insert("minecraft:stone", b"stone", 1);
        let start = Instant::now();
        let saves = s.drain_saves();
        let seen = s.drain_viewers();
        assert_eq!((saves.len(), seen.len()), (1, 1));
        let mut log = Vec::new();
        write_records(&saves, &mut log);
        assert!(log.len() < 64, "{} bytes", log.len());
        assert!(start.elapsed() < Duration::from_millis(5), "{:?}", start.elapsed());
    }

    #[test]
    fn an_idle_store_has_nothing_to_do() {
        let mut s = huge();
        assert!(!s.dirty());
        assert!(s.drain_saves().is_empty() && s.drain_viewers().is_empty());
    }

    #[test]
    fn checking_for_an_item_looks_only_at_its_variants() {
        let mut s = huge();
        s.insert("minecraft:stone", b"stone", 5);
        let start = Instant::now();
        for _ in 0..100_000 {
            assert_eq!(s.count_item("minecraft:stone"), 5);
        }
        assert!(start.elapsed() < Duration::from_millis(500), "{:?}", start.elapsed());
    }

    #[test]
    fn a_huge_store_loads_quickly() {
        let s = huge();
        let mut log = Vec::new();
        write_records(&s.snapshot(), &mut log);
        let start = Instant::now();
        let back = Store::load(ROOMY, &log);
        assert_eq!(back.total(), 300_000);
        eprintln!("{} MB loads in {:?}", log.len() >> 20, start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
    }
}

// Tests of a store as a lasting network (mod/src/network.rs): its record, what placing a
// Core does, and its spirit's name.
#[path = "../../mod/src/network.rs"]
pub mod network;

#[cfg(test)]
mod network_tests {
    use super::network::*;
    use super::storage::Limits;

    fn here() -> Anchor {
        Anchor { dimension: "minecraft:the_nether".into(), pos: [-120, 64, 3_000_017] }
    }

    #[test]
    fn a_record_comes_back_exactly_from_its_file() {
        let awake = Record::new("Azurmirkyr".into(), 0x00ab_cdef_u128 << 64 | 7, here());
        let mut awake = awake;
        awake.plates = [4, 0, 1, 0, 0, 2];
        assert_eq!(Record::decode(&awake.encode()), Some(awake.clone()));
        let dormant = Record { anchor: None, ..awake };
        assert!(!dormant.awake());
        assert_eq!(Record::decode(&dormant.encode()), Some(dormant));
        assert_eq!(Record::decode("name=Broken\n"), None);
    }

    /// A stabilized store keeps being one through its file, and its capacity is the stabilized
    /// one whatever its plates; a record from before is not. Plates go up to tier 5.
    #[test]
    fn a_stabilized_record_stays_stabilized() {
        let mut r = Record::new("Velkor".into(), 3, here());
        assert!(r.add_plate(5));
        assert!(!r.add_plate(6));
        assert_eq!(r.limits(), Limits::with_plates(&[5]));
        r.stabilized = true;
        assert_eq!(r.limits(), Limits::stabilized());
        assert_eq!(Record::decode(&r.encode()), Some(r.clone()));
        let old = r.encode().replace("stabilized=1\n", "");
        assert_eq!(Record::decode(&old).map(|o| o.stabilized), Some(false));
    }

    #[test]
    fn a_crafted_core_starts_a_store_and_a_carried_one_wakes_its_own() {
        assert_eq!(placing(None, None, 1), Placing::New);
        let dormant = Record { anchor: None, ..Record::new("Kat".into(), 1, here()) };
        assert_eq!(placing(Some(("s1", 0)), Some(&dormant), 1), Placing::Wake("s1".into()));
        // A record lost to a crash doesn't lose the items: the store's file is still found by id.
        assert_eq!(placing(Some(("s1", 0)), None, 1), Placing::Wake("s1".into()));
    }

    #[test]
    fn a_copy_of_a_placed_core_cant_take_its_store() {
        let awake = Record::new("Kat".into(), 1, here());
        assert_eq!(placing(Some(("s1", 0)), Some(&awake), 1), Placing::Copy("s1".into()));
    }

    #[test]
    fn only_its_owner_and_those_they_trust_wake_a_store() {
        let mut dormant = Record { anchor: None, ..Record::new("Kat".into(), 1, here()) };
        // A Core taken from its owner does nothing for the thief, and the store stays dormant, so
        // the owner can still recall it.
        assert_eq!(placing(Some(("s1", 0)), Some(&dormant), 2), Placing::Refused("s1".into()));
        dormant.trusted.push(2);
        assert_eq!(placing(Some(("s1", 0)), Some(&dormant), 2), Placing::Wake("s1".into()));
        assert!(dormant.may_use(1) && dormant.may_use(2) && !dormant.may_use(3));
        assert_eq!(Record::decode(&dormant.encode()), Some(dormant.clone()));
        // A store from before owners is anyone's until someone places its Core.
        let unowned = Record { owner: 0, trusted: Vec::new(), ..dormant };
        assert_eq!(placing(Some(("s1", 0)), Some(&unowned), 3), Placing::Wake("s1".into()));
    }

    #[test]
    fn plates_are_the_stores_and_set_its_capacity() {
        let mut r = Record::new("Kat".into(), 1, here());
        assert_eq!(r.limits(), Limits::with_plates(&[]));
        assert!(r.add_plate(4) && r.add_plate(1));
        assert_eq!((r.plates, r.power()), ([4, 1, 0, 0, 0, 0], 5));
        assert_eq!(r.limits(), Limits::with_plates(&[4, 1]));
        assert!(!r.add_plate(9));
        assert_eq!((r.take_plate(0), r.take_plate(0), r.plates), (Some(4), None, [0, 1, 0, 0, 0, 0]));
        // The freed slot is the next one filled; six at most.
        assert!((0..5).all(|_| r.add_plate(2)) && !r.add_plate(2));
        assert_eq!(r.plates, [2, 1, 2, 2, 2, 2]);
        // A record from before upgrade slots reads with none; one from when there were five, with
        // the sixth empty.
        let old = r.encode().replace("plates=2,1,2,2,2,2\n", "types=704\ntotal=4864000\n");
        assert_eq!(Record::decode(&old).map(|r| r.plates), Some([0; 6]));
        let five = r.encode().replace("plates=2,1,2,2,2,2\n", "plates=4,4,3,0,1\n");
        assert_eq!(Record::decode(&five).map(|r| r.plates), Some([4, 4, 3, 0, 1, 0]));
    }

    #[test]
    fn each_plate_is_a_glyph_of_its_tiers_colour_circling_the_matrix() {
        assert_eq!((1..=5).map(|t| glyph_colour(t).unwrap()).collect::<Vec<_>>(), ["white", "yellow", "purple", "red", "rainbow"]);
        assert_eq!((glyph_colour(0), glyph_colour(6)), (None, None));
        assert!((1..=5).all(|t| glyph_glow(t).is_some()) && glyph_glow(0).is_none() && glyph_glow(6).is_none());
        let length = |p: [f32; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        for slot in 0..UPGRADE_SLOTS {
            for tier in 1..=4u8 {
                // On its circle at every moment, close enough to stay over its block.
                let r = 0.55 + 0.05 * f32::from(tier);
                assert!((0..400).all(|t| (length(glyph_orbit(slot, tier, t as f32)) - r).abs() < 1e-4));
                assert!(r < 0.8);
                assert_ne!(glyph_orbit(slot, tier, 0.0), glyph_orbit(slot, tier, 10.0), "it moves");
            }
        }
        // Six plates of a tier never sit on top of each other.
        let at: Vec<[f32; 3]> = (0..UPGRADE_SLOTS).map(|s| glyph_orbit(s, 4, 37.0)).collect();
        assert!(at.iter().enumerate().all(|(i, a)| at[i + 1..].iter().all(|b| length([a[0] - b[0], a[1] - b[1], a[2] - b[2]]) > 0.05)));
    }

    #[test]
    fn a_recall_breaks_the_old_cores_bond() {
        let recalled = Record { anchor: None, bond: 1, ..Record::new("Kat".into(), 1, here()) };
        assert_eq!(placing(Some(("s1", 0)), Some(&recalled), 1), Placing::Stale("s1".into()));
        assert_eq!(placing(Some(("s1", 1)), Some(&recalled), 1), Placing::Wake("s1".into()));
        assert_eq!(Record::decode(&recalled.encode()), Some(recalled.clone()));
        // A record from before bonds reads as bond 0.
        let old = recalled.encode().replace("bond=1\n", "");
        assert_eq!(Record::decode(&old).map(|r| r.bond), Some(0));
    }

    #[test]
    fn a_recall_calls_back_every_lost_store_of_its_caster_only() {
        let me = 7u128;
        let placed = Record::new("Placed".into(), me, here());
        let dormant = Record { anchor: None, ..Record::new("Dormant".into(), me, here()) };
        let carried = Record { anchor: None, ..Record::new("Carried".into(), me, here()) };
        let broken = Record::new("Broken".into(), me, here());
        let theirs = Record { anchor: None, ..Record::new("Theirs".into(), 8, here()) };
        let rebound = Record { anchor: None, bond: 2, ..Record::new("Rebound".into(), me, here()) };
        let stores = [
            ("placed", &placed, false),
            ("dormant", &dormant, false),
            ("carried", &carried, false),
            ("broken", &broken, true),
            ("theirs", &theirs, false),
            ("rebound", &rebound, false),
        ];
        // An old Core of "rebound" in the inventory doesn't count: its bond is broken.
        let inventory = [("carried".to_string(), 0), ("rebound".to_string(), 1)];
        assert_eq!(lost(stores, me, &inventory), ["broken", "dormant", "rebound"]);
        assert!(lost(stores, 99, &inventory).is_empty());
    }

    #[test]
    fn spirits_are_named_as_occultism_names_them() {
        let names: Vec<String> = (0..2000u64).map(|n| spirit_name(n.wrapping_mul(0x2545_F491_4F6C_DD1D))).collect();
        assert!(names.iter().all(|n| n.len() >= 3 && n.chars().next().unwrap().is_uppercase()));
        assert_eq!(spirit_name(42), spirit_name(42));
        let distinct: std::collections::HashSet<&String> = names.iter().collect();
        assert!(distinct.len() > 1500, "{}", distinct.len());
        // One in twenty is an easter egg; the rest are three syllables.
        let eggs = names.iter().filter(|n| ["KliKli", "Xalmas", "TheBoo", "Kat", "Chonky"].contains(&n.as_str())).count();
        assert!(eggs > 0);
    }
}

// Tests of the storage terminal (mod/src/terminal.rs): its messages, and the client's
// searched, sorted copy of a store.
#[path = "../../mod/src/terminal.rs"]
pub mod terminal;

#[cfg(test)]
mod terminal_tests {
    use super::terminal::*;

    fn entry(key: &[u8], count: u64) -> Option<Entry<()>> {
        let id = std::str::from_utf8(key).ok()?.to_string();
        let name = id.split(':').nth(1)?.replace('_', " ");
        Some(Entry { count, id, name, shown: () })
    }

    fn names(view: &View<()>) -> Vec<String> {
        (0..view.shown()).filter_map(|i| view.at(i).map(|(_, e)| e.name.clone())).collect()
    }

    #[test]
    fn messages_come_back_exactly_and_stay_under_the_limit() {
        assert_eq!(decode(&begin("Gormylmur")), Some(Message::Begin("Gormylmur".into())));
        let keys: Vec<Vec<u8>> = (0..5000u32).map(|i| format!("minecraft:item_{i}_with_a_long_nbt_key").into_bytes()).collect();
        let messages = records(keys.iter().enumerate().map(|(i, k)| (i as u32, i as u64 * 7, k.as_slice())));
        assert!(messages.len() > 1 && messages.iter().all(|m| m.len() <= MAX_MESSAGE));
        let back: Vec<(u32, u64, Vec<u8>)> = messages
            .iter()
            .flat_map(|m| match decode(m) {
                Some(Message::Records(r)) => r,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(back.len(), 5000);
        assert_eq!(back[4321], (4321, 4321 * 7, keys[4321].clone()));
        assert_eq!(decode(&[1, 0, 0]), None);
    }

    #[test]
    fn serials_name_keys_and_grid_clicks_name_serials() {
        let mut serials = Serials::default();
        let a: std::sync::Arc<[u8]> = b"a".as_slice().into();
        let b: std::sync::Arc<[u8]> = b"b".as_slice().into();
        assert_eq!((serials.of(&a), serials.of(&b), serials.of(&a)), (0, 1, 0));
        assert_eq!(serials.key(1), Some(&b));
        for (serial, right) in [(0, false), (0, true), (123_456, true)] {
            assert_eq!(grid_click(button_for(serial, right)), Some((serial, right)));
        }
        assert_eq!(grid_click(3), None);
    }

    #[test]
    fn the_view_searches_sorts_and_follows_changes() {
        let mut view = View::default();
        view.apply(Message::Begin("Kat".into()), entry);
        let recs = vec![
            (0, 5, b"minecraft:diamond_sword".to_vec()),
            (1, 900, b"minecraft:cobblestone".to_vec()),
            (2, 64, b"occultism:silver_ingot".to_vec()),
            (3, 64, b"minecraft:iron_ingot".to_vec()),
        ];
        view.apply(Message::Records(recs), entry);
        assert!(view.stale());
        view.rebuild();
        assert_eq!(names(&view), ["cobblestone", "iron ingot", "silver ingot", "diamond sword"]);
        view.set_search("ingot".into());
        view.rebuild();
        assert_eq!(names(&view), ["iron ingot", "silver ingot"]);
        view.set_search("@occult".into());
        view.rebuild();
        assert_eq!(names(&view), ["silver ingot"]);
        view.set_search(String::new());
        view.set_sort(Sort::Name);
        // Cobblestone runs out, a sword is taken: the changes, not the store, come over.
        view.apply(Message::Records(vec![(1, 0, Vec::new()), (0, 4, Vec::new())]), entry);
        view.rebuild();
        assert_eq!(names(&view), ["diamond sword", "iron ingot", "silver ingot"]);
        assert_eq!(view.at(0).map(|(s, e)| (s, e.count)), Some((0, 4)));
        assert_eq!(view.total(), 4 + 64 + 64);
        // A new store keeps the player's search and sort.
        view.apply(Message::Begin("Vallen".into()), entry);
        assert_eq!((view.types(), view.sort()), (0, Sort::Name));
    }

    #[test]
    fn scrolling_stops_at_the_last_row() {
        let mut view = View::default();
        let recs = (0..100u32).map(|i| (i, 1, format!("minecraft:item_{i:03}").into_bytes())).collect();
        view.apply(Message::Records(recs), entry);
        view.rebuild();
        // 100 types: 10 rows of 11, four shown at once.
        assert_eq!(view.max_row(), 6);
        view.scroll(50);
        assert_eq!(view.row, 6);
        // The last row holds the last type alone: 66 before it, 34 in the four rows shown.
        assert!(view.at(33).is_some() && view.at(34).is_none());
        view.scroll(-100);
        assert_eq!(view.row, 0);
        // Nine rows shown: fewer to scroll, and the row shown can't pass the last.
        view.scroll(6);
        view.set_rows(9);
        assert_eq!((view.max_row(), view.row), (1, 1));
        view.set_rows(40);
        assert_eq!(view.rows(), MAX_ROWS);
    }

    #[test]
    fn the_sort_turns_around_and_survives_a_new_store() {
        let mut view = View::default();
        let recs = vec![(0, 5, b"minecraft:apple".to_vec()), (1, 9, b"minecraft:bread".to_vec()), (2, 1, b"minecraft:carrot".to_vec())];
        view.apply(Message::Records(recs), entry);
        view.rebuild();
        assert_eq!(names(&view), ["bread", "apple", "carrot"]);
        view.set_reversed(true);
        view.rebuild();
        assert_eq!(names(&view), ["carrot", "apple", "bread"]);
        view.set_sort(Sort::Name);
        view.rebuild();
        assert_eq!(names(&view), ["carrot", "bread", "apple"]);
        view.set_rows(6);
        view.apply(Message::Begin("Vallen".into()), entry);
        assert_eq!((view.sort(), view.reversed(), view.rows()), (Sort::Name, true, 6));
    }

    #[test]
    fn counts_fit_a_slot() {
        let cases = [(0, "0"), (999, "999"), (1_000, "1k"), (1_999, "1k"), (239_481, "239k"), (4_864_000, "4M"), (12_000_000_000, "12G")];
        for (n, s) in cases {
            assert_eq!(compact(n), s);
        }
        assert!((0..2_000_000_000u64).step_by(999_983).chain([u64::MAX]).all(|n| compact(n).len() <= 4));
        assert_eq!((grouped(7), grouped(1_000), grouped(239_481), grouped(4_864_000)), ("7".into(), "1,000".into(), "239,481".into(), "4,864,000".into()));
    }
}

// Tests of the dimensional mineshaft (mod/src/mining.rs).
#[path = "../../mod/src/mining.rs"]
pub mod mining;

#[cfg(test)]
mod mining_tests {
    use super::mining::*;

    const FOLIOT: Miner = Miner { ticks: 400, rolls: 1, multiplier: 1 };

    #[test]
    fn a_miner_mines_once_per_its_time_and_starts_over_when_taken_out() {
        let mut shaft = Shaft::default();
        let mut mined = Vec::new();
        for t in 0..1201 {
            if step(&mut shaft, Some(FOLIOT)) == Step::Mine {
                mined.push(t);
            }
        }
        // Occultism's period is one more than the lamp's time: the tick after an operation sets the
        // next one going.
        assert_eq!(mined, [400, 801]);
        // Taken out halfway: the next lamp waits a whole operation again.
        for _ in 0..200 {
            step(&mut shaft, Some(FOLIOT));
        }
        assert_eq!(step(&mut shaft, None), Step::Idle);
        let eldritch = Miner { ticks: 15, rolls: 1, multiplier: 9 };
        assert_eq!((1..=16).filter(|_| step(&mut shaft, Some(eldritch)) == Step::Mine).count(), 1);
        assert_eq!(step(&mut shaft, Some(eldritch)), Step::Working);
        assert_eq!(shaft.left, 15, "a new operation begins");
    }

    #[test]
    fn results_are_picked_by_weight() {
        assert_eq!(pick(&[], 5), None);
        assert_eq!(pick(&[0, 0], 5), None);
        let weights = [25, 75];
        let picks: Vec<usize> = (0..10_000u64).filter_map(|r| pick(&weights, r.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 7)).collect();
        let first = picks.iter().filter(|i| **i == 0).count() as f64 / picks.len() as f64;
        assert!((first - 0.25).abs() < 0.02, "{first}");
        assert_eq!((pick(&[0, 3], 0), pick(&[0, 3], 2)), (Some(1), Some(1)));
    }

    #[test]
    fn a_batch_merges_equal_results_and_multiplies() {
        let eldritch = Miner { ticks: 15, rolls: 3, multiplier: 9 };
        assert_eq!(batch(&[0, 2, 0], &[1, 1, 2], eldritch), [(0, 18), (2, 18)]);
        assert_eq!(batch(&[1], &[1, 1], FOLIOT), [(1, 1)]);
    }

    #[test]
    fn a_lamp_wears_one_per_operation_and_is_spent_at_its_durability() {
        assert_eq!(wear(0, 511), Some(1));
        assert_eq!(wear(509, 511), Some(510));
        assert_eq!(wear(510, 511), None);
        assert_eq!(wear(7, 0), Some(8), "no durability, no wear-out");
    }
}

#[cfg(test)]
mod accessor_tests {
    use super::terminal::*;

    #[test]
    fn an_accessors_messages_and_requests_come_back_exactly() {
        assert_eq!(decode(&open()), Some(Message::Open));
        assert_eq!(decode(&stats(704, 4_864_000, &[4, 1, 0, 0, 0, 0])), Some(Message::Stats { types: 704, total: 4_864_000, plates: vec![4, 1, 0, 0, 0, 0] }));
        for r in [Request::Take { serial: 0, right: false }, Request::Take { serial: 123_456, right: true }, Request::Close] {
            assert_eq!(Request::decode(&r.encode()), Some(r));
        }
        assert_eq!(Request::decode(&[0, 1, 2]), None);
        assert_eq!(Request::decode(&[9]), None);
        // The view keeps what the server last said of the store's capacity.
        let mut view: View<()> = View::default();
        view.apply(Message::Stats { types: 128, total: 256_000, plates: vec![0; 6] }, |_, _| None);
        assert_eq!(view.stats, Some((128, 256_000, vec![0; 6])));
    }
}

// Tests of spirit fire and Demon's Dream (mod/src/fire.rs). Expected values are
// Occultism's: its loot modifiers' 2% and blocks, its datura search box, its recipe files.
#[path = "../../mod/src/fire.rs"]
pub mod fire;

#[cfg(test)]
mod fire_tests {
    use super::fire::*;

    #[test]
    fn grass_drops_a_seed_two_percent_of_the_time_unless_sheared() {
        let rolls = 1_000_000u64;
        let drops = (0..rolls).filter(|r| drops_seed("minecraft:blocks/short_grass", false, *r)).count();
        assert_eq!(drops, 20_000);
        assert!(!drops_seed("minecraft:blocks/short_grass", true, 0));
        assert!(drops_seed("minecraft:blocks/large_fern", false, 0));
        assert!(!drops_seed("minecraft:blocks/oak_leaves", false, 0));
    }

    #[test]
    fn datura_counts_within_a_block_of_the_clicked_blocks_centre() {
        // Clicked block (10, 64, -3): its centre is (10.5, 64.5, -2.5).
        assert!(near([10, 64, -3], [10.5, 65.0, -2.5])); // lying on top of it
        assert!(near([10, 64, -3], [11.5, 63.5, -1.5])); // the far corner of the box
        assert!(!near([10, 64, -3], [11.6, 65.0, -2.5]));
        assert!(!near([10, 64, -3], [10.5, 65.6, -2.5]));
    }

    #[test]
    fn spirit_fire_goes_beside_the_clicked_face_into_air_or_the_new_fire() {
        assert_eq!(beside([10, 64, -3], [0, 1, 0]), [10, 65, -3]);
        assert_eq!(beside([10, 64, -3], [-1, 0, 0]), [9, 64, -3]);
        assert!(may_light("minecraft:air"));
        assert!(may_light("minecraft:fire[age=0,east=false,north=false,south=false,up=false,west=false]"));
        assert!(!may_light("minecraft:soul_fire"));
        assert!(!may_light("minecraft:stone"));
    }

    #[test]
    fn only_a_fresh_wheat_sprout_is_taken_for_planted_datura() {
        assert!(is_sprout("minecraft:wheat[age=0]"));
        assert!(!is_sprout("minecraft:wheat[age=3]"));
        assert!(!is_sprout("occultism:datura_seeds[age=0]"));
    }

    #[test]
    fn the_fire_turns_an_item_by_the_first_recipe_that_takes_it() {
        let recipes = vec![
            FireRecipe { inputs: vec!["minecraft:andesite".into()], result: "occultism:otherstone".into(), count: 1 },
            FireRecipe { inputs: vec!["minecraft:book".into(), "minecraft:written_book".into()], result: "occultism:taboo_book".into(), count: 1 },
        ];
        let result = |item| recipe_for(&recipes, item).map(|r| r.result.as_str());
        assert_eq!(result("minecraft:andesite"), Some("occultism:otherstone"));
        assert_eq!(result("minecraft:written_book"), Some("occultism:taboo_book"));
        assert_eq!(result("occultism:otherstone"), None);
    }

    #[test]
    fn purified_chalk_drops_as_full_stacks() {
        // 5 impure chalks at 64 each: 320 chalks, five stacks of 64.
        assert_eq!(split(5 * 64, 64), vec![64; 5]);
        assert_eq!(split(70, 64), vec![64, 6]);
        assert_eq!(split(3, 64), vec![3]);
        assert!(split(0, 64).is_empty());
    }
}

#[path = "../../mod/src/recolour.rs"]
pub mod recolour;

#[cfg(test)]
mod recolour_tests {
    use super::recolour::*;

    /// 4 by 2 pixels of a 2-bit palette whose last colour is clear, the second row stored as the first's difference.
    const PALETTE: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 4, 0, 0, 0, 2, 2, 3, 0, 0, 0, 2, 198, 149, 240, 0, 0, 0, 12, 80, 76, 84, 69, 10, 20, 30, 40, 50, 60, 70, 80, 90, 1, 2, 3, 134, 203, 242, 11, 0, 0, 0, 4, 116, 82, 78, 83, 255, 255, 255, 0, 64, 42, 169, 244, 0, 0, 0, 12, 73, 68, 65, 84, 120, 218, 99, 144, 102, 98, 0, 0, 0, 89, 0, 30, 230, 128, 128, 219, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];
    /// 2 by 2 RGBA pixels, one row by the left pixel and one by Paeth's rule.
    const RGBA: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0, 0, 0, 114, 182, 13, 36, 0, 0, 0, 24, 73, 68, 65, 84, 120, 218, 99, 100, 100, 98, 254, 207, 201, 201, 201, 192, 194, 0, 4, 140, 140, 140, 12, 0, 15, 229, 1, 41, 44, 141, 22, 253, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];

    #[test]
    fn a_png_reads_as_its_pixels() {
        let p = read_png(PALETTE).unwrap();
        assert_eq!((p.width, p.height), (4, 2));
        let row = [10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 1, 2, 3, 0];
        assert_eq!(p.rgba, [row, row].concat());
        let p = read_png(RGBA).unwrap();
        assert_eq!(p.rgba, [1, 2, 3, 255, 10, 11, 12, 255, 1, 2, 3, 255, 11, 12, 13, 255]);
    }

    #[test]
    fn a_broken_png_is_refused() {
        assert_eq!(read_png(b"not a picture"), None);
        for end in 0..RGBA.len() - 12 {
            assert_eq!(read_png(&RGBA[..end]), None, "cut at {end}");
        }
        for at in 0..RGBA.len() {
            for value in [0, 1, 0x7F, 0xFF] {
                let mut broken = RGBA.to_vec();
                broken[at] = value;
                read_png(&broken);
            }
        }
    }

    fn picture(width: u32, height: u32, pixels: &[[u8; 4]]) -> Picture {
        Picture { width, height, rgba: pixels.concat() }
    }

    #[test]
    fn colours_are_swapped_and_our_pixels_drawn_over() {
        let swap = [(0x101010, 0xAA0000FF), (0xF0F0F0, 0x00BB00FF)];
        let base = picture(2, 2, &[[16, 16, 16, 255], [240, 240, 240, 255], [230, 240, 250, 255], [16, 16, 16, 0]]);
        // The third is a resource pack's colour, nearest the light one; the clear pixel stays clear.
        let made = make(&base, &swap, None);
        assert_eq!(made.rgba, [[0xAA, 0, 0, 255], [0, 0xBB, 0, 255], [0, 0xBB, 0, 255], [16, 16, 16, 0]].concat());
        // Alpha 1 takes Minecraft's pixel away, 0 leaves it.
        let own = picture(2, 2, &[[0, 0, 0, 1], [0; 4], [1, 2, 3, 255], [4, 5, 6, 255]]);
        let made = make(&base, &swap, Some(&own));
        assert_eq!(made.rgba, [[0; 4], [0, 0xBB, 0, 255], [1, 2, 3, 255], [4, 5, 6, 255]].concat());
    }

    #[test]
    fn a_larger_or_moving_texture_gives_one_frame() {
        let base = picture(2, 6, &[[7, 7, 7, 255]; 12]);
        let made = make(&base, &[], Some(&picture(1, 1, &[[1, 1, 1, 255]])));
        assert_eq!((made.width, made.height, made.rgba.len()), (2, 2, 16));
        assert!(made.rgba.chunks(4).all(|p| p == [1, 1, 1, 255]));
    }
}
