mod accounts;
mod actions;
mod huffman;
mod interfaces;
mod js5;
mod js5_cache;
mod login;
mod packets;
mod password;
mod wire;

use std::sync::atomic::{AtomicBool, Ordering};
use std::{collections::HashSet, net::SocketAddr, path::PathBuf, sync::Arc};

use anyhow::Context;
use clap::{Parser, Subcommand};
use futures_util::{SinkExt, StreamExt};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio_util::codec::{FramedRead, FramedWrite};
use void_net::outbound::{CipherOut, ServerOutboundCodec};
use void_net::{
    codec::{CipherIn, ClientInboundCodec},
    dispatch::{dispatch_inbound_frame, InstructionHandler},
};
use void_proto::huffman::Huffman;

use crate::{actions::StdoutActions, login::default_huffman_csv_path};
use crate::{js5::CONNECT_JS5, js5::CONNECT_LOGIN};

#[derive(Debug, Default, Clone, Copy)]
struct ConnState {
    tile: packets::Tile,
    last_seen: packets::Tile,
    last_load_zone_x: i32,
    last_load_zone_y: i32,
    last_load_zone_level: i32,
    zone_init_sent: bool,
}

fn zone_x(tile_x: i32) -> i32 {
    tile_x >> 3
}

fn zone_y(tile_y: i32) -> i32 {
    tile_y >> 3
}

fn needs_region_change(
    tile: packets::Tile,
    last_load_zone_x: i32,
    last_load_zone_y: i32,
    last_load_level: i32,
) -> bool {
    // Kotlin RegionLoading.inViewOfZone uses radius = viewport.zoneRadius - 2.
    // With tileSize=104, zoneRadius=6 so radius=4.
    const RADIUS: i32 = 4;
    if tile.level != last_load_level {
        return true;
    }
    let dx = (zone_x(tile.x) - last_load_zone_x).abs();
    let dy = (zone_y(tile.y) - last_load_zone_y).abs();
    dx > RADIUS || dy > RADIUS
}

fn zone_offset(tile: packets::Tile, last_load_zone_x: i32, last_load_zone_y: i32) -> (i32, i32) {
    // Kotlin: base = lastLoadZone - zoneRadius (6 for tileSize=104).
    const ZONE_RADIUS: i32 = 6;
    let base_x = last_load_zone_x - ZONE_RADIUS;
    let base_y = last_load_zone_y - ZONE_RADIUS;
    (zone_x(tile.x) - base_x, zone_y(tile.y) - base_y)
}

#[derive(Debug, Parser)]
#[command(name = "void-server")]
#[command(about = "Experimental Rust network harness for Void", long_about = None)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Decode post-login packets from a raw TCP stream.
    Sniff(SniffArgs),
    /// Serve JS5 (cache) and login on the same port.
    Login(LoginArgs),
}

#[derive(Debug, Parser)]
struct SniffArgs {
    #[arg(long, default_value = "127.0.0.1:43594")]
    bind: SocketAddr,

    /// Path to `huffman.csv` (defaults to repo test vector).
    #[arg(long)]
    huffman: Option<PathBuf>,

    /// ISAAC seed for decrypting inbound opcodes: `a,b,c,d` (decimal or 0x.. hex).
    #[arg(long)]
    isaac_seed: Option<String>,
}

#[derive(Debug, Parser)]
struct LoginArgs {
    #[arg(long, default_value = "127.0.0.1:43594")]
    bind: SocketAddr,

    /// Optional path to `game.properties` (defaults to embedded copy from `void-core`).
    #[arg(long)]
    properties: Option<PathBuf>,

    /// Path to `huffman.csv` (defaults to repo test vector).
    #[arg(long)]
    huffman: Option<PathBuf>,
}

fn parse_u32_list4(input: &str) -> anyhow::Result<[u32; 4]> {
    fn parse_one(s: &str) -> anyhow::Result<u32> {
        let s = s.trim();
        if let Some(hex) = s.strip_prefix("0x") {
            return u32::from_str_radix(hex, 16).context("parse hex u32");
        }
        s.parse::<u32>().context("parse u32")
    }

    let parts = input.split(',').map(str::trim).filter(|s| !s.is_empty());
    let v = parts.map(parse_one).collect::<Result<Vec<_>, _>>()?;
    if v.len() != 4 {
        anyhow::bail!("expected 4 u32s, got {}", v.len());
    }
    Ok([v[0], v[1], v[2], v[3]])
}

#[derive(Debug, Default)]
struct ServerHandler {
    actions: StdoutActions,
    loaded: Arc<AtomicBool>,
    state: Arc<std::sync::Mutex<ConnState>>,
}

impl InstructionHandler for ServerHandler {
    type Error = std::convert::Infallible;

    fn on_instruction(
        &mut self,
        instruction: void_proto::instruction::Instruction,
    ) -> Result<(), Self::Error> {
        if matches!(
            instruction,
            void_proto::instruction::Instruction::FinishRegionLoad
        ) {
            self.loaded.store(true, Ordering::Relaxed);
        }
        if let void_proto::instruction::Instruction::Walk { x, y, .. } = &instruction {
            if let Ok(mut guard) = self.state.lock() {
                guard.tile.x = *x;
                guard.tile.y = *y;
            }
        }
        let _ = actions::apply_instruction(&mut self.actions, instruction);
        Ok(())
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.cmd.unwrap_or(Cmd::Sniff(SniffArgs {
        bind: "127.0.0.1:43594".parse().unwrap(),
        huffman: None,
        isaac_seed: None,
    })) {
        Cmd::Sniff(args) => run_sniff(args).await,
        Cmd::Login(args) => run_login(args).await,
    }
}

async fn run_sniff(args: SniffArgs) -> anyhow::Result<()> {
    let huffman_path = args.huffman.unwrap_or_else(default_huffman_csv_path);
    let huffman = huffman::load_huffman_csv(&huffman_path)?;

    let cipher_in = if let Some(seed) = args.isaac_seed {
        let seed = parse_u32_list4(&seed)?;
        CipherIn::Isaac(Box::new(void_proto::isaac::IsaacCipher::new(seed)))
    } else {
        CipherIn::Plain
    };

    let listener = TcpListener::bind(args.bind).await?;
    eprintln!("listening on {}", args.bind);

    loop {
        let (stream, peer) = listener.accept().await?;
        let huffman = huffman.clone();
        let cipher_in = match &cipher_in {
            CipherIn::Plain => CipherIn::Plain,
            CipherIn::Isaac(c) => CipherIn::Isaac(Box::new((**c).clone())),
        };

        tokio::spawn(async move {
            if let Err(e) = sniff_connection(stream, peer, huffman, cipher_in).await {
                eprintln!("[{peer}] error: {e:?}");
            }
        });
    }
}

async fn run_login(args: LoginArgs) -> anyhow::Result<()> {
    let settings = void_core::settings::Settings::load_game_properties(args.properties.as_deref())?;
    let huffman_path = args.huffman.unwrap_or_else(default_huffman_csv_path);
    let huffman = huffman::load_huffman_csv(&huffman_path)?;

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let interfaces = interfaces::InterfaceLayout::load(&settings, &repo_root)?;
    let js5 = js5::Js5Context::load(&settings, &repo_root)?;

    let allow_account_creation = settings.get_bool_strict("development.accountCreation", false);
    let login_limit = settings.get_i64("world.players.max", 0).max(0) as usize;

    let storage_type = settings.get_string("storage.type", "files");
    let store = if storage_type == "files" {
        let players_path = settings.get_string("storage.players.path", "./data/saves/");
        Some(accounts::FileAccountStore::new(resolve_repo_relative(
            &players_path,
        )))
    } else {
        None
    };

    let online = Arc::new(std::sync::Mutex::new(HashSet::<String>::new()));

    let ctx = LoginContext {
        settings,
        huffman,
        interfaces,
        store,
        allow_account_creation,
        login_limit,
        online,
        js5,
    };

    let listener = TcpListener::bind(args.bind).await?;
    eprintln!("listening on {}", args.bind);

    loop {
        let (stream, peer) = listener.accept().await?;
        let ctx = ctx.clone();
        tokio::spawn(async move {
            if let Err(e) = serve_connection(stream, peer, ctx).await {
                eprintln!("[{peer}] error: {e:?}");
            }
        });
    }
}

fn resolve_repo_relative(value: &str) -> PathBuf {
    let p = PathBuf::from(value);
    if p.is_absolute() {
        return p;
    }
    // `.../rust/void-server` -> repo root.
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(p)
}

async fn sniff_connection(
    stream: TcpStream,
    peer: SocketAddr,
    huffman: Huffman,
    cipher_in: CipherIn,
) -> anyhow::Result<()> {
    let (read, _write) = tokio::io::split(stream);
    let mut framed = FramedRead::new(read, ClientInboundCodec::new(cipher_in));
    let mut handler = ServerHandler::default();

    while let Some(frame) = framed.next().await {
        let frame = frame.context("read frame")?;
        dispatch_inbound_frame(&mut handler, &huffman, frame)
            .map_err(|e| anyhow::anyhow!("dispatch: {e:?}"))?;
    }

    eprintln!("[{peer}] disconnected");
    Ok(())
}

#[derive(Clone)]
struct LoginContext {
    settings: void_core::settings::Settings,
    huffman: Huffman,
    interfaces: interfaces::InterfaceLayout,
    store: Option<accounts::FileAccountStore>,
    allow_account_creation: bool,
    login_limit: usize,
    online: Arc<std::sync::Mutex<HashSet<String>>>,
    js5: Option<js5::Js5Context>,
}

async fn serve_connection(
    stream: TcpStream,
    peer: SocketAddr,
    ctx: LoginContext,
) -> anyhow::Result<()> {
    let (mut read, mut write) = tokio::io::split(stream);
    let first = match wire::read_u8(&mut read).await {
        Ok(v) => v,
        Err(e) => return Err(anyhow::anyhow!(e)),
    };

    match first {
        CONNECT_LOGIN => login_and_sniff_connection(read, write, peer, ctx).await,
        CONNECT_JS5 => {
            if let Some(js5) = &ctx.js5 {
                js5.connect(read, write).await
            } else {
                js5::respond_offline(write).await
            }
        }
        _ => {
            // Mirror Kotlin GameServer behavior for invalid session ids.
            write.write_all(&[20u8]).await?;
            write.flush().await?;
            write.shutdown().await?;
            Ok(())
        }
    }
}

async fn login_and_sniff_connection(
    read: tokio::io::ReadHalf<TcpStream>,
    write: tokio::io::WriteHalf<TcpStream>,
    peer: SocketAddr,
    ctx: LoginContext,
) -> anyhow::Result<()> {
    let mut read = read;
    let mut write = write;

    let req = login::read_login_request(&mut read, &mut write, &ctx.settings).await?;
    let lookup = ctx
        .store
        .as_ref()
        .map(|s| s as &dyn accounts::AccountLookup);
    let empty_lookup;
    let lookup: &dyn accounts::AccountLookup = if let Some(l) = lookup {
        l
    } else {
        empty_lookup = EmptyLookup;
        &empty_lookup
    };

    let response = password::validate(&req.username, &req.password, lookup);
    if response != login::RESPONSE_SUCCESS {
        login::finish(&mut write, response).await?;
        return Ok(());
    }
    if !lookup.exists(&req.username) && !ctx.allow_account_creation {
        login::finish(&mut write, login::RESPONSE_INVALID_CREDENTIALS).await?;
        return Ok(());
    }

    enum OnlineResult {
        Inserted,
        AlreadyOnline,
        WorldFull,
        Poisoned,
    }

    let online_result = match ctx.online.lock() {
        Ok(mut guard) => {
            if guard.contains(&req.username) {
                OnlineResult::AlreadyOnline
            } else if ctx.login_limit > 0 && guard.len() >= ctx.login_limit {
                OnlineResult::WorldFull
            } else {
                guard.insert(req.username.clone());
                OnlineResult::Inserted
            }
        }
        Err(_) => OnlineResult::Poisoned,
    };

    match online_result {
        OnlineResult::Inserted => {}
        OnlineResult::AlreadyOnline => {
            login::finish(&mut write, login::RESPONSE_ACCOUNT_ONLINE).await?;
            return Ok(());
        }
        OnlineResult::WorldFull => {
            login::finish(&mut write, login::RESPONSE_WORLD_FULL).await?;
            return Ok(());
        }
        OnlineResult::Poisoned => {
            login::finish(&mut write, login::RESPONSE_COULD_NOT_COMPLETE_LOGIN).await?;
            return Ok(());
        }
    }

    let _online_guard = OnlineGuard::new(req.username.clone(), ctx.online.clone());

    if !lookup.exists(&req.username) && ctx.allow_account_creation {
        if let Some(store) = &ctx.store {
            let password_hash =
                bcrypt::hash(&req.password, 10).map_err(|e| anyhow::anyhow!("bcrypt hash: {e}"))?;
            let home = (
                ctx.settings.get_i64("world.home.x", 0) as i32,
                ctx.settings.get_i64("world.home.y", 0) as i32,
                ctx.settings.get_i64("world.home.level", 0) as i32,
            );
            let creation_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let path =
                store.create_account_file(&req.username, &password_hash, home, creation_ms)?;
            eprintln!("[{peer}] created account file {}", path.display());
        }
    }

    eprintln!(
        "[{peer}] login: user={:?} display_mode={} request_id={} revision={} password_len={}",
        req.username,
        req.display_mode,
        req.request_id,
        req.revision,
        req.password.len()
    );

    let session = login::create_login_session(&req);
    login::write_login_success(&mut write, &session.username, 1, 0, true, true).await?;

    let mut out = FramedWrite::new(
        write,
        ServerOutboundCodec::new(CipherOut::Isaac(Box::new(session.cipher_out))),
    );

    // Match Void's initial region load (RegionLoading.updateRegion(..., initial=true)).
    let home = (
        ctx.settings.get_i64("world.home.x", 0) as i32,
        ctx.settings.get_i64("world.home.y", 0) as i32,
        ctx.settings.get_i64("world.home.level", 0) as i32,
    );
    let state = Arc::new(std::sync::Mutex::new(ConnState {
        tile: packets::Tile {
            x: home.0,
            y: home.1,
            level: home.2,
        },
        last_seen: packets::Tile {
            x: home.0,
            y: home.1,
            level: home.2,
        },
        last_load_zone_x: zone_x(home.0),
        last_load_zone_y: zone_y(home.1),
        last_load_zone_level: home.2,
        zone_init_sent: false,
    }));
    out.send(packets::map_region_initial(home.0, home.1, home.2))
        .await
        .context("send region")?;
    out.send(packets::player_update_initial(&session.username))
        .await
        .context("send initial player update")?;

    // Match Void's `Interfaces.open(gameFrame)` + `GameFrame.openGamframe(...)`.
    let gameframe_id = ctx.interfaces.gameframe_root(req.display_mode)?;
    out.send(packets::update_interface(gameframe_id, 0))
        .await
        .context("send gameframe root")?;

    for open in ctx.interfaces.gameframe_sequence(req.display_mode)? {
        if open.parent == -1 {
            out.send(packets::update_interface(open.id, 0))
                .await
                .with_context(|| format!("update root {}", open.name))?;
        } else {
            out.send(packets::open_interface(
                open.permanent,
                open.parent,
                open.id,
            ))
            .await
            .with_context(|| format!("open {}", open.name))?;
        }
    }

    out.send(packets::minimap_state(0)).await?;
    out.send(packets::run_energy(100)).await?;
    out.send(packets::game_message(
        0,
        0,
        None,
        None,
        "Welcome to Void (rust harness).",
    ))
    .await?;

    let mut framed = FramedRead::new(
        read,
        ClientInboundCodec::new(CipherIn::Isaac(Box::new(session.cipher_in))),
    );
    let loaded = Arc::new(AtomicBool::new(false));
    let mut handler = ServerHandler {
        actions: StdoutActions,
        loaded: loaded.clone(),
        state: state.clone(),
    };

    let mut tick = tokio::time::interval(std::time::Duration::from_millis(600));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            _ = tick.tick() => {
                if loaded.load(Ordering::Relaxed) {
                    let mut init_packets = Vec::new();
                    let mut send_region = None;
                    let (last_seen, tile, last_load_zone_x, last_load_zone_y, last_load_level, zone_init_sent) = match state.lock() {
                        Ok(guard) => (
                            guard.last_seen,
                            guard.tile,
                            guard.last_load_zone_x,
                            guard.last_load_zone_y,
                            guard.last_load_zone_level,
                            guard.zone_init_sent,
                        ),
                        Err(_) => (packets::Tile::default(), packets::Tile::default(), 0, 0, 0, true),
                    };

                    if needs_region_change(tile, last_load_zone_x, last_load_zone_y, last_load_level) {
                        send_region = Some(tile);
                    }

                    if let Some(tile) = send_region {
                        loaded.store(false, Ordering::Relaxed);
                        out.send(packets::map_region_update(tile.x, tile.y, tile.level, false))
                            .await
                            .context("send region update")?;
                        if let Ok(mut guard) = state.lock() {
                            guard.last_load_zone_x = zone_x(tile.x);
                            guard.last_load_zone_y = zone_y(tile.y);
                            guard.last_load_zone_level = tile.level;
                            guard.last_seen = tile;
                            guard.zone_init_sent = false;
                        }
                    } else {
                        if !zone_init_sent {
                            let (ox, oy) = zone_offset(tile, last_load_zone_x, last_load_zone_y);
                            // Drop a visible test ground item on first load for this region.
                            init_packets.push(packets::clear_zone(ox, oy, tile.level));
                            init_packets.push(packets::floor_item_add_batch(
                                ox,
                                oy,
                                tile.level,
                                tile,
                                995,  // coins
                                1000, // amount
                            ));
                            if let Ok(mut guard) = state.lock() {
                                guard.zone_init_sent = true;
                            }
                        }
                        for pkt in init_packets {
                            out.send(pkt).await?;
                        }
                        out.send(packets::player_update_tick(last_seen, tile)).await?;
                        if last_seen != tile {
                            if let Ok(mut guard) = state.lock() {
                                guard.last_seen = guard.tile;
                            }
                        }
                        out.send(packets::update_npcs()).await?;
                    }
                }
            }
            frame = framed.next() => {
                let Some(frame) = frame else { break; };
                let frame = frame.context("read frame")?;
                dispatch_inbound_frame(&mut handler, &ctx.huffman, frame)
                    .map_err(|e| anyhow::anyhow!("dispatch: {e:?}"))?;
            }
        }
    }

    eprintln!("[{peer}] disconnected");
    Ok(())
}

struct OnlineGuard {
    username: String,
    online: Arc<std::sync::Mutex<HashSet<String>>>,
}

impl OnlineGuard {
    fn new(username: String, online: Arc<std::sync::Mutex<HashSet<String>>>) -> Self {
        Self { username, online }
    }
}

impl Drop for OnlineGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.online.lock() {
            guard.remove(&self.username);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct EmptyLookup;

impl accounts::AccountLookup for EmptyLookup {
    fn exists(&self, _username: &str) -> bool {
        false
    }

    fn password_hash(&self, _username: &str) -> anyhow::Result<Option<String>> {
        Ok(None)
    }
}
