// `sqlx::migrate!` embeds ./migrations at compile time; without this a new
// migration file doesn't rebuild the crate and an installed binary misses it.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
