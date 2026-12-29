//! A crowd in two rooms with narrow doors. Everybody has somewhere to be, and nobody walks into
//! anybody else.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use demos::{Log, demo, palette};
use ouranos_grid::{GridMap, GridPlugin, GridSystems, Pathfinder, WalkMessage, WalkReport, Walker};
use ouranos_rng::{Draw, SeededRng};

const TILE: f32 = 40.0;
/// Where cell (0, 0) is, at the bottom left.
const ORIGIN: Vec2 = Vec2::new(-600.0, -300.0);

/// From the top row to the bottom one. `#` is a wall, and `~` is mud.
const LEVEL: [&str; 13] = [
    "...........#............",
    "...........#............",
    "...####....#....~~~~....",
    "...#............~~~~~...",
    "...#..#....#....~~~~~...",
    "......#....#.....~~~....",
    "####.##....####.####.###",
    "...........#............",
    "...........#............",
    "....~~~....#....#####...",
    "...~~~~~........#.......",
    "....~~~....#....#.......",
    "...........#............",
];

const NAMES: [(&str, IVec2); 8] = [
    ("Ada", IVec2::new(1, 11)),
    ("Bo", IVec2::new(9, 10)),
    ("Cy", IVec2::new(14, 11)),
    ("Dot", IVec2::new(22, 8)),
    ("Eli", IVec2::new(1, 1)),
    ("Fay", IVec2::new(9, 4)),
    ("Gus", IVec2::new(13, 1)),
    ("Hal", IVec2::new(21, 1)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ground {
    Floor,
    Mud,
    Wall,
}

#[derive(Resource)]
struct Level {
    /// Row by row, the lowest first.
    ground: Vec<Vec<Ground>>,
}

impl Level {
    fn new() -> Self {
        let row = |row: &&str| {
            let ground = row.chars().map(|sign| match sign {
                '#' => Ground::Wall,
                '~' => Ground::Mud,
                _ => Ground::Floor,
            });
            ground.collect()
        };
        Self {
            ground: LEVEL.iter().rev().map(row).collect(),
        }
    }

    fn at(&self, cell: IVec2) -> Option<Ground> {
        let row = self.ground.get(usize::try_from(cell.y).ok()?)?;
        row.get(usize::try_from(cell.x).ok()?).copied()
    }

    /// Builds a wall, or tears one down. Not outside of the level.
    fn toggle_wall(&mut self, cell: IVec2) {
        if let Some(ground) = self.at(cell) {
            self.ground[cell.y as usize][cell.x as usize] = match ground {
                Ground::Wall => Ground::Floor,
                _ => Ground::Wall,
            };
        }
    }
}

impl Level {
    /// Whether a step goes past the corner of a wall. The pathfinder never does, but a path of your
    /// own isn't checked for that.
    fn cuts_corner(&self, from: IVec2, way: IVec2) -> bool {
        let is_wall = |beside| self.cost(from + beside).is_none();
        way.x != 0 && way.y != 0 && (is_wall(way.with_x(0)) || is_wall(way.with_y(0)))
    }
}

impl GridMap for Level {
    fn cost(&self, cell: IVec2) -> Option<u32> {
        match self.at(cell)? {
            Ground::Floor => Some(1),
            Ground::Mud => Some(2),
            Ground::Wall => None,
        }
    }
}

type WalkerMut<'w, 's> = ouranos_grid::WalkerMut<'w, 's, Level>;

#[derive(Component)]
struct Person {
    name: &'static str,
    color: Color,
    /// Cells per second on a floor. In mud it is half of that.
    speed: f32,
}

#[derive(Component)]
struct Player {
    /// The way it last walked.
    way: IVec2,
}

/// Goes to one place after another.
#[derive(Component)]
struct Wanderer {
    goal: IVec2,
    /// How long until it sets off again.
    pause: f32,
}

#[derive(Component)]
struct Tile(IVec2);

/// Whether everybody comes to the player.
#[derive(Resource, Default)]
struct IsCalled(bool);

/// Whether the cells that the player can get to are marked.
#[derive(Resource, Default)]
struct IsMarked(bool);

#[derive(Resource)]
struct Dice(SeededRng);

impl Dice {
    /// Any cell where one can stand.
    fn place(&mut self, level: &Level) -> IVec2 {
        loop {
            let (x, y) = (self.0.int(0..=23), self.0.int(0..=12));
            if level.cost(ivec2(x, y)).is_some() {
                return ivec2(x, y);
            }
        }
    }
}

fn middle(cell: Vec2) -> Vec2 {
    ORIGIN + cell * TILE
}

fn main() {
    demo(
        "Grid",
        "W A S D  walk    Left click  walk there    J  walk on until something is in the way\n\
         Right click  build a wall or tear it down    K  the same, in front of you\n\
         Q  call everybody to you, or let them go    E  find ways in four directions or in eight\n\
         R  mark every cell that takes 6 points or less, where mud takes 2\n\
         A square is the cell that somebody has taken, from the moment they set off",
    )
    .add_plugins(GridPlugin::<Level>::new(Pathfinder::four_ways()))
    .insert_resource(Level::new())
    .insert_resource(Dice(SeededRng::new(221, 0)))
    .init_resource::<IsCalled>()
    .init_resource::<IsMarked>()
    .add_systems(Startup, setup)
    .add_systems(FixedUpdate, steer.before(GridSystems))
    .add_systems(
        Update,
        (
            send_player,
            build,
            call,
            change_ways,
            react,
            wander,
            (
                draw_level.run_if(resource_changed::<Level>),
                draw_people,
                draw_paths,
                draw_reach,
            ),
        )
            .chain(),
    )
    .run();
}

fn setup(
    mut commands: Commands,
    level: Res<Level>,
    mut dice: ResMut<Dice>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn(Camera2d);
    for y in 0..LEVEL.len() as i32 {
        for x in 0..LEVEL[0].len() as i32 {
            let cell = ivec2(x, y);
            commands.spawn((
                Tile(cell),
                Sprite::from_color(Color::NONE, Vec2::splat(TILE - 1.0)),
                Transform::from_translation(middle(cell.as_vec2()).extend(0.0)),
            ));
        }
    }

    let mut body = |radius: f32, color: Color| {
        (
            Mesh2d(meshes.add(Circle::new(radius))),
            MeshMaterial2d(materials.add(color)),
            Transform::from_xyz(0.0, 0.0, 1.0),
        )
    };
    let start = ivec2(7, 6);
    commands.spawn((
        Player { way: IVec2::X },
        person("You", palette::PLAYER, 6.0),
        Walker::new(start, 6.0),
        body(15.0, palette::PLAYER),
        children![initial("You")],
    ));
    let colors = [
        palette::FRIEND,
        palette::ENEMY,
        palette::ACCENT,
        palette::MAGIC,
    ];
    for ((name, cell), color) in NAMES.into_iter().zip(colors.into_iter().cycle()) {
        let speed = dice.0.between(2.5, 4.5);
        commands.spawn((
            Wanderer {
                goal: dice.place(&level),
                pause: 0.0,
            },
            person(name, color, speed),
            Walker::new(cell, speed),
            body(12.0, color),
            children![initial(name)],
        ));
    }
}

fn person(name: &'static str, color: Color, speed: f32) -> Person {
    Person { name, color, speed }
}

fn initial(name: &str) -> impl Bundle {
    (
        Text2d::new(&name[..1]),
        TextFont::from_font_size(15.0),
        TextColor(palette::BACKGROUND),
        Transform::from_xyz(0.0, 0.0, 1.0),
    )
}

/// While a key is held, the next cell is the path. In the same schedule as the walking, so that the
/// steps join. A short tap in the middle of a step counts too: it is walked after that step.
fn steer(
    keys: Res<ButtonInput<KeyCode>>,
    finder: Res<Pathfinder>,
    level: Res<Level>,
    player: Single<(&mut Walker, &mut Player)>,
    mut held: Local<IVec2>,
    mut held_since: Local<IVec2>,
) {
    let (mut walker, mut player) = player.into_inner();
    let axis = |more, less| i32::from(keys.pressed(more)) - i32::from(keys.pressed(less));
    let mut way = ivec2(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        axis(KeyCode::KeyW, KeyCode::KeyS),
    );
    if *finder == Pathfinder::four_ways() && way.x != 0 {
        way.y = 0;
    }
    let is_wall = level.cost(walker.cell() + way).is_none();
    if way.x != 0 && way.y != 0 && (is_wall || level.cuts_corner(walker.cell(), way)) {
        // Along the wall instead.
        let is_open = level.cost(walker.cell() + way.with_y(0)).is_some();
        way = if is_open {
            way.with_y(0)
        } else {
            way.with_x(0)
        };
    }

    if way != IVec2::ZERO {
        if way != *held {
            *held_since = walker.cell();
        }
        player.way = way;
        let next = walker.cell() + way;
        walker.walk([next]);
    } else if *held != IVec2::ZERO && walker.cell() != *held_since {
        walker.stop();
    }
    *held = way;
}

fn under_mouse(window: &Window, (camera, place): (&Camera, &GlobalTransform)) -> Option<IVec2> {
    let at = camera.viewport_to_world_2d(place, window.cursor_position()?);
    Some(((at.ok()? - ORIGIN) / TILE).round().as_ivec2())
}

fn send_player(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform)>,
    player: Single<(Entity, &Player)>,
    level: Res<Level>,
    mut walkers: WalkerMut,
    mut log: ResMut<Log>,
) {
    let (entity, player) = *player;
    if mouse.just_pressed(MouseButton::Left)
        && let Some(cell) = under_mouse(&window, *camera)
        && !walkers.go_to(entity, cell)
    {
        log.add("There is no way there");
    }
    if keys.just_pressed(KeyCode::KeyJ)
        && let Some(mut walker) = walkers.get_mut(entity)
    {
        let way = player.way;
        let cells = (0..24).map(|step| walker.cell() + step * way);
        let path: Vec<_> = cells
            .take_while(|cell| !level.cuts_corner(*cell, way))
            .map(|cell| cell + way)
            .collect();
        walker.walk(path);
    }
}

fn build(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform)>,
    player: Single<(&Walker, &Player)>,
    walkers: Query<&Walker>,
    mut level: ResMut<Level>,
) {
    let (walker, player) = *player;
    let cell = if mouse.just_pressed(MouseButton::Right) {
        under_mouse(&window, *camera)
    } else {
        let is_pressed = keys.just_pressed(KeyCode::KeyK);
        is_pressed.then(|| walker.cell() + player.way)
    };
    // Nobody is walled in where they stand.
    if let Some(cell) = cell
        && walkers.iter().all(|walker| walker.cell() != cell)
    {
        level.toggle_wall(cell);
    }
}

fn call(
    keys: Res<ButtonInput<KeyCode>>,
    mut is_called: ResMut<IsCalled>,
    mut wanderers: Query<&mut Wanderer>,
    mut log: ResMut<Log>,
) {
    if keys.just_pressed(KeyCode::KeyQ) {
        is_called.0 = !is_called.0;
        log.add(match is_called.0 {
            true => "Everybody, come here!",
            false => "Off you go",
        });
        for mut wanderer in &mut wanderers {
            wanderer.pause = 0.0;
        }
    }
}

fn change_ways(
    keys: Res<ButtonInput<KeyCode>>,
    mut finder: ResMut<Pathfinder>,
    mut log: ResMut<Log>,
) {
    if keys.just_pressed(KeyCode::KeyE) {
        let is_four = *finder == Pathfinder::four_ways();
        *finder = match is_four {
            true => Pathfinder::eight_ways(),
            false => Pathfinder::four_ways(),
        };
        log.add(if is_four { "Eight ways" } else { "Four ways" });
    }
}

/// What this game makes of a step, a wall and a crowd.
fn react(
    mut messages: MessageReader<WalkMessage>,
    level: Res<Level>,
    is_called: Res<IsCalled>,
    mut dice: ResMut<Dice>,
    mut walkers: WalkerMut,
    people: Query<&Person>,
    mut wanderers: Query<&mut Wanderer>,
    mut last: Local<String>,
    mut log: ResMut<Log>,
) {
    for WalkMessage { entity, report } in messages.read() {
        let Ok(person) = people.get(*entity) else {
            continue;
        };
        let mut wanderer = wanderers.get_mut(*entity).ok();
        match *report {
            WalkReport::SetOff { to, .. } => {
                let is_mud = level.at(to) == Some(Ground::Mud);
                if let Some(mut walker) = walkers.get_mut(*entity) {
                    walker.set_speed(person.speed * if is_mud { 0.5 } else { 1.0 });
                }
            }
            WalkReport::Reached(_) => {}
            WalkReport::Finished(cell) => {
                if let Some(wanderer) = &mut wanderer
                    && wanderer.goal == cell
                {
                    wanderer.goal = dice.place(&level);
                    wanderer.pause = dice.0.between(0.3, 1.5);
                }
            }
            WalkReport::Blocked(cell) => {
                let by = walkers.at(cell).and_then(|it| people.get(it).ok());
                if let Some(wanderer) = &mut wanderer {
                    // Not all at the same moment, or two who meet would meet forever.
                    wanderer.pause = dice.0.between(0.1, 0.6);
                    if dice.0.chance(0.2) {
                        wanderer.goal = dice.place(&level);
                    }
                }
                // In a crowd around the player that would be all there is to read.
                if wanderer.is_none() || !is_called.0 {
                    let by = by.map_or("a wall", |by| by.name);
                    let line = format!("{}: blocked by {by}", person.name);
                    // While a key is held against a wall, it is blocked again and again.
                    if line != *last {
                        log.add(line.clone());
                        *last = line;
                    }
                }
            }
        }
    }
}

fn wander(
    time: Res<Time>,
    level: Res<Level>,
    is_called: Res<IsCalled>,
    mut dice: ResMut<Dice>,
    player: Single<Entity, With<Player>>,
    mut walkers: WalkerMut,
    mut wanderers: Query<(Entity, &mut Wanderer)>,
) {
    let here = walkers.get(*player).map(Walker::cell);
    for (entity, mut wanderer) in &mut wanderers {
        let is_walking = walkers.get(entity).is_some_and(Walker::is_walking);
        wanderer.pause -= time.delta_secs();
        if is_walking || wanderer.pause > 0.0 {
            continue;
        }
        let goal = here.filter(|_| is_called.0).unwrap_or(wanderer.goal);
        let is_there = walkers.get(entity).map(Walker::cell) == Some(goal);
        // Also when a wall was built around it.
        if is_there || !walkers.go_to(entity, goal) {
            wanderer.goal = dice.place(&level);
            wanderer.pause = 0.5;
        }
    }
}

fn draw_level(level: Res<Level>, mut tiles: Query<(&Tile, &mut Sprite)>) {
    for (tile, mut sprite) in &mut tiles {
        sprite.color = match level.at(tile.0) {
            Some(Ground::Floor) => palette::SURFACE,
            Some(Ground::Mud) => Color::srgb(0.30, 0.25, 0.20),
            _ => palette::BACKGROUND.lighter(0.25),
        };
    }
}

fn draw_people(time: Res<Time<Fixed>>, mut people: Query<(&Walker, &mut Transform)>) {
    for (walker, mut transform) in &mut people {
        let at = middle(walker.position_between(time.overstep_fraction()));
        transform.translation = at.extend(transform.translation.z);
    }
}

fn draw_paths(mut gizmos: Gizmos, people: Query<(&Walker, &Person)>) {
    for (walker, person) in &people {
        let own = middle(walker.cell().as_vec2());
        gizmos.rect_2d(own, Vec2::splat(TILE - 4.0), person.color);
        let path = walker.path().map(|cell| middle(cell.as_vec2()));
        gizmos.linestrip_2d([own].into_iter().chain(path), person.color.with_alpha(0.35));
        if let Some(end) = walker.path().last() {
            gizmos.circle_2d(middle(end.as_vec2()), 5.0, person.color);
        }
    }
}

fn draw_reach(
    keys: Res<ButtonInput<KeyCode>>,
    mut is_marked: ResMut<IsMarked>,
    mut gizmos: Gizmos,
    player: Single<Entity, With<Player>>,
    walkers: WalkerMut,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        is_marked.0 = !is_marked.0;
    }
    if is_marked.0 {
        for (cell, points) in walkers.reachable(*player, 6.0) {
            // The further away, the fainter.
            let color = palette::PLAYER.with_alpha(1.0 - points / 8.0);
            gizmos.rect_2d(middle(cell.as_vec2()), Vec2::splat(TILE - 14.0), color);
        }
    }
}
