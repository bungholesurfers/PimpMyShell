//! The skating on PTV, as a skate game of the early 2000s has it: a level, and a skater in it who's moved by what's under him and by
//! what's pressed on a pad, never along a path. Nothing here draws, or knows what time it is: whoever does asks how it all is at a
//! moment (`world::Show`).
//!
//! - level.rs: what there is to skate, worked out exactly; park.rs: the park itself; foot.rs: ways through it on foot.
//! - body.rs: the skater as a thing that moves: rolling, popping, in the air, on an edge, balancing, down; tricks.rs and score.rs:
//!   what he can do, and what it comes to.
//! - player.rs: who has the pad: where to go for the next thing, what to do there, when to land it, and now and then too late.
//! - rig.rs: his body, jointed, and a pose; moves.rs: what he does where he stands, and his tricks, keyed; acting.rs: his body as
//!   the skating has it, moment to moment.
//! - camera.rs: the camera, as the games had it; world.rs: everybody, the clock he keeps, and what's said of it all.

pub mod acting;
pub mod body;
pub mod camera;
pub mod foot;
pub mod level;
pub mod luck;
pub mod math;
pub mod moves;
pub mod park;
pub mod player;
pub mod rig;
pub mod score;
pub mod tricks;
pub mod world;
