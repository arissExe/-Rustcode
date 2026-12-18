use std::io::{self, Write};
use serde_json::{json, Value};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let model = match args.next() {
        Some(m) if m != "--help" => m,
        _ => { println!("Rustcode 0.2 CLI prototype\nUsage: rustcode <model-id>\nSet RUSTCODE_API_KEY in your environment. Type /exit to quit."); return Ok(()); }
    };
    let key = std::env::var("RUSTCODE_API_KEY")?;
    let client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(120)).build()?;
    let mut history: Vec<Value> = Vec::new();
    println!("Rustcode | {model} | /exit to quit");
    loop {
        print!("> ");
        io::stdout().flush()?;
        let mut input = String::new();
        if io::stdin().read_line(&mut input)? == 0 { break; }
        let input = input.trim();
        if input == "/exit" { break; }
        if input.is_empty() { continue; }
        history.push(json!({"role":"user","content":input}));
        let result = (|| -> Result<String, Box<dyn std::error::Error>> {
            let data: Value = client.post("https://opencode.ai/zen/v1/chat/completions")
                .bearer_auth(&key).json(&json!({"model":model,"messages":history,"stream":false}))
                .send()?.error_for_status()?.json()?;
            Ok(data["choices"][0]["message"]["content"].as_str().ok_or("Unsupported response")?.to_owned())
        })();
        match result {
            Ok(answer) => { println!("{answer}"); history.push(json!({"role":"assistant","content":answer})); }
            Err(e) => { history.pop(); eprintln!("Request failed: {e}"); }
        }
    }
    Ok(())
}
