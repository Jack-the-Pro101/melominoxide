use std::time::SystemTime;

use crate::{
    assets::{self, CLIENT_ID},
    songs, vlc_http,
};

use discord_rich_presence::{
    DiscordIpc, DiscordIpcClient,
    activity::{self, Activity, Assets, StatusDisplayType},
};

struct VlcCache {
    active_media: String,
    last_playing: bool,
    last_start_time: i64,
    last_end_time: i64,
}

pub struct RpcClient {
    vlc_cache: VlcCache,
    client: DiscordIpcClient,
    connected: bool,
    /// Set when Discord's activity may be out of date (e.g. after a
    /// reconnect or a failed `set_activity`), forcing the next update
    /// through even if nothing changed in VLC. Only cleared once an
    /// update actually succeeds.
    needs_refresh: bool,
}

#[derive(PartialEq)]
pub enum RpcConnectionState {
    DISCONNECTED,
    RECONNECTED,
    CONNECTED,
}

fn epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

impl RpcClient {
    pub fn blocking_start(&mut self) {
        println!("Starting RPC client");

        match self.client.connect().ok() {
            Some(()) => {
                self.connected = true;
                println!("Started RPC client");
            }
            None => {
                self.connected = false;
                println!("Failed to connect to Discord, will continuously retry");
            }
        }
    }

    pub fn new() -> Self {
        RpcClient {
            vlc_cache: VlcCache {
                active_media: String::new(),
                last_playing: false,
                last_start_time: 0,
                last_end_time: 0,
            },
            client: DiscordIpcClient::new(CLIENT_ID),
            connected: false,
            needs_refresh: true,
        }
    }

    pub fn update_connected(&mut self, attempt_reconnect: bool) -> RpcConnectionState {
        match self.client.send(serde_json::Value::Null, 3) {
            Ok(_) => {
                self.connected = true;
                RpcConnectionState::CONNECTED
            }
            Err(e) => {
                if self.connected {
                    println!(
                        "Lost connection to Discord, will continuously retry. Error: {}",
                        e
                    );
                }

                self.connected = false;
                if attempt_reconnect {
                    self.connected = match self.client.connect() {
                        Ok(()) => true,
                        Err(e) => {
                            eprintln!("Failed to reconnect to Discord: {}", e);
                            false
                        }
                    };

                    if self.connected {
                        println!("Reconnected to Discord");
                        return RpcConnectionState::RECONNECTED;
                    } else {
                        return RpcConnectionState::DISCONNECTED;
                    }
                }

                RpcConnectionState::DISCONNECTED
            }
        }
    }

    pub fn disconnect(&mut self) {
        if self.connected {
            self.client.close().ok();
        }
        self.connected = false;
    }

    pub fn update_rpc(&mut self, state: &vlc_http::VlcState) {
        if self.update_connected(true) == RpcConnectionState::RECONNECTED {
            self.needs_refresh = true;
        }

        // Extract metadata
        let meta = state
            .information
            .as_ref()
            .and_then(|info| info.category.as_ref())
            .and_then(|cat| cat.meta.as_ref());

        let title = meta
            .and_then(|m| m.title.clone())
            .unwrap_or("Unknown Title".to_string());
        let artist = meta
            .and_then(|m| m.artist.clone())
            .unwrap_or("Artist".to_string());
        let album_raw = meta
            .and_then(|m| m.album.clone())
            .unwrap_or("Album".to_string());
        let album = assets::special_case_aquatic(&album_raw);

        let filename = meta.and_then(|m| m.filename.clone()).unwrap_or_default();
        let song_changed = self.vlc_cache.active_media != filename;
        // VLC provides a `time` field, but it's only accurate to the second, so
        // we use the position field % which has many decimals for better accuracy.
        let seek = state.position.unwrap_or(0.0) * state.length.unwrap_or(0) as f64 * 1000.0;
        // Seek delta is [actual seek] - [expected seek (calculated from [now] - [last_start_time])]
        let seek_delta = seek - (epoch_ms() - self.vlc_cache.last_start_time) as f64;
        let playing = state.state.as_deref() == Some("playing");

        if song_changed {
            self.vlc_cache.last_start_time = epoch_ms();
            self.vlc_cache.last_end_time =
                self.vlc_cache.last_start_time + state.length.unwrap_or(0) as i64 * 1000;

            // client.clear_activity().ok(); // I don't believe this is needed

            self.vlc_cache.active_media = filename.clone();
        }

        if playing && seek_delta.abs() > 670.0 {
            // Significant seek detected, update start and end time

            // Logic here is based on: since the times are absolute,
            // if the user seeks forward, it'd be like the song started
            // earlier, so both the start and end time should be moved
            // backwards in time (by subtracting seek_delta). Similarly,
            // if the user seeks backwards, it'd be like the song started
            // later, so both times should be moved forwards (by subtracting
            // seek_delta, which is negative in this case, effectively adding it).

            self.vlc_cache.last_start_time -= seek_delta.round() as i64;
            self.vlc_cache.last_end_time -= seek_delta.round() as i64;
        } else {
            if !song_changed
                && (self.vlc_cache.last_playing == playing)
                && !self.needs_refresh
            {
                // Optimization to avoid updating Discord RPC if nothing changed
                // UNLESS a refresh is pending (e.g. RPC just reconnected)
                return;
            }
        }
        self.vlc_cache.last_playing = playing;

        if !self.connected {
            // Do not proceed to activity related calls
            return;
        }

        let dimension = songs::song_to_dimension(
            std::path::Path::new(&filename)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default(),
        );

        let (large_image, small_image) = assets::album_to_asset(&album_raw);

        // println!(
        //     "Updating Discord activity: {} - {} ({})",
        //     artist, title, album
        // );

        let dimension_annotation = assets::dimension_to_string(&dimension);

        // Note that in status display for music, the large image text is
        // also shown under the details line

        // Note: minecraft.wiki links can have a hidden 0-width char for
        // use in adding a [JE only] superscript, which causes text anchoring
        // to fail (in Firefox). Account for this by using 2 :text= args

        let large_url = format!(
            "https://minecraft.wiki/w/{0}#:~:text={1}&text={1}%E2%80%8C",
            album.replace(" ", "_"),
            urlencoding::encode(&filename)
        );
        let get_assets = || -> Assets {
            let mut assets: Assets<'_> =
                Assets::new()
                    .large_image(large_image)
                    .large_text(match playing {
                        true => dimension_annotation,
                        false => "Paused",
                    });

            // The aquatic update did not have an official album, as
            // C418 was only commissioned for some tracks, so we avoid
            // linking an article for it.
            if large_image != assets::ASSET_MINECRAFT && large_image != assets::ASSET_ALBUM_AQUATIC
            {
                assets = assets.large_url(&large_url);
            }

            if !small_image.is_empty() {
                assets = assets.small_image(small_image).small_text("from Minecraft");
            }

            assets
        };

        let name = format!("{} - {}", artist, title);

        let mut activity = Activity::new()
            .activity_type(activity::ActivityType::Listening)
            .status_display_type(StatusDisplayType::Details)
            .details(&name)
            .state(&album)
            .assets(get_assets());

        activity = match playing {
            true => activity.timestamps(
                activity::Timestamps::new()
                    .start(self.vlc_cache.last_start_time)
                    .end(self.vlc_cache.last_end_time),
            ),
            false => activity,
        };

        match self.client.set_activity(activity) {
            Ok(()) => self.needs_refresh = false,
            Err(e) => {
                // Retry on the next tick instead of waiting for VLC state to change
                eprintln!("Failed to set Discord activity: {}", e);
                self.needs_refresh = true;
            }
        }
    }
}
