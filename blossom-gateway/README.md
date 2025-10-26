# 🧅 Blossom Gateway

Clearnet gateway to Tor-based Blossom servers. Allows regular users to access decentralized blob storage on Tor without installing Tor Browser.

## What It Does

- Provides a web UI for uploading, viewing, and managing files
- Proxies all requests through Tor SOCKS5 to `.onion` Blossom servers
- Compatible with Nostr apps (Amethyst, Damus, etc.) that expect clearnet Blossom servers
- Bridges the gap between Tor anonymity and mainstream accessibility

## Prerequisites

**Tor daemon must be running** with SOCKS5 proxy on `127.0.0.1:9050`

### Install Tor

**Ubuntu/Debian:**
```bash
sudo apt update
sudo apt install tor
sudo systemctl start tor
sudo systemctl enable tor
```

**macOS:**
```bash
brew install tor
brew services start tor
```

**Verify Tor is running:**
```bash
# Should show Tor listening on port 9050
curl --socks5-hostname 127.0.0.1:9050 https://check.torproject.org/api/ip
```

## Setup

1. **Configure environment:**
```bash
cp .env.example .env
```

2. **Edit `.env`:**
```env
GATEWAY_PORT=3001
GATEWAY_HOST=127.0.0.1

# Your Tor Blossom server address
DEFAULT_SERVER_URL=http://youronionaddress.onion:3000
```

3. **Run:**
```bash
cargo run
```

4. **Access:**
Open `http://localhost:3001` in your browser

## Usage

### Web UI

The gateway provides a full-featured web interface:

1. **Server Configuration**: Enter your `.onion` Blossom server URL
2. **Connect Wallet**: Use NIP-07 extension (Alby, nos2x, Flamingo)
3. **Upload Files**: Upload with Nostr auth, proxied through Tor
4. **Browse/Download**: View files by SHA256 hash
5. **List Uploads**: See all your uploaded files

### API Endpoints

Compatible with Blossom specification:

- `PUT /upload` - Upload blob
- `GET /{hash}` - Get blob by SHA256
- `DELETE /{hash}` - Delete blob
- `GET /list/{pubkey}` - List user's blobs

All requests are proxied through Tor to the configured server.

## Deployment

### Development
```bash
cargo run
```

### Production

**Option 1: Simple VPS**
```bash
# Build release
cargo build --release

# Run with systemd
sudo systemctl start blossom-gateway
```

**Option 2: Docker** (TODO)
```bash
docker build -t blossom-gateway .
docker run -p 3001:3001 --network=host blossom-gateway
```

**Option 3: Serverless** (Future)
Deploy to Vercel/Netlify/AWS Lambda

## Security Considerations

⚠️ **Important**: The gateway can see all proxied traffic (uploads, downloads, metadata). Users must trust the gateway operator.

For maximum privacy:
- Use direct Tor connection to `blossom-server`
- Or implement client-side encryption (future feature)

## Configuration

### Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `GATEWAY_HOST` | `127.0.0.1` | Bind address |
| `GATEWAY_PORT` | `3001` | Listen port |
| `GATEWAY_URL` | `http://{HOST}:{PORT}` | Public clearnet URL (used for URL rewriting) |
| `DEFAULT_SERVER_URL` | (required) | Default .onion server URL |

### Tor Configuration

The gateway expects Tor SOCKS5 proxy at `127.0.0.1:9050` (default Tor configuration).

To customize, edit `src/tor/client.rs`:
```rust
.proxy(reqwest::Proxy::all("socks5h://127.0.0.1:9050")
```

## Future Features

- [ ] Multiple server support (load balancing, redundancy)
- [ ] Server discovery via Nostr relays (NIP-89)
- [ ] Client-side file encryption
- [ ] Payment integration (Lightning Network)
- [ ] Server health monitoring
- [ ] Rate limiting and abuse prevention
- [ ] Admin dashboard

## Troubleshooting

**"Tor client error: Failed to initialize"**
- Ensure Tor daemon is running: `systemctl status tor`
- Check SOCKS5 port: `netstat -tln | grep 9050`

**"Tor request failed"**
- Verify `.onion` address is correct
- Check if server is reachable: `torsocks curl http://your.onion:3000`

**Slow performance**
- Normal for Tor (3-7 hops)
- Consider running multiple gateway instances

## Development

```bash
# Run with auto-reload
cargo watch -x run

# Run tests
cargo test

# Check code
cargo clippy
```

## License

MIT
