mod content;
mod guns;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pumpkin_plugin_api::{
    Context, EventHandler, EventPriority, EventRef, ItemStack, Plugin, PluginId, PluginMetadata,
    Server, TextComponent,
    events::PlayerInteractEvent,
    host::{
        common::{GameMode, Hand, NbtTag, NbtTree},
        damage_types::DamageType,
        event::InteractAction,
        particles::Particle,
        player::Player,
        sounds::{Sound, SoundCategory},
    },
};
use wasip3::clocks::monotonic_clock;

use guns::{Gun, direction, gun_named, jitter};

/// When each player may act again, in nanoseconds.
type Ready = Arc<Mutex<BTreeMap<String, u64>>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn tag(stack: &ItemStack, space: &str, key: &str) -> Option<NbtTag> {
    let tree = stack.get_custom_data(space.into(), key.into()).await?;
    tree.tags.into_iter().nth(tree.root as usize)
}

async fn item_id(stack: &ItemStack) -> Option<String> {
    match tag(stack, "nexusbridge", "id").await? {
        NbtTag::StringTag(id) => Some(id),
        _ => None,
    }
}

async fn loaded(stack: &ItemStack) -> i32 {
    match tag(stack, "armory", "ammo").await {
        Some(NbtTag::Int(n)) => n,
        _ => 0,
    }
}

async fn save(player: &Player, hand: Hand, stack: ItemStack, ammo: i32) {
    let tree = NbtTree {
        root: 0,
        tags: vec![NbtTag::Int(ammo)],
    };
    stack
        .set_custom_data("armory".into(), "ammo".into(), tree)
        .await;
    player
        .get_inventory()
        .set_item_in_hand(hand, Some(stack))
        .await;
}

/// Removes up to `wanted` rounds from the inventory and returns how many.
async fn take_rounds(player: &Player, wanted: i32) -> i32 {
    if player.get_gamemode() == GameMode::Creative {
        return wanted;
    }
    let inventory = player.get_inventory();
    let mut taken = 0;
    for (slot, held) in inventory.get_storage_contents().into_iter().enumerate() {
        if taken >= wanted {
            break;
        }
        let Some(stack) = held else { continue };
        if item_id(&stack).await.as_deref() != Some("armory:rounds") {
            continue;
        }
        let count = i32::from(stack.get_count().await);
        let used = count.min(wanted - taken);
        taken += used;
        let left = (count - used) as u8;
        stack.set_count(left).await;
        inventory
            .as_inventory()
            .set_item(slot as u32, (left > 0).then_some(stack))
            .await;
    }
    taken
}

async fn shoot(player: &Player, gun: Gun, seed: &mut u64) {
    let world = player.get_world();
    let shooter = player.as_entity();
    let own = shooter.get_uuid();
    let eye = shooter.get_eye_position();
    world.play_sound(
        Sound::ItemCrossbowShoot,
        SoundCategory::Players,
        eye,
        1.5,
        gun.pitch,
    );

    // Pellets are added up per target, so hit immunity does not eat them.
    let mut hits = Vec::new();
    for _ in 0..gun.pellets {
        let yaw = player.get_yaw() + jitter(seed) * gun.spread;
        let pitch = player.get_pitch() + jitter(seed) * gun.spread;
        let (x, y, z) = direction(yaw, pitch);
        let at = |d: f64| (eye.0 + x * d, eye.1 + y * d, eye.2 + z * d);
        // Walls stop bullets.
        let reach = world
            .ray_trace_block(eye, at(gun.range), false)
            .map_or(gun.range, |hit| {
                let (bx, by, bz) = hit.hit_pos;
                ((bx - eye.0).powi(2) + (by - eye.1).powi(2) + (bz - eye.2).powi(2)).sqrt()
            });
        let target = world
            .ray_trace_entities(eye, at(reach))
            .into_iter()
            .filter(|h| {
                let id = h.entity.get_uuid();
                (id.high, id.low) != (own.high, own.low) && h.entity.as_living().is_some()
            })
            .min_by(|a, b| a.distance.total_cmp(&b.distance));
        let end = target.as_ref().map_or(reach, |t| t.distance);
        let mut d = 2.0;
        while d < end.min(24.0) {
            world.spawn_particle(Particle::Crit, at(d), (0.0, 0.0, 0.0), 0.0, 1);
            d += 2.0;
        }
        if let Some(target) = target {
            let id = target.entity.get_uuid();
            match hits
                .iter_mut()
                .find(|(key, _, _)| *key == (id.high, id.low))
            {
                Some((_, _, total)) => *total += gun.damage,
                None => hits.push(((id.high, id.low), target.entity, gun.damage)),
            }
        }
    }
    for (_, entity, damage) in hits {
        if let Some(living) = entity.as_living() {
            living.damage(damage, DamageType::MobProjectile).await;
        }
    }
}

struct Trigger(Ready);
impl EventHandler<PlayerInteractEvent> for Trigger {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        let Ok(mut data) = event.get() else { return };
        if data.cancelled
            || !matches!(
                data.action,
                InteractAction::RightClickAir | InteractAction::RightClickBlock
            )
        {
            return;
        }
        let player = &data.player;
        let Some(stack) = player.get_item_in_hand(data.hand) else {
            return;
        };
        let Some(id) = item_id(&stack).await else {
            return;
        };
        let Some(gun) = id.strip_prefix("armory:").and_then(gun_named) else {
            return;
        };

        // The cooldown also swallows the second packet of a single click.
        let name = player.get_name();
        let now = monotonic_clock::now();
        if lock(&self.0).get(&name).is_none_or(|&ready| now >= ready) {
            let ammo = loaded(&stack).await.min(gun.magazine);
            let sneaking = player.as_entity().is_sneaking();
            let (message, wait) = if ammo == 0 || (sneaking && ammo < gun.magazine) {
                let added = take_rounds(player, gun.magazine - ammo).await;
                if added > 0 {
                    save(player, data.hand, stack, ammo + added).await;
                    (
                        format!("Reloading... {}/{}", ammo + added, gun.magazine),
                        gun.reload_ms,
                    )
                } else {
                    let eye = player.as_entity().get_eye_position();
                    player.get_world().play_sound(
                        Sound::BlockDispenserFail,
                        SoundCategory::Players,
                        eye,
                        1.0,
                        1.4,
                    );
                    ("Out of rounds".to_string(), 500)
                }
            } else {
                let mut seed = now | 1;
                shoot(player, gun, &mut seed).await;
                save(player, data.hand, stack, ammo - 1).await;
                (
                    format!("{} {}/{}", gun.title, ammo - 1, gun.magazine),
                    gun.fire_ms,
                )
            };
            player.send_system_message(TextComponent::text(&message), true);
            lock(&self.0).insert(name, monotonic_clock::now() + wait * 1_000_000);
        }
        data.cancelled = true;
        let _ = event.set(data);
    }
}

struct NexusArmory;

impl Plugin for NexusArmory {
    fn new() -> Self {
        NexusArmory
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "NexusArmory".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["NexusStudios".into()],
            description: "Blocky blasters for vanilla clients".into(),
            dependencies: vec!["NexusBridge".into()],
            permissions: vec![],
        }
    }

    async fn on_load(&self, context: Context) -> pumpkin_plugin_api::Result<()> {
        content::content().register().await?;
        context.register_event_handler::<PlayerInteractEvent, _>(
            Trigger(Ready::default()),
            EventPriority::Normal,
            true,
        );
        Ok(())
    }

    // Firing is handled above; NexusBridge only needs an answer.
    async fn handle_ipc_message(
        &self,
        sender: PluginId,
        message: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        nexusbridge_sdk::handle(&sender, &message, |_| nexusbridge_sdk::Reply::default())
    }
}

pumpkin_plugin_api::register_plugin!(NexusArmory);
