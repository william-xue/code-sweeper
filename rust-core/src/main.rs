use std::env;
use rust_core::analyze_file;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <file_path>", args[0]);
        return;
    }

    let file_path = &args[1];
    match analyze_file(file_path) {
        Ok(analysis) => {
            let json = serde_json::to_string_pretty(&analysis).unwrap();
            println!("{}", json);
        }
        Err(e) => {
            eprintln!("Error: {}", e);
        }
    }
}
