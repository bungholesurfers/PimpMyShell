//! The TVs, drawn in a process of their own: the daemon starts it, as a helper, and it ends when the daemon says or goes
//! (pms/src/studio.rs). Its log is the daemon's, through its stderr.

#![windows_subsystem = "windows"]

fn main() {
    pms::rehearsal::if_asked();
    pms::studio::main();
}
