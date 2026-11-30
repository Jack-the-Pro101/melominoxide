mod assets;
mod rpc;
mod songs;
mod vlc_http;

use std::thread::sleep;
use std::time::Duration;

use vlc_http::VlcHttpClient;

const PLAYLIST_PATH: &str = if cfg!(target_os = "linux") {
    "Minecraft OST linux.xspf"
} else {
    "Minecraft OST.xspf"
};

const VLC_PATH: &str = if cfg!(target_os = "linux") {
    r"flatpak"
} else {
    r"C:\Program Files\VideoLAN\VLC\vlc.exe"
};
const VLC_HOST: &str = "localhost";
const VLC_PORT: u16 = 3103;
const VLC_PASSWORD: &str = "melominoxide";

/// If set (to any value other than "0" or empty), keep running after the
/// spawned VLC process exits instead of exiting with it.
const KEEP_ALIVE_ENV: &str = "MELOMINOXIDE_KEEP_ALIVE";

fn main() {
    let keep_alive = std::env::var(KEEP_ALIVE_ENV).is_ok_and(|v| !v.is_empty() && v != "0");

    let mut discord_rpc = rpc::RpcClient::new();
    discord_rpc.blocking_start();

    let vlc_client = VlcHttpClient::new(VLC_HOST, VLC_PORT, VLC_PASSWORD);
    let mut vlc_child = vlc_client
        .spawn_vlc_if_needed(VLC_PATH, PLAYLIST_PATH)
        .unwrap();

    let ready = vlc_client.wait_until_ready(Duration::from_secs(10));
    if !ready {
        eprintln!("VLC HTTP interface not reachable after timeout");

        return;
    } else {
        println!("VLC HTTP interface reachable");
    }

    loop {
        if let Some(child) = vlc_child.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    println!("Spawned VLC exited ({})", status);
                    if !keep_alive {
                        discord_rpc.disconnect();
                        return;
                    }
                    vlc_child = None;
                }
                Ok(None) => {}
                Err(e) => eprintln!("Error checking VLC process status: {}", e),
            }
        }

        match vlc_client.query_status() {
            Ok(state) => {
                discord_rpc.update_rpc(&state);
            }
            Err(e) => {
                eprintln!("Error querying VLC HTTP: {}", e);
                discord_rpc.disconnect();
            }
        }

        // VLC updates no faster than 1s, so checking
        // more often can actually cause issues for
        // duration calculations in the Discord RPC
        sleep(Duration::from_secs(1));
    }
}
