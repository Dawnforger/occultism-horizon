// Occultism's ritual particles: the portal swirl over a golden bowl while its ritual runs, the gray
// smoke around it while the ritual waits for its sacrifice or item use (`RitualWaitingParticle`), and
// the spirit-fire flames that circle the next bowl the ritual takes from, then the golden bowl
// (`GoldenSacrificialBowlBlockEntity.tick`, `Ritual.markNextIngredient`).
//
// The two particle types of Occultism's own are declared in assets/occultism/particles/ (written by
// tools/build_content.py): the flame wholly there, the smoke moved by `RitualWaiting` below.

use mod_api::*;
use std::sync::OnceLock;

pub const WAITING: &str = "occultism:ritual_waiting";
pub const FLAME: &str = "occultism:spirit_fire_flame";

/// The particle types the rituals send, resolved once at registration.
pub struct Keys {
    pub portal: ParticleKey,
    pub waiting: ParticleKey,
    pub flame: ParticleKey,
    /// The puff a leader's followers go in (`ParticleTypes.EXPLOSION`).
    pub explosion: ParticleKey,
}

static KEYS: OnceLock<Keys> = OnceLock::new();

/// Asks for the particle types, as the mod registers.
pub fn request(r: &mut dyn Registrar) {
    let _ = KEYS.set(Keys { portal: r.particle_key("minecraft:portal"), waiting: waiting_key(r), flame: r.particle_key(FLAME), explosion: r.particle_key("minecraft:explosion") });
}

// #horizon-begin: Sunrise registers a particle with its own motion as a typed particle type.
fn waiting_key(r: &mut dyn Registrar) -> ParticleKey {
    r.particle_key(WAITING)
}
// #horizon-end
// #sunrise-begin
// static WAITING_TYPE: OnceLock<ParticleType<()>> = OnceLock::new();
//
// fn waiting_key(r: &mut dyn Registrar) -> ParticleKey {
//     let waiting = r.register_particle_type::<()>(WAITING, false, ParticleMapCodec::unit(), ParticleStreamCodec::wire());
//     let _ = WAITING_TYPE.set(waiting);
//     waiting.key()
// }
// #sunrise-end

pub fn keys() -> Option<&'static Keys> {
    KEYS.get()
}

/// `count` particles of `key` around `at`, each offset by a Gaussian times `spread` and moving by
/// one times `speed`.
pub fn send(host: &mut dyn ServerHost, level: LevelRef, key: ParticleKey, at: [f64; 3], spread: [f64; 3], speed: f64, count: i32) {
    level.send_particles(host, &ParticleOptions::simple(key), None, at, spread, speed, count);
}

/// The ritual's waiting smoke (`RitualWaitingParticle`): it moves as vanilla's portal particle does,
/// falling a block onto where it was sent as it grows, in a random shade of dark gray.
pub struct RitualWaiting;

/// The smoke's shade, 0.4 to 1 of 0.3, from where it was sent: its tick has no random of its own.
fn shade(sent: [f64; 3]) -> f64 {
    let bits = (sent[0] * 7919.0 + sent[2] * 104_729.0).to_bits();
    (0.4 + 0.6 * ((bits.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f64 / f64::from(1u32 << 24))) * 0.3
}

/// Where the smoke is at `age` of `lifetime`, its colour and its size.
fn pose(sent: [f64; 3], velocity: [f64; 3], shade: f64, age: i32, lifetime: i32) -> ([f64; 3], [f32; 4], f32) {
    let f = f64::from(age) / f64::from(lifetime.max(1));
    let back = 1.0 - (-f + f * f * 2.0);
    let position = [sent[0] + velocity[0] * back, sent[1] + velocity[1] * back + (1.0 - f), sent[2] + velocity[2] * back];
    let g = shade as f32;
    let grown = 1.0 - (1.0 - f) * (1.0 - f);
    (position, [g, g, g, 1.0], (0.06 * grown) as f32)
}

// #horizon-begin: Sunrise's particles keep their own state.
use std::sync::Arc;

impl ParticleProvider for RitualWaiting {
    fn tick(&self, p: &mut ModParticle) {
        if p.age <= 1 {
            p.state = [p.position[0], p.position[1], p.position[2], shade(p.position)];
        }
        let (position, rgba, size) = pose([p.state[0], p.state[1], p.state[2]], p.velocity, p.state[3], p.age, p.lifetime);
        (p.position, p.rgba, p.size) = (position, rgba, size);
    }
}

/// The client's providers for the mod's particle types.
pub fn register_providers(event: &mut RegisterParticleProvidersEvent<'_>) {
    event.providers.register(WAITING.into(), Arc::new(RitualWaiting));
}
// #horizon-end
// #sunrise-begin
// /// One waiting smoke: where it was sent, how it moves and its shade.
// struct Smoke {
//     sent: [f64; 3],
//     velocity: [f64; 3],
//     shade: f64,
// }
//
// impl CustomParticle for Smoke {
//     fn tick(&mut self, p: &mut dyn ParticleTickView, _level: &dyn ParticleLevelView) {
//         if !p.advance_age() {
//             return;
//         }
//         let (position, rgba, size) = pose(self.sent, self.velocity, self.shade, p.age(), p.lifetime());
//         p.set_position(position);
//         p.set_rgba(rgba);
//         p.set_size(size);
//     }
// }
//
// impl ParticleProvider<()> for RitualWaiting {
//     fn create_particle(&self, spawn: &mut ParticleSpawn<'_, ()>, _particle: &mut dyn ParticleTickView) -> Option<Box<dyn CustomParticle>> {
//         Some(Box::new(Smoke { sent: spawn.position, velocity: spawn.velocity, shade: shade(spawn.position) }))
//     }
// }
//
// /// The client's providers for the mod's particle types.
// pub fn register_providers(event: &mut RegisterParticleProvidersEvent<'_>) {
//     if let Some(waiting) = WAITING_TYPE.get() {
//         event.providers.register_sprite_set(*waiting, |_| RitualWaiting);
//     }
// }
// #sunrise-end
