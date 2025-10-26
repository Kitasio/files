# Blossom Workspace

Decentralized blob storage infrastructure with Tor support.

## Projects

### 🌸 blossom-server
Nostr/BUD-01 compliant blob storage server designed to run as a Tor hidden service.

- **Purpose**: Run on local machine, expose via Tor
- **Features**: File upload/download, Nostr authentication (NIP-07), SQLite metadata storage
- **Deployment**: Tor hidden service (anonymous, zero infrastructure cost)

[See blossom-server/README.md](blossom-server/README.md)

### 🧅 blossom-gateway  
Clearnet web gateway that proxies requests to Tor-based Blossom servers.

- **Purpose**: Make Tor Blossom servers accessible without Tor Browser
- **Features**: Web UI, Tor SOCKS5 proxy, compatible with Nostr apps (Amethyst, etc.)
- **Deployment**: Cloud hosting (VPS, serverless, etc.)

[See blossom-gateway/README.md](blossom-gateway/README.md)

## Architecture

```
┌─────────────────┐         ┌──────────────────┐         ┌─────────────────┐
│  Nostr App      │         │  Regular User    │         │  Storage Host   │
│  (Amethyst)     │────────▶│  (Web Browser)   │         │  (Local Machine)│
└─────────────────┘         └──────────────────┘         └─────────────────┘
        │                            │                             │
        │ Clearnet                   │ Clearnet                    │ Tor
        ▼                            ▼                             ▼
┌──────────────────────────────────────────────┐         ┌─────────────────┐
│         Blossom Gateway (Clearnet)           │◀────────│  Blossom Server │
│  - Web UI for file management                │   Tor   │  (Hidden Service│
│  - Tor SOCKS5 proxy                          │         │   .onion:3000)  │
│  - Compatible with Nostr Blossom spec        │         │                 │
└──────────────────────────────────────────────┘         └─────────────────┘
         http://gateway.example.com                      http://abc123.onion
```

## Vision

1. **Storage Providers**: Anyone can run `blossom-server` locally and expose it via Tor (zero cost, anonymous)
2. **Gateway Operator**: Run `blossom-gateway` on clearnet (VPS/cloud)
3. **End Users**: Access decentralized storage without needing Tor
4. **Monetization** (Future): Small fees for storage, distributed to server operators

## Quick Start

### For Storage Providers (Run Server)

```bash
cd blossom-server
cp .env.example .env
# Edit .env with your settings
cargo run

# Expose via Tor (see server README)
```

### For Gateway Operators (Run Gateway)

```bash
# 1. Install and start Tor
sudo apt install tor
sudo systemctl start tor

# 2. Configure gateway
cd blossom-gateway
cp .env.example .env
# Edit DEFAULT_SERVER_URL with your .onion address

# 3. Run gateway
cargo run
```

### For Developers

```bash
# Build entire workspace
cargo build --workspace

# Run tests
cargo test --workspace

# Run specific project
cargo run --package blossom-server
cargo run --package blossom-gateway
```

## Development

This is a Cargo workspace with shared dependencies:

- **axum**: Web framework
- **tokio**: Async runtime
- **nostr**: Nostr protocol support
- **serde/serde_json**: Serialization

### Testing

```bash
# Test server
cd blossom-server && cargo test

# Test gateway  
cd blossom-gateway && cargo test
```

## License

MIT

## Contributing

Contributions welcome! Please open an issue or PR.
