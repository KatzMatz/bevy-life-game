use std::time::Duration;

use bevy::{
    app::{App, Startup},
    prelude::*,
    time::{Timer, TimerMode},
    DefaultPlugins,
};
use grid::GridCell;
use rand::Rng;

mod grid;

#[derive(Resource, Clone, Copy, Debug)]
struct GameConfig {
    width: usize,
    height: usize,
    cell_size: f32,
    initial_density: f64,
    update_interval_millis: u64,
}

impl GameConfig {
    pub fn window_width(&self) -> f32 {
        self.width as f32 * self.cell_size
    }

    pub fn window_height(&self) -> f32 {
        self.height as f32 * self.cell_size
    }
}

#[derive(Resource)]
struct GridUpdateTimer(Timer);

#[derive(Component)]
struct ResetButton;

fn spawn_grid(commands: &mut Commands, config: &Res<GameConfig>) {
    let offset = Vec3::new(
        -(config.window_width() - config.cell_size) / 2.0,
        -(config.window_height() - config.cell_size) / 2.0,
        0.0,
    );

    let mut rng = rand::thread_rng();

    for x in 0..config.width {
        for y in 0..config.height {
            let position = Vec3::new(
                x as f32 * config.cell_size,
                y as f32 * config.cell_size,
                0.0,
            ) + offset;

            commands.spawn((
                SpriteBundle {
                    sprite: Sprite {
                        color: Color::BLACK,
                        custom_size: Some(Vec2::new(config.cell_size, config.cell_size)),
                        ..Default::default()
                    },
                    transform: Transform::from_translation(position),
                    ..Default::default()
                },
                GridCell::new(x, y, rng.gen_bool(config.initial_density)),
            ));
        }
    }
}

fn reset_game(
    mut commands: Commands,
    query: Query<Entity, With<GridCell>>,
    mut interaction_query: Query<&Interaction, (Changed<Interaction>, With<ResetButton>)>,
    config: Res<GameConfig>,
) {
    for interaction in &mut interaction_query {
        if *interaction == Interaction::Pressed {
            for entity in query.iter() {
                commands.entity(entity).despawn();
            }
            spawn_grid(&mut commands, &config);
        }
    }
}

fn update_grid_cell(
    mut query: Query<&mut GridCell>,
    time: Res<Time>,
    mut timer: ResMut<GridUpdateTimer>,
    config: Res<GameConfig>,
) {
    if timer.0.tick(time.delta()).just_finished() {
        let mut alive = vec![false; config.width * config.height];
        for cell in query.iter() {
            alive[cell.y * config.width + cell.x] = cell.is_alive;
        }

        for mut cell in query.iter_mut() {
            let mut neighbors = 0;
            for dy in [config.height - 1, 0, 1] {
                for dx in [config.width - 1, 0, 1] {
                    if (dx, dy) == (0, 0) {
                        continue;
                    }
                    let nx = (cell.x + dx) % config.width;
                    let ny = (cell.y + dy) % config.height;
                    neighbors += alive[ny * config.width + nx] as u32;
                }
            }

            let next = matches!((cell.is_alive, neighbors), (true, 2 | 3) | (false, 3));
            if cell.is_alive != next {
                cell.is_alive = next;
            }
        }
    }
}

fn update_grid_visuals(mut query: Query<(&GridCell, &mut Sprite), Changed<GridCell>>) {
    for (cell, mut sprite) in query.iter_mut() {
        sprite.color = if cell.is_alive {
            Color::WHITE
        } else {
            Color::BLACK
        };
    }
}

fn setup(mut commands: Commands, config: Res<GameConfig>) {
    commands.spawn(Camera2dBundle::default());
    info!("{:?}", config);

    spawn_grid(&mut commands, &config);
}

fn setup_ui(mut commands: Commands) {
    commands
        .spawn(NodeBundle {
            style: Style {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexEnd,
                ..Default::default()
            },
            ..Default::default()
        })
        .with_children(|parent| {
            parent
                .spawn((
                    ButtonBundle {
                        style: Style {
                            width: Val::Px(150.0),
                            height: Val::Px(60.0),
                            margin: UiRect::all(Val::Px(20.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        background_color: Color::srgb(0.15, 0.15, 0.15).into(),
                        ..Default::default()
                    },
                    ResetButton,
                ))
                .with_children(|parent| {
                    parent.spawn(TextBundle::from("Reset"));
                });
        });
}

fn main() {
    let game_config = GameConfig {
        width: 50,
        height: 50,
        cell_size: 10.0,
        initial_density: 0.3,
        update_interval_millis: 100,
    };

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: String::from("Rust Life Game on Bevy"),
                resolution: (game_config.window_width(), game_config.window_height()).into(),
                ..Default::default()
            }),
            ..Default::default()
        }))
        .insert_resource(game_config)
        .insert_resource(GridUpdateTimer(Timer::new(
            Duration::from_millis(game_config.update_interval_millis),
            TimerMode::Repeating,
        )))
        .add_systems(Startup, (setup, setup_ui))
        .add_systems(
            Update,
            (reset_game, update_grid_cell, update_grid_visuals).chain(),
        )
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 指定したセルだけを生存させ、1世代進めた後の生存セルを返す
    fn run(w: usize, h: usize, live: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let mut app = App::new();
        app.insert_resource(GameConfig {
            width: w,
            height: h,
            cell_size: 10.0,
            initial_density: 0.0,
            update_interval_millis: 100,
        })
        .insert_resource(GridUpdateTimer(Timer::new(
            Duration::from_millis(100),
            TimerMode::Repeating,
        )))
        .init_resource::<Time>()
        .add_systems(Startup, |mut c: Commands, cfg: Res<GameConfig>| {
            spawn_grid(&mut c, &cfg)
        })
        .add_systems(Update, update_grid_cell);
        app.update();
        let live = live.to_vec();
        let world = app.world_mut();
        let mut q = world.query::<&mut GridCell>();
        for mut c in q.iter_mut(world) {
            c.is_alive = live.contains(&(c.x, c.y));
        }
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(100));
        app.update();
        let world = app.world_mut();
        let mut v: Vec<_> = q
            .iter(world)
            .filter(|c| c.is_alive)
            .map(|c| (c.x, c.y))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn blinker_square() {
        assert_eq!(
            run(50, 50, &[(10, 20), (10, 21), (10, 22)]),
            vec![(9, 21), (10, 21), (11, 21)]
        );
    }

    #[test]
    fn block_square() {
        let b = [(10, 20), (10, 21), (11, 20), (11, 21)];
        assert_eq!(run(50, 50, &b), b.to_vec());
    }

    #[test]
    fn block_rect() {
        let b = [(10, 20), (10, 21), (11, 20), (11, 21)];
        assert_eq!(run(60, 50, &b), b.to_vec());
    }
}
