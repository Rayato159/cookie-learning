use bevy::{platform::collections::HashMap, prelude::*};
use bevy_ecs_tilemap::prelude::*;
use rand::{Rng, rng, seq::IndexedRandom};

const ROWS: u32 = 3;
const COLS: u32 = 3;
const TILE_SIZE: f32 = 128.0;

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameState {
    #[default]
    Reset,
    Training,
    Testing,
    Playing,
    Pause,
}

#[derive(Debug, Default, Component)]
struct Cookie(u32, u32);

#[derive(Debug, Default, Component)]
struct Crabby(u32, u32);

// Qlearning components
const ACTIONS: [Action; 4] = [Action::Up, Action::Down, Action::Left, Action::Right];

#[derive(Debug, Default, Resource)]
struct IterationCounter(u32);

const MAX_ITERATIONS: u32 = 20;

#[derive(Resource)]
struct QConfig {
    pub alpha: f32, // learning rate
    pub gamma: f32, // discount factor
    pub epsilon: f32,
    pub epsilon_min: f32,
    pub epsilon_decay: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PosState {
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

#[derive(Message)]
struct UpdateQMessage {
    state: PosState,
    action: Action,
    reward: f32,
    next_state: PosState,
}

fn main() {
    App::new()
        .insert_resource(QConfig {
            alpha: 0.2,
            gamma: 0.9,
            epsilon: 1.0,
            epsilon_min: 0.1,
            epsilon_decay: 0.95,
        })
        .insert_resource(QTable::default())
        .insert_resource(IterationCounter::default())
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
        .add_message::<UpdateQMessage>()
        .add_systems(
            Startup,
            (camera_setup, floor_setup, cookie_setup, crabby_setup).chain(),
        )
        .add_systems(Update, start_learning)
        .add_systems(Update, train.run_if(in_state(GameState::Training)))
        .add_systems(Update, test_run.run_if(in_state(GameState::Testing)))
        .add_systems(
            Update,
            (walk, update_q).run_if(in_state(GameState::Playing)),
        )
        .add_systems(OnEnter(GameState::Reset), reset)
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
        game_state.set(GameState::Training);
    }

    if keyboard_input.just_pressed(KeyCode::KeyT) {
        game_state.set(GameState::Testing);
    }

    if keyboard_input.just_pressed(KeyCode::KeyR) {
        game_state.set(GameState::Reset);
    }

    if keyboard_input.just_pressed(KeyCode::KeyP) {
        game_state.set(GameState::Playing);
    }
}

fn walk(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut crabby_query: Query<(&mut Transform, &mut Crabby), With<Crabby>>,
    mut update_q_message: MessageWriter<UpdateQMessage>,
    cookie_query: Query<&Cookie, With<Cookie>>,
) {
    let Ok((mut transform, mut crabby)) = crabby_query.single_mut() else {
        return;
    };

    let Ok(cookie) = cookie_query.single() else {
        return;
    };

    let state = PosState {
        x: crabby.0,
        y: crabby.1,
    };

    let mut raw_action: Option<Action> = None;

    if keyboard_input.just_pressed(KeyCode::KeyW) {
        if crabby.1 + 1 < ROWS && transform.translation.y >= -TILE_SIZE {
            crabby.1 += 1;
            transform.translation.y += TILE_SIZE;
            raw_action = Some(Action::Up);
        }
    }

    if keyboard_input.just_pressed(KeyCode::KeyS) {
        if crabby.1 > 0 && transform.translation.y - TILE_SIZE >= -TILE_SIZE {
            crabby.1 -= 1;
            transform.translation.y -= TILE_SIZE;
            raw_action = Some(Action::Down);
        }
    }

    if keyboard_input.just_pressed(KeyCode::KeyA) {
        if crabby.0 > 0 && transform.translation.x - TILE_SIZE >= -TILE_SIZE {
            crabby.0 -= 1;
            transform.translation.x -= TILE_SIZE;
            raw_action = Some(Action::Left);
        }
    }

    if keyboard_input.just_pressed(KeyCode::KeyD) {
        if crabby.0 + 1 < COLS && transform.translation.x + TILE_SIZE <= TILE_SIZE {
            crabby.0 += 1;
            transform.translation.x += TILE_SIZE;
            raw_action = Some(Action::Right);
        }
    }

    let next_state = PosState {
        x: crabby.0,
        y: crabby.1,
    };

    let reward = if (crabby.0, crabby.1) == (cookie.0, cookie.1) {
        10.0
    } else {
        -1.0
    };

    if let Some(action) = raw_action {
        update_q_message.write(UpdateQMessage {
            state,
            action,
            reward,
            next_state,
        });
    }
}

fn update_q(
    mut messages: MessageReader<UpdateQMessage>,
    mut q_table: ResMut<QTable>,
    q_config: Res<QConfig>,
) {
    for msg in messages.read() {
        // === 1. Read old Q(s,a) ===
        let key = (msg.state.x, msg.state.y, msg.action);
        let old_q = *q_table.table.get(&key).unwrap_or(&0.0);

        // === 2. Compute max_{a'} Q(s', a') ===
        let max_q_next_raw = ACTIONS
            .iter()
            .map(|a| {
                *q_table
                    .table
                    .get(&(msg.next_state.x, msg.next_state.y, *a))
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

        let new_q = old_q + alpha * (msg.reward + gamma * max_q_next - old_q);
        info!(
            "{:?} = {:?} + {:?} * ({:?} + {:?} * {:?} - {:?})",
            new_q, old_q, alpha, msg.reward, gamma, max_q_next, old_q
        );

        // === 4. Write back ===
        q_table.table.insert(key, new_q);

        info!(
            "Q({:?}, {:?}, {:?}) = {:?} → {:?}",
            msg.state.x, msg.state.y, msg.action, old_q, new_q
        );
    }
}

fn train(
    mut crabby_query: Query<(&mut Transform, &mut Crabby), With<Crabby>>,
    cookie_query: Query<&Cookie>,
    mut iteration_counter: ResMut<IterationCounter>,
    mut game_state: ResMut<NextState<GameState>>,
    mut q_table: ResMut<QTable>,
    mut q_config: ResMut<QConfig>,
) {
    // ===== Stop condition =====
    if iteration_counter.0 >= MAX_ITERATIONS {
        game_state.set(GameState::Reset);
        return;
    }

    let Ok(cookie) = cookie_query.single() else {
        return;
    };

    let Ok((mut transform, mut crabby)) = crabby_query.single_mut() else {
        return;
    };

    // ===== Current state =====
    let state = PosState {
        x: crabby.0,
        y: crabby.1,
    };

    // ===== Epsilon-Greedy Action Selection =====
    let mut rng = rng();

    let action = if rng.random::<f32>() < q_config.epsilon {
        // Explore
        *ACTIONS.choose(&mut rng).unwrap()
    } else {
        // Exploit
        ACTIONS
            .iter()
            .max_by(|a, b| {
                let qa = q_table.table.get(&(state.x, state.y, **a)).unwrap_or(&0.0);
                let qb = q_table.table.get(&(state.x, state.y, **b)).unwrap_or(&0.0);
                qa.partial_cmp(qb).unwrap()
            })
            .copied()
            .unwrap()
    };

    // ===== Environment Step =====
    match action {
        Action::Up => {
            if crabby.1 + 1 < ROWS {
                crabby.1 += 1;
                transform.translation.y += TILE_SIZE;
            }
        }
        Action::Down => {
            if crabby.1 > 0 {
                crabby.1 -= 1;
                transform.translation.y -= TILE_SIZE;
            }
        }
        Action::Left => {
            if crabby.0 > 0 {
                crabby.0 -= 1;
                transform.translation.x -= TILE_SIZE;
            }
        }
        Action::Right => {
            if crabby.0 + 1 < COLS {
                crabby.0 += 1;
                transform.translation.x += TILE_SIZE;
            }
        }
    }

    // ===== Next state
    let next_state = PosState {
        x: crabby.0,
        y: crabby.1,
    };

    // ===== Reward =====
    let reward = if (crabby.0, crabby.1) == (cookie.0, cookie.1) {
        10.0
    } else {
        -1.0
    };

    // ===== Read Q(s,a) =====
    let key = (state.x, state.y, action);
    let old_q = *q_table.table.get(&key).unwrap_or(&0.0);

    // ===== max_a' Q(s', a') =====
    let max_q_next = ACTIONS
        .iter()
        .map(|a| {
            *q_table
                .table
                .get(&(next_state.x, next_state.y, *a))
                .unwrap_or(&0.0)
        })
        .fold(0.0, f32::max);

    // ===== Bellman Update =====
    let alpha = q_config.alpha;
    let gamma = q_config.gamma;

    let new_q = old_q + alpha * (reward + gamma * max_q_next - old_q);

    q_table.table.insert(key, new_q);

    info!(
        "Q UPDATE | ε={:.3} | {:?} @ ({},{}) | {} → {}",
        q_config.epsilon, action, state.x, state.y, old_q, new_q
    );

    // ===== Episode End =====
    if reward > 0.0 {
        crabby.0 = 0;
        crabby.1 = 0;
        transform.translation = Vec3::new(-TILE_SIZE, -TILE_SIZE, 2.0);

        iteration_counter.0 += 1;

        q_config.epsilon = (q_config.epsilon * q_config.epsilon_decay).max(q_config.epsilon_min);
    }
}

fn test_run(
    mut timer: ResMut<StepTimer>,
    time: Res<Time>,
    mut crabby_query: Query<(&mut Transform, &mut Crabby)>,
    cookie_query: Query<&Cookie>,
    q_table: Res<QTable>,
    current_state: Res<State<GameState>>,
    mut game_state: ResMut<NextState<GameState>>,
) {
    if !timer.0.tick(time.delta()).is_finished() {
        return;
    }

    let mut steps = 0;
    let max_steps = 20; // safety stop

    if *current_state == GameState::Testing {
        let Ok(cookie) = cookie_query.single() else {
            return;
        };

        let Ok((mut transform, mut crabby)) = crabby_query.single_mut() else {
            return;
        };

        if steps > max_steps {
            info!("Stopped—too many steps, maybe bad Q table.");
            return;
        }

        steps += 1;

        let state = PosState {
            x: crabby.0,
            y: crabby.1,
        };

        // find best action = argmax Q
        let mut best_action = Action::Up;
        let mut best_q = f32::NEG_INFINITY;

        for a in &ACTIONS {
            let key = (state.x, state.y, *a);
            let q = *q_table.table.get(&key).unwrap_or(&0.0);

            if q > best_q {
                best_q = q;
                best_action = *a;
            }
        }

        info!(
            "Test step {}: From {:?}, choose {:?} (Q={})",
            steps, state, best_action, best_q
        );

        match best_action {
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

        // check cookie
        if (crabby.0, crabby.1) == (cookie.0, cookie.1) {
            game_state.set(GameState::Pause);
            return;
        }
    } else {
        game_state.set(GameState::Pause);
        return;
    }
}

fn reset(
    mut crabby_query: Query<(&mut Transform, &mut Crabby), With<Crabby>>,
    mut iteration_counter: ResMut<IterationCounter>,
) {
    let Ok((mut transform, mut crabby)) = crabby_query.single_mut() else {
        return;
    };

    crabby.0 = 0;
    crabby.1 = 0;

    transform.translation = Vec3::new(-TILE_SIZE, -TILE_SIZE, 2.0);

    iteration_counter.0 = 0;
}
