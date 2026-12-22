// The whole app is the Rust library (../src/lib.rs); this only gives Xcode a `main` to link.
extern void pencilcad_main(void);

int main(void) {
    pencilcad_main();
    return 0;
}
