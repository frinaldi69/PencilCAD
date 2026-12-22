//! Stamps the commit and build date the app reports (`build_stamp`, shared with the CLI).

#[path = "../solidcraft-cli/build_stamp.rs"]
mod build_stamp;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../solidcraft-cli/build_stamp.rs");
    build_stamp::stamp();
}
