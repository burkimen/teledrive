#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let dir = std::env::var("APPDATA").map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("C:/Users/Burak/AppData/Roaming"));
        let dir = dir.join("TeleDrive");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("crash.log"),
            format!("TeleDrive çökme kaydı\n{:?}\n{}", info.payload().downcast_ref::<&str>(), info.location().map(|l| l.to_string()).unwrap_or_default()));
    }));

    // `teledrive gateway run|status|stop --allowed-yes` runs without a window.
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "gateway" {
        std::process::exit(teledrive_lib::gateway::cli(&args[2..]));
    }

    // `teledrive native-probe` — ham motoru bağlar, süre kadar açık tutar.
    if args.len() > 1 && args[1] == "qr-diag" {
        let runtime = match tokio::runtime::Runtime::new() {
            Ok(runtime) => runtime,
            Err(error) => { eprintln!("runtime: {}", error); std::process::exit(1); }
        };
        let mut engine = teledrive_lib::engine::Engine::new();
        match runtime.block_on(engine.qr_diagnose()) {
            Ok(report) => { println!("{}", report); std::process::exit(0); }
            Err(error) => { println!("hata: {}", error); std::process::exit(1); }
        }
    }

    if args.len() > 1 && args[1] == "update" {
        std::process::exit(teledrive_lib::update::cli(&args[2..]));
    }

    if args.len() > 1 && args[1] == "native-probe" {
        let letter = args.get(2).cloned().unwrap_or_else(|| "V".to_string());
        let seconds = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(10);
        match teledrive_lib::native_probe(&letter, seconds) {
            Ok(note) => {
                let _ = std::fs::write("D:/Projects/TeleDrive/tests/native-probe.txt", &note);
                std::process::exit(0);
            }
            Err(error) => {
                let _ = std::fs::write("D:/Projects/TeleDrive/tests/native-probe.txt", format!("HATA: {}", error));
                std::process::exit(1);
            }
        }
    }

    // Tek örnek yalnız arayüz için geçerli: `gateway run` gibi komut satırı
    // kolları kendi süreçlerinde çalışmaya devam etmeli.
    if teledrive_lib::single::already_running() {
        teledrive_lib::single::focus_existing();
        return;
    }

    teledrive_lib::run();
}
