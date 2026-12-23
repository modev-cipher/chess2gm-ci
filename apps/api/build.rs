fn main() {
    // Stable Rust must rebuild the embedded SQLx migrator when files are added.
    println!("cargo:rerun-if-changed=migrations");
}
