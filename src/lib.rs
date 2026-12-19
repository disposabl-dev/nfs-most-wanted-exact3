//! NFS Most Wanted (Exact 3 Edition): 3D Rockport boulevard pursuit racer.
//! Steer across 3 highway lanes (A/D or Left/Right), throttle/brake (W/S or Up/Down),
//! fire Nitro Boost (Shift/N), and cycle time of day (Space: Golden Hour, Twilight, Night, Day)
//! while outrunning the Rockport PD Interceptor cruiser.
#![forbid(unsafe_code)]

use exact_game_3d::{
    effects_list, lamp_list, Lamp, Lighting, Material, MaterialId, ShadowQuality, Shadows, Shape,
    ShapeId, Solid, Solids, SurfacePattern,
};
use exact_game_core::math::{powf, sin_cos, Pose, Quat, Vec3};
use exact_game_core::*;
use exact_game_post::{
    ao_list, bloom_list, contact_shadows_list, AmbientOcclusion, Bloom, ContactShadows, LookPreset,
};
use exact_game_render_core::Place;
use exact_game_web::{Capabilities, Renderer, WebGame};

pub const IDENTITY: Identity = Identity {
    logic: 0x0f50_2005_3057_0001,
    content: 1,
};

pub const SEED: u64 = 2005;

#[derive(Clone, Copy, Debug, PartialEq, Data)]
pub struct Args {
    pub paused: bool,
    pub max_speed: u16,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            paused: false,
            max_speed: 320,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum Mood {
    #[default]
    GoldenHour,
    Twilight,
    Night,
    Day,
}

impl Mood {
    pub fn next(self) -> Self {
        match self {
            Self::GoldenHour => Self::Twilight,
            Self::Twilight => Self::Night,
            Self::Night => Self::Day,
            Self::Day => Self::GoldenHour,
        }
    }

    pub fn lighting(self) -> Lighting {
        match self {
            Self::GoldenHour => Lighting::golden_hour(),
            Self::Twilight => Lighting::twilight(),
            Self::Night => Lighting::night(),
            Self::Day => Lighting::day(),
        }
    }

    pub fn look(self, exposure: f32) -> LookPreset {
        match self {
            Self::GoldenHour => LookPreset::golden_hour(exposure),
            Self::Twilight => LookPreset::twilight(exposure),
            Self::Night => LookPreset::night(exposure),
            Self::Day => LookPreset::daylight(exposure),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub struct SkyMood {
    pub mood: Mood,
}

/// Player hero car (BMW M3 GTR-inspired coupe) + pursuit telemetry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Data)]
pub struct HeroCar {
    /// Lateral position in sixty-fourths of a metre (-240..=240).
    pub lane_x: i32,
    /// Steering yaw in milliradians (-220..=220).
    pub steer_mrad: i32,
    /// Speed in km/h (0..=360).
    pub speed_kph: i32,
    /// Nitro charge (0..=100).
    pub nitro: i32,
    /// Whether nitro is currently firing.
    pub boosting: bool,
    /// Distance driven in tenths of a metre.
    pub distance_dm: i64,
    /// Police pursuit heat level (1..=5).
    pub heat: u8,
    /// Pursuit bounty points.
    pub bounty: u32,
}

/// Rockport PD Interceptor chasing behind the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Data)]
pub struct PoliceCar {
    pub lane_x: i32,
    /// Gap behind hero in sixty-fourths of a metre (192..=700).
    pub gap_z: i32,
    pub siren_phase: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Data)]
pub struct TelemetryEvent {
    pub speed_kph: i32,
    pub heat: u8,
    pub bounty: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Data)]
pub struct MoodChanged {
    pub mood: Mood,
}

components! {
    saved: [HeroCar, PoliceCar],
    resources: [SkyMood],
}

pub const LANE_LIMIT: i32 = 224;

const ROAD_DECK: ShapeId = ShapeId(0);
const BARRIER: ShapeId = ShapeId(1);
const LANE_STRIPE: ShapeId = ShapeId(2);
const TOWER: ShapeId = ShapeId(3);
const LAMP_POST: ShapeId = ShapeId(4);
const LAMP_HEAD: ShapeId = ShapeId(5);
const CAR_CHASSIS: ShapeId = ShapeId(6);
const CAR_CABIN: ShapeId = ShapeId(7);
const CAR_SPOILER: ShapeId = ShapeId(8);
const WHEEL: ShapeId = ShapeId(9);
const LIGHT_BAR: ShapeId = ShapeId(10);
const ARCH_GANTRY: ShapeId = ShapeId(11);

const ASPHALT: MaterialId = MaterialId(0);
const CONCRETE: MaterialId = MaterialId(1);
const STRIPE_AMBER: MaterialId = MaterialId(2);
const BUILDING_GLASS: MaterialId = MaterialId(3);
const BUILDING_DARK: MaterialId = MaterialId(4);
const M3_SILVER: MaterialId = MaterialId(5);
const M3_BLUE: MaterialId = MaterialId(6);
const CARBON: MaterialId = MaterialId(7);
const RUBBER: MaterialId = MaterialId(8);
const PD_BLACK: MaterialId = MaterialId(9);
const PD_WHITE: MaterialId = MaterialId(10);
const HEADLIGHT: MaterialId = MaterialId(11);
const TAILLIGHT: MaterialId = MaterialId(12);
const NITRO_FLAME: MaterialId = MaterialId(13);
const SIREN_RED: MaterialId = MaterialId(14);
const SIREN_BLUE: MaterialId = MaterialId(15);

fn at(x: f32, y: f32, z: f32) -> Place {
    Place(Pose {
        translation: Vec3::new(x, y, z),
        ..Pose::IDENTITY
    })
}

fn scaled(x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32) -> Place {
    Place(Pose {
        translation: Vec3::new(x, y, z),
        rotation: Quat::IDENTITY,
        scale: Vec3::new(sx, sy, sz),
    })
}

fn yaw(radians: f32) -> Quat {
    let (s, c) = sin_cos(radians * 0.5);
    Quat { x: 0.0, y: s, z: 0.0, w: c }
}

fn chase_camera(read: &Read) -> Camera {
    let (hx, boost) = read
        .query::<&HeroCar>()
        .iter()
        .next()
        .map(|(_, c)| (c.lane_x as f32 / 64.0, if c.boosting { 0.85 } else { 0.0 }))
        .unwrap_or((0.0, 0.0));
    let eye = Vec3::new(hx * 0.65, 2.85, 7.6 + boost);
    let target = Vec3::new(hx * 0.85, 0.95, -9.0);
    let back = (eye - target).normalize_or_zero();
    let right = Vec3::Y.cross(back).normalize_or_zero();
    let up = back.cross(right);
    let pose = Pose {
        translation: eye,
        rotation: Quat::from_columns(right, up, back),
        scale: Vec3::splat(1.0),
    };
    Camera::new(pose, Lens::perspective(0.72, 0.1))
}

const LOW_POWER_BUILD: bool = match option_env!("EXACT_3D_QUALITY") {
    None => false,
    Some(value) => match value.as_bytes() {
        b"high" => false,
        b"low" => true,
        _ => panic!("unknown EXACT_3D_QUALITY, fix: use high or low"),
    },
};

pub type TheGame = NfsMostWanted<LOW_POWER_BUILD>;
pub struct NfsMostWanted<const LOW_POWER: bool>;

impl<const LOW_POWER: bool> Game for NfsMostWanted<LOW_POWER> {
    type Args = Args;

    fn registration() -> Registration {
        let mut game = Registration::new()
            .hz(60)
            .pause("paused")
            .list(list())
            .list(exact_game_3d::list())
            .list(effects_list())
            .list(lamp_list())
            .list(exact_game_post::list())
            .list(exact_game_post::grade_list())
            .list(exact_game_post::tone_map_list());
        if !LOW_POWER {
            game = game
                .list(ao_list())
                .list(contact_shadows_list())
                .list(bloom_list());
        }
        game.list(exact_game_render_core::list())
    }

    fn setup(world: &mut World, _: &Args) {
        world.insert_resource(SkyMood::default());
        world.spawn((
            HeroCar {
                lane_x: 0,
                steer_mrad: 0,
                speed_kph: 140,
                nitro: 100,
                boosting: false,
                distance_dm: 0,
                heat: 1,
                bounty: 0,
            },
            Transform(Pose {
                translation: Vec3::new(0.0, 0.42, 0.0),
                ..Pose::IDENTITY
            }),
        ));
        world.spawn((
            PoliceCar {
                lane_x: -96,
                gap_z: 340,
                siren_phase: 0,
            },
            Transform(Pose {
                translation: Vec3::new(-1.5, 0.42, 5.3125),
                ..Pose::IDENTITY
            }),
        ));
    }

    fn tick(world: &mut World, input: &Input, args: &Args) {
        let player = input.player(Player(0));
        if player.pressed("mood") {
            let next = world.resource::<SkyMood>().mood.next();
            world.resource_mut::<SkyMood>().mood = next;
            world.emit("mood", MoodChanged { mood: next });
        }

        let active = |a| player.held(a) || player.pressed(a);
        let steer_dir = i32::from(active("right")) - i32::from(active("left"));
        let accel = i32::from(active("forward")) - i32::from(active("back"));
        let want_nitro = active("nitro");

        let hero_found = {
            let mut q = world.query::<&HeroCar>();
            q.iter().next().map(|(e, c)| (e, *c))
        };
        let Some((hero_entity, was)) = hero_found else { return };

        let boosting = want_nitro && was.nitro >= 4;
        let top = i32::from(args.max_speed) + if boosting { 60 } else { 0 };
        let delta_speed = if boosting {
            7
        } else if accel > 0 {
            3
        } else if accel < 0 {
            -6
        } else {
            -1
        };
        let speed_kph = (was.speed_kph + delta_speed).clamp(60, top);
        let nitro = if boosting {
            (was.nitro - 3).max(0)
        } else {
            (was.nitro + 1).min(100)
        };
        let lat_step = steer_dir * (8 + speed_kph / 45);
        let lane_x = (was.lane_x + lat_step).clamp(-LANE_LIMIT, LANE_LIMIT);
        let steer_mrad = steer_dir * 140;
        let distance_dm = was.distance_dm + i64::from(speed_kph) / 18;
        let heat = ((1 + (distance_dm / 250)) as u8).clamp(1, 5);
        let bounty = was.bounty.saturating_add((speed_kph as u32 / 15) * u32::from(heat));

        let next_hero = HeroCar {
            lane_x,
            steer_mrad,
            speed_kph,
            nitro,
            boosting,
            distance_dm,
            heat,
            bounty,
        };
        *world.require_mut::<HeroCar>(hero_entity) = next_hero;
        let ht = &mut world.require_mut::<Transform>(hero_entity).0;
        ht.translation.x = next_hero.lane_x as f32 / 64.0;
        ht.rotation = yaw(-(next_hero.steer_mrad as f32) / 1000.0);

        // Police interceptor pursues hero lane & adjusts gap based on hero boost
        let cop_found = {
            let mut q = world.query::<&PoliceCar>();
            q.iter().next().map(|(e, c)| (e, *c))
        };
        if let Some((cop_entity, cop)) = cop_found {
            let chase_dx = (next_hero.lane_x - cop.lane_x).clamp(-7, 7);
            let target_gap = if next_hero.boosting { 440 } else { 280 };
            let gap_step = (target_gap - cop.gap_z).clamp(-5, 5);
            let next_cop = PoliceCar {
                lane_x: (cop.lane_x + chase_dx).clamp(-LANE_LIMIT, LANE_LIMIT),
                gap_z: (cop.gap_z + gap_step).clamp(200, 560),
                siren_phase: cop.siren_phase.wrapping_add(1),
            };
            *world.require_mut::<PoliceCar>(cop_entity) = next_cop;
            let ct = &mut world.require_mut::<Transform>(cop_entity).0;
            ct.translation.x = next_cop.lane_x as f32 / 64.0;
            ct.translation.z = next_cop.gap_z as f32 / 64.0;
        }

        if next_hero.heat != was.heat || (next_hero.boosting && !was.boosting) {
            world.emit(
                "telemetry",
                TelemetryEvent {
                    speed_kph: next_hero.speed_kph,
                    heat: next_hero.heat,
                    bounty: next_hero.bounty,
                },
            );
        }
    }

    fn present(read: &Read, present: &mut Present, _: &Settings) {
        let hero = read.query::<&HeroCar>().iter().next().map(|(_, c)| *c);
        let cop = read.query::<&PoliceCar>().iter().next().map(|(_, c)| *c);
        let scroll = hero.map(|h| (h.distance_dm as f32 * 0.1) % 8.0).unwrap_or(0.0);

        present.global(|out| {
            let mood = out.resource::<SkyMood>(read).mood;
            let lighting = mood.lighting();
            lighting.present_with_atmosphere(out);
            let glow_unit = powf(2.0, -lighting.exposure);
            let head_glow = [glow_unit * 3.0, glow_unit * 2.9, glow_unit * 2.5];
            let tail_glow = [glow_unit * 3.2, glow_unit * 0.3, glow_unit * 0.18];
            let nitro_glow = [glow_unit * 0.35, glow_unit * 2.4, glow_unit * 4.0];
            let amber_lamp = [glow_unit * 2.6, glow_unit * 1.5, glow_unit * 0.45];

            // Highway deck & concrete barriers
            out.instance("road")
                .look(at(0.0, -0.15, -24.0))
                .look(Solid::new(ROAD_DECK, ASPHALT));
            out.instance("barrier-w")
                .look(at(-5.2, 0.40, -24.0))
                .look(Solid::new(BARRIER, CONCRETE));
            out.instance("barrier-e")
                .look(at(5.2, 0.40, -24.0))
                .look(Solid::new(BARRIER, CONCRETE));

            // Scrolling dashed highway lane markers, streetlamps & Rockport skyline
            for i in 0..10 {
                let z = 8.0 - (i as f32 * 8.0) + scroll;
                for lane_x in [-1.75f32, 1.75f32] {
                    out.instance(&format!("stripe-{i}-{lane_x}"))
                        .look(at(lane_x, 0.02, z))
                        .look(Solid::new(LANE_STRIPE, STRIPE_AMBER));
                }
                if i % 2 == 0 {
                    for side in [-5.8f32, 5.8f32] {
                        out.instance(&format!("post-{i}-{side}"))
                            .look(at(side, 2.4, z))
                            .look(Solid::new(LAMP_POST, CARBON));
                        out.instance(&format!("lamp-{i}-{side}"))
                            .look(at(side * 0.88, 4.7, z))
                            .look(Solid::new(LAMP_HEAD, HEADLIGHT).emissive(amber_lamp));
                    }
                    out.instance(&format!("light-{i}"))
                        .look(at(0.0, 4.4, z))
                        .look(Lamp::new([1.0, 0.72, 0.34], glow_unit * 18.0, 14.0));
                }
                // City skyline towers flanking the highway
                let h_left = 6.0 + ((i * 3) % 5) as f32 * 2.4;
                let h_right = 7.0 + ((i * 2 + 1) % 5) as f32 * 2.2;
                out.instance(&format!("tower-l-{i}"))
                    .look(scaled(-11.5, h_left * 0.5, z, 1.8, h_left * 0.35, 1.8))
                    .look(Solid::new(TOWER, if i % 2 == 0 { BUILDING_GLASS } else { BUILDING_DARK }));
                out.instance(&format!("tower-r-{i}"))
                    .look(scaled(11.5, h_right * 0.5, z, 1.8, h_right * 0.35, 1.8))
                    .look(Solid::new(TOWER, if i % 2 == 1 { BUILDING_GLASS } else { BUILDING_DARK }));
            }

            // Highway overhead gantry arch
            let gantry_z = 8.0 - 24.0 + scroll;
            out.instance("gantry")
                .look(scaled(0.0, 0.0, gantry_z, 2.5, 2.0, 1.0))
                .look(Solid::new(ARCH_GANTRY, CONCRETE));

            // Hero BMW M3 GTR Coupe composite
            if let Some(h) = hero {
                let hx = h.lane_x as f32 / 64.0;
                let rot = yaw(-(h.steer_mrad as f32) / 1000.0);
                let place_car = |dx: f32, dy: f32, dz: f32, sx: f32, sy: f32, sz: f32| {
                    Place(Pose {
                        translation: Vec3::new(hx + dx, dy, dz),
                        rotation: rot,
                        scale: Vec3::new(sx, sy, sz),
                    })
                };
                out.instance("m3-chassis")
                    .look(place_car(0.0, 0.44, 0.0, 1.0, 1.0, 1.0))
                    .look(Solid::new(CAR_CHASSIS, M3_SILVER));
                out.instance("m3-stripe")
                    .look(place_car(0.0, 0.46, 0.0, 1.02, 0.45, 0.92))
                    .look(Solid::new(CAR_CHASSIS, M3_BLUE));
                out.instance("m3-cabin")
                    .look(place_car(0.0, 0.88, 0.15, 1.0, 1.0, 1.0))
                    .look(Solid::new(CAR_CABIN, CARBON));
                out.instance("m3-wing")
                    .look(place_car(0.0, 0.92, 1.55, 1.0, 1.0, 1.0))
                    .look(Solid::new(CAR_SPOILER, CARBON));
                for &(wx, wz) in &[(-0.82, -1.1), (0.82, -1.1), (-0.82, 1.1), (0.82, 1.1)] {
                    out.instance(&format!("m3-wheel-{wx}-{wz}"))
                        .look(place_car(wx, 0.28, wz, 1.0, 1.0, 1.0))
                        .look(Solid::new(WHEEL, RUBBER));
                }
                for &lx in &[-0.58f32, 0.58f32] {
                    out.instance(&format!("m3-tail-{lx}"))
                        .look(place_car(lx, 0.52, 1.82, 0.42, 0.14, 0.08))
                        .look(Solid::new(LIGHT_BAR, TAILLIGHT).emissive(tail_glow));
                    out.instance(&format!("m3-head-{lx}"))
                        .look(place_car(lx, 0.48, -1.82, 0.42, 0.14, 0.08))
                        .look(Solid::new(LIGHT_BAR, HEADLIGHT).emissive(head_glow));
                }
                if h.boosting {
                    out.instance("m3-nitro-flame")
                        .look(place_car(0.0, 0.34, 2.05, 0.55, 0.22, 0.65))
                        .look(Solid::new(LIGHT_BAR, NITRO_FLAME).emissive(nitro_glow));
                    out.instance("m3-nitro-lamp")
                        .look(at(hx, 0.55, 2.2))
                        .look(Lamp::new([0.2, 0.72, 1.0], glow_unit * 26.0, 9.0));
                }
            }

            // Rockport PD Interceptor with alternating red/blue strobe lamps
            if let Some(c) = cop {
                let cx = c.lane_x as f32 / 64.0;
                let cz = c.gap_z as f32 / 64.0;
                let red_on = (c.siren_phase / 8) % 2 == 0;
                let r_glow = if red_on {
                    [glow_unit * 4.0, glow_unit * 0.2, glow_unit * 0.2]
                } else {
                    [glow_unit * 0.4, 0.0, 0.0]
                };
                let b_glow = if !red_on {
                    [glow_unit * 0.2, glow_unit * 0.5, glow_unit * 4.2]
                } else {
                    [0.0, 0.0, glow_unit * 0.4]
                };
                out.instance("cop-chassis")
                    .look(at(cx, 0.44, cz))
                    .look(Solid::new(CAR_CHASSIS, PD_BLACK));
                out.instance("cop-doors")
                    .look(scaled(cx, 0.46, cz, 1.02, 0.75, 0.45))
                    .look(Solid::new(CAR_CHASSIS, PD_WHITE));
                out.instance("cop-cabin")
                    .look(at(cx, 0.88, cz + 0.1))
                    .look(Solid::new(CAR_CABIN, PD_WHITE));
                out.instance("cop-siren-r")
                    .look(scaled(cx - 0.32, 1.24, cz, 0.45, 0.14, 0.18))
                    .look(Solid::new(LIGHT_BAR, SIREN_RED).emissive(r_glow));
                out.instance("cop-siren-b")
                    .look(scaled(cx + 0.32, 1.24, cz, 0.45, 0.14, 0.18))
                    .look(Solid::new(LIGHT_BAR, SIREN_BLUE).emissive(b_glow));
                out.instance("cop-strobe-lamp")
                    .look(at(cx, 1.6, cz))
                    .look(Lamp::new(
                        if red_on { [1.0, 0.12, 0.12] } else { [0.15, 0.42, 1.0] },
                        glow_unit * 24.0,
                        12.0,
                    ));
            }
        });
    }

    fn view(read: &Read, view: &mut ViewTick) {
        view.camera(chase_camera(read));
        let mood = read.resource::<SkyMood>().mood;
        let lighting = mood.lighting();
        let look = mood.look(lighting.exposure);
        if LOW_POWER {
            look.apply_builtins(view);
            return;
        }
        let sun_dir = lighting.sun.direction;
        let contact_strength = if mood == Mood::Night { 0.30 } else { 0.45 };
        look.contact_shadows(
            ContactShadows::sun([sun_dir.x, sun_dir.y, sun_dir.z])
                .max_distance(0.42)
                .strength(contact_strength),
        )
        .apply(view);
    }
}

pub fn solids() -> Solids {
    highway::<LOW_POWER_BUILD>()
}

fn highway<const LOW_POWER: bool>() -> Solids {
    let mut solids = Solids::new();
    let shadows = Shadows::new().distance(44.0);
    solids.shadows(if LOW_POWER {
        shadows.cascades(2).size(512)
    } else {
        shadows.size(1024).quality(ShadowQuality::High).filter_radius(1.6)
    });
    solids.effects();
    solids.dither_discard(false);
    solids.lamps();

    let mut shape = |id, value| assert_eq!(solids.shape(value), id);
    let box3 = |x, y, z, b| Shape::beveled_cuboid(Vec3::new(x, y, z), b);
    shape(ROAD_DECK, box3(5.6, 0.16, 48.0, 0.04));
    shape(BARRIER, box3(0.32, 0.48, 48.0, 0.06));
    shape(LANE_STRIPE, box3(0.11, 0.02, 1.8, 0.01));
    shape(TOWER, box3(2.4, 3.0, 2.4, 0.08));
    shape(LAMP_POST, Shape::cylinder(0.08, 4.8, 8));
    shape(LAMP_HEAD, box3(0.55, 0.12, 0.22, 0.03));
    shape(CAR_CHASSIS, box3(0.86, 0.28, 1.80, 0.09));
    shape(CAR_CABIN, box3(0.72, 0.24, 0.92, 0.09));
    shape(CAR_SPOILER, box3(0.84, 0.05, 0.20, 0.02));
    shape(WHEEL, Shape::cylinder(0.28, 0.22, 14));
    shape(LIGHT_BAR, box3(0.60, 0.24, 0.24, 0.03));
    shape(ARCH_GANTRY, Shape::arch(2.4, 3.2, 0.35, 0.45, 12));

    let mut mat = |id, value| assert_eq!(solids.material(value), id);
    mat(ASPHALT, Material::new([0.11, 0.12, 0.14]).roughness(0.78).pattern(SurfacePattern::Stone, 2.4, 0.45));
    mat(CONCRETE, Material::new([0.48, 0.47, 0.45]).roughness(0.86).pattern(SurfacePattern::Stucco, 1.8, 0.55));
    mat(STRIPE_AMBER, Material::new([0.96, 0.72, 0.18]).roughness(0.42));
    mat(BUILDING_GLASS, Material::new([0.16, 0.26, 0.38]).metallic(0.45).roughness(0.22).clearcoat(0.70));
    mat(BUILDING_DARK, Material::new([0.14, 0.15, 0.18]).roughness(0.74).pattern(SurfacePattern::Brick, 1.2, 0.55));
    mat(M3_SILVER, Material::new([0.78, 0.81, 0.86]).metallic(0.88).roughness(0.22).clearcoat(0.85));
    mat(M3_BLUE, Material::new([0.08, 0.30, 0.84]).metallic(0.75).roughness(0.24).clearcoat(0.85));
    mat(CARBON, Material::new([0.08, 0.09, 0.11]).roughness(0.38).clearcoat(0.30));
    mat(RUBBER, Material::new([0.05, 0.05, 0.06]).roughness(0.92));
    mat(PD_BLACK, Material::new([0.06, 0.07, 0.09]).roughness(0.28).clearcoat(0.75));
    mat(PD_WHITE, Material::new([0.90, 0.91, 0.93]).roughness(0.32).clearcoat(0.65));
    mat(HEADLIGHT, Material::new([1.0, 0.96, 0.88]).roughness(0.15).casts(false));
    mat(TAILLIGHT, Material::new([0.95, 0.12, 0.10]).roughness(0.18).casts(false));
    mat(NITRO_FLAME, Material::new([0.20, 0.78, 1.0]).roughness(0.10).casts(false));
    mat(SIREN_RED, Material::new([1.0, 0.10, 0.12]).roughness(0.14).casts(false));
    mat(SIREN_BLUE, Material::new([0.12, 0.38, 1.0]).roughness(0.14).casts(false));
    solids
}

impl<const LOW_POWER: bool> WebGame for NfsMostWanted<LOW_POWER> {
    fn renderer(capabilities: Capabilities, generation: u32, lifetime: u64) -> Renderer {
        Renderer::for_post(capabilities, generation, lifetime)
    }

    fn producers(renderer: &mut Renderer) {
        renderer.add(highway::<LOW_POWER>());
        if LOW_POWER {
            renderer.add(exact_game_post::post!(lit; builtins));
        } else {
            renderer.add(exact_game_post::post!(lit; builtins, AmbientOcclusion, ContactShadows, Bloom));
        }
        renderer.light(ViewId(0));
    }

    fn identity() -> Identity {
        IDENTITY
    }
}

#[cfg(target_arch = "wasm32")]
exact_game_web::export!(TheGame);

#[cfg(not(target_arch = "wasm32"))]
pub fn bindings() -> exact_game_native::Bindings {
    let mut bindings = exact_game_native::Bindings::new();
    for (action, key) in [
        ("left", "ArrowLeft"),
        ("left", "KeyA"),
        ("right", "ArrowRight"),
        ("right", "KeyD"),
        ("forward", "ArrowUp"),
        ("forward", "KeyW"),
        ("back", "ArrowDown"),
        ("back", "KeyS"),
        ("nitro", "ShiftLeft"),
        ("nitro", "KeyN"),
        ("mood", "Space"),
    ] {
        bindings.bind_action(Player(0), action, key).expect("distinct keys");
    }
    bindings
}
