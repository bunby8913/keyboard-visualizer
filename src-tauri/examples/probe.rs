use padlet_lib::device::{hid, read_snapshot};
use padlet_lib::vial::VialClient;

fn main() {
    if let Err(error) = run() {
        eprintln!("probe: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let opened = hid::open_default()?;
    let name = opened.name.unwrap_or_else(|| "unknown".to_string());
    println!("device: {name}");
    println!("hid: {}", opened.path);

    let mut client = VialClient::new(opened.transport);
    let snapshot = read_snapshot(&mut client, &name).map_err(|error| error.to_string())?;

    println!("uid: {}", snapshot.uid);
    println!(
        "protocols: via {}, vial {}",
        snapshot.via_protocol, snapshot.vial_protocol
    );
    println!("matrix: {}x{}", snapshot.rows, snapshot.cols);
    println!("layers: {}", snapshot.layer_count);

    for layer in 0..snapshot.layer_count.min(2) {
        println!("L{layer}:");
        for row in &snapshot.keymap[layer as usize] {
            let names: Vec<&str> = row.iter().map(|entry| entry.qmk.as_str()).collect();
            println!("  {}", names.join(" "));
        }
    }

    let encoder_count = snapshot.encoders.first().map(Vec::len).unwrap_or(0);
    println!("encoders: {encoder_count}");
    let non_empty = snapshot
        .macros
        .iter()
        .filter(|steps| !steps.is_empty())
        .count();
    println!(
        "macros: {} total, {} non-empty, {} byte buffer",
        snapshot.macro_count, non_empty, snapshot.macro_buffer_size
    );
    println!("tap dances: {}", snapshot.tap_dances.len());
    println!("combos: {}", snapshot.combos.len());

    let unlock = client.unlock_status().map_err(|error| error.to_string())?;
    println!(
        "unlock: {} (in progress: {}, keys: {:?})",
        unlock.unlocked, unlock.in_progress, unlock.keys
    );
    Ok(())
}
