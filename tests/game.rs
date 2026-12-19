//! Hostless deterministic scenario & save/load tests for NFS Most Wanted (Exact 3).
use exact_game_core::{Player, Read};
use exact_game_scenario::{
    Condition, ConditionValue, Expect, PlayerStart, Scenario, Start, Step, ViewStart,
};
use nfs_most_wanted_exact3::{Args, HeroCar, Mood, SkyMood, TheGame, IDENTITY, SEED};

fn start(args: Args) -> Start {
    Start::new(&args, SEED, IDENTITY)
        .player(PlayerStart::new(
            Player(0),
            &["left", "right", "forward", "back", "nitro", "mood"],
        ))
        .view(ViewStart::new(0, 960.0, 540.0, 1.0))
}

fn boosted_past_200(read: &Read) -> ConditionValue {
    let car = read.query::<&HeroCar>().iter().next().map(|(_, c)| *c).expect("hero car");
    let ok = car.speed_kph > 200 && car.nitro < 100 && car.bounty > 0;
    ConditionValue::new(ok, format!("{} kph, nitro {}, bounty {}", car.speed_kph, car.nitro, car.bounty))
}

fn changed_to_twilight(read: &Read) -> ConditionValue {
    let mood = read.resource::<SkyMood>().mood;
    ConditionValue::new(mood == Mood::Twilight, format!("{mood:?}"))
}

pub fn drive() -> Scenario {
    Scenario::new("Rockport pursuit boost and lane weave", start(Args::default()))
        .step(Step::hold(Player(0), "nitro", 15))
        .step(Step::hold(Player(0), "right", 10))
        .step(Step::press(Player(0), "mood"))
        .step(Step::hold(Player(0), "forward", 25))
        .step(Step::save_load())
        .step(Step::advance(10))
}

#[test]
fn nitro_boost_raises_speed_and_bounty() {
    Scenario::new("nitro accelerates M3 GTR past 200 kph", start(Args::default()))
        .step(Step::hold(Player(0), "nitro", 15))
        .expect(Expect::world(Condition::new("car exceeds 200 kph", boosted_past_200)))
        .run::<TheGame>()
        .assert();
}

#[test]
fn mood_cycles_from_golden_hour_to_twilight() {
    Scenario::new("space switches lighting to twilight", start(Args::default()))
        .step(Step::press(Player(0), "mood"))
        .expect(Expect::world(Condition::new("twilight mood", changed_to_twilight)))
        .run::<TheGame>()
        .assert();
}

#[test]
fn pursuit_drive_is_deterministic_across_save_load() {
    drive().run::<TheGame>().assert();
}
