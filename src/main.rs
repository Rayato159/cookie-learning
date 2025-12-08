use bevy::{platform::collections::HashMap, prelude::*};
use bevy_ecs_tilemap::prelude::*;
use rand::{rng, seq::IndexedRandom};

const ROWS: u32 = 3;
const COLS: u32 = 3;
const TILE_SIZE: f32 = 128.0;

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameState {
    #[default]
    Pause,
    Playing,
}

#[derive(Debug, Default, Component)]
struct Cookie(u32, u32);

#[derive(Debug, Default, Component)]
struct Crabby(u32, u32);

// Qlearning components
const ACTIONS: [Action; 4] = [Action::Up, Action::Down, Action::Left, Action::Right];

#[derive(Resource)]
struct QConfig {
    alpha: f32, // learning rate
    gamma: f32, // discount factor
}

#[derive(Message)]
struct MoveMessage {
    action: Action,
    state: State,
    next_state: State,
    reward: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct State {
    x: u32,
    y: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Resource, Default)]
struct QTable {
    table: HashMap<(u32, u32, Action), f32>,
}

#[derive(Resource)]
struct StepTimer(Timer);

fn main() {
    App::new()
        .insert_resource(QConfig {
            alpha: 0.2,
            gamma: 0.9,
        })
        .insert_resource(QTable::default())
        .insert_resource(StepTimer(Timer::from_seconds(0.05, TimerMode::Repeating)))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: String::from("Cookie Learning"),
                        ..Default::default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
        )
        .add_plugins(TilemapPlugin)
        .init_state::<GameState>()
        .add_message::<MoveMessage>()
        .add_systems(
            Startup,
            (camera_setup, floor_setup, cookie_setup, crabby_setup).chain(),
        )
        .add_systems(Update, start_learning)
        .add_systems(
            Update,
            (move_crabby, update_q).run_if(in_state(GameState::Playing)),
        )
        .add_systems(Update, check_the_result.run_if(in_state(GameState::Pause)))
        .run();
}

fn camera_setup(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn floor_setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    let texture_handle: Handle<Image> = asset_server.load("tile.png");

    let map_size = TilemapSize { x: COLS, y: ROWS };

    let tilemap_entity = commands.spawn_empty().id();

    let mut tile_storage = TileStorage::empty(map_size);

    for x in 0..map_size.x {
        for y in 0..map_size.y {
            let tile_pos = TilePos { x, y };
            let tile_entity = commands
                .spawn(TileBundle {
                    position: tile_pos,
                    tilemap_id: TilemapId(tilemap_entity),
                    ..Default::default()
                })
                .id();
            tile_storage.set(&tile_pos, tile_entity);
        }
    }

    let tile_size = TilemapTileSize {
        x: TILE_SIZE,
        y: TILE_SIZE,
    };
    let grid_size = tile_size.into();
    let map_type = TilemapType::default();

    commands.entity(tilemap_entity).insert(TilemapBundle {
        grid_size,
        size: map_size,
        storage: tile_storage,
        map_type,
        texture: TilemapTexture::Single(texture_handle),
        tile_size,
        anchor: TilemapAnchor::Center,
        ..Default::default()
    });
}

fn cookie_setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    let texture_handle: Handle<Image> = asset_server.load("cookie.png");

    commands.spawn((
        Cookie(2, 2),
        Sprite {
            image: texture_handle,
            custom_size: Some(Vec2::splat(60.0)),
            ..default()
        },
        Transform::from_translation(Vec3::new(TILE_SIZE, TILE_SIZE, 2.0)),
    ));
}

fn crabby_setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    let texture_handle: Handle<Image> = asset_server.load("crabby.png");

    commands.spawn((
        Crabby(0, 0),
        Sprite {
            image: texture_handle,
            custom_size: Some(Vec2::splat(80.0)),
            ..default()
        },
        Transform::from_translation(Vec3::new(-TILE_SIZE, -TILE_SIZE, 3.0)),
    ));
}

fn start_learning(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut game_state: ResMut<NextState<GameState>>,
) {
    if keyboard_input.just_pressed(KeyCode::Space) {
        game_state.set(GameState::Playing);
    }

    if keyboard_input.just_pressed(KeyCode::KeyP) {
        game_state.set(GameState::Pause);
    }
}

fn move_crabby(
    mut timer: ResMut<StepTimer>,
    time: Res<Time>,
    mut crabby_query: Query<(&mut Transform, &mut Crabby), With<Crabby>>,
    mut move_message: MessageWriter<MoveMessage>,
    cookie_query: Query<&Cookie>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    // tick timer
    if !timer.0.tick(time.delta()).is_finished() {
        return;
    }

    let Ok(cookie) = cookie_query.single() else {
        return;
    };

    let Ok((mut transform, mut crabby)) = crabby_query.single_mut() else {
        return;
    };

    // Random action selection
    let mut rng = rng();
    let action = ACTIONS.choose(&mut rng).unwrap();
    
    let state = State {
        x: crabby.0,
        y: crabby.1,
    };

    match action {
        Action::Up => {
            if crabby.1 + 1 < ROWS && transform.translation.y >= -TILE_SIZE {
                crabby.1 += 1;
                transform.translation.y += TILE_SIZE;
            }
        }
        Action::Down => {
            if crabby.1 > 0 && transform.translation.y - TILE_SIZE >= -TILE_SIZE {
                crabby.1 -= 1;
                transform.translation.y -= TILE_SIZE;
            }
        }
        Action::Left => {
            if crabby.0 > 0 && transform.translation.x - TILE_SIZE >= -TILE_SIZE {
                crabby.0 -= 1;
                transform.translation.x -= TILE_SIZE;
            }
        }
        Action::Right => {
            if crabby.0 + 1 < COLS && transform.translation.x + TILE_SIZE <= TILE_SIZE {
                crabby.0 += 1;
                transform.translation.x += TILE_SIZE;
            }
        }
    }

    let next_state_val = State {
        x: crabby.0,
        y: crabby.1,
    };
    
    let reward = if (crabby.0, crabby.1) == (cookie.0, cookie.1) {
        10.0
    } else {
        -1.0
    };

    // write RL step
    move_message.write(MoveMessage {
        action: *action,
        state,
        next_state: next_state_val,
        reward,
    });

    // Goal checking
    if reward > 0.0 {
        info!("COOKIE GET! Episode finished.");

        // End game
        next_state.set(GameState::Pause);

        crabby.0 = 0;
        crabby.1 = 0;
    }
}

fn update_q(
    mut q_table: ResMut<QTable>,
    q_config: Res<QConfig>,
    mut move_message: MessageReader<MoveMessage>,
) {
    for message in move_message.read() {
        let MoveMessage {
            action,
            state,
            next_state,
            reward,
        } = *message;

        // === 1. Read old Q(s,a) ===
        let key = (state.x, state.y, action);
        let old_q = *q_table.table.get(&key).unwrap_or(&0.0);

        // === 2. Compute max_{a'} Q(s', a') ===
        let max_q_next = ACTIONS
            .iter()
            .map(|a| {
                *q_table
                    .table
                    .get(&(next_state.x, next_state.y, *a))
                    .unwrap_or(&0.0)
            })
            .fold(f32::NEG_INFINITY, f32::max);
            
        let max_q_next = if max_q_next_raw.is_infinite() {
            0.0
        } else {
            max_q_next_raw
        };

        // === 3. Bellman update ===
        let alpha = q_config.alpha;
        let gamma = q_config.gamma;

        let new_q = old_q + alpha * (reward + gamma * max_q_next - old_q);

        // === 4. Write back ===
        q_table.table.insert(key, new_q);

        info!(
            "UPDATE Q: {:?} at ({},{}) = {} → {}",
            action, state.x, state.y, old_q, new_q
        );
    }
}

fn check_the_result(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut crabby_query: Query<(&mut Transform, &mut Crabby), With<Crabby>>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyR) {
        let Ok((mut transform, mut crabby)) = crabby_query.single_mut() else {
            return;
        };

        crabby.0 = 0;
        crabby.1 = 0;

        transform.translation = Vec3::new(-TILE_SIZE, -TILE_SIZE, 2.0);
    }
}
