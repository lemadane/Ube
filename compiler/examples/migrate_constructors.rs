use std::io::{self, Read};
use ube_compiler::{Lexer, Parser};
fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let sources: Vec<String> = serde_json::from_str(&input).unwrap();
    let results: Vec<Vec<usize>> = sources
        .iter()
        .map(|source| {
            let mut positions = Vec::new();
            for wrapped in [false, true] {
                let prefix = if wrapped {
                    "class Migration { start() {\n"
                } else {
                    ""
                };
                let text = format!("{prefix}{source}{}", if wrapped { "\n} }" } else { "" });
                let mut parser = Parser::new(Lexer::new(&text));
                parser.parse_program();
                positions.extend(
                    parser
                        .diagnostics
                        .iter()
                        .filter(|d| d.message.starts_with("Constructor calls require 'new'"))
                        .filter_map(|d| d.span)
                        .filter_map(|s| s.start.index.checked_sub(prefix.len()))
                        .filter(|i| *i < source.len()),
                );
            }
            positions.sort();
            positions.dedup();
            positions
        })
        .collect();
    println!("{}", serde_json::to_string(&results).unwrap());
}
