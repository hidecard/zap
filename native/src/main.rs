fn main() {
    let args: Vec<String> = std::env::args().collect();
    zepa_native::run_cli(&args);
}
