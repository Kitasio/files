# Quick Start Guide

Get your Blossom server running in 5 minutes!

## Prerequisites

- Rust 1.70+ installed ([rustup.rs](https://rustup.rs))
- A Nostr wallet browser extension ([Alby](https://getalby.com), [nos2x](https://github.com/fiatjaf/nos2x), or [Flamingo](https://www.getflamingo.org/))

## Step 1: Configure Your Server

Copy the example environment file:

```bash
cp .env.example .env
```

Edit `.env` and add your Nostr public key:

```bash
# Get your npub from your Nostr extension:
# - Alby: Settings → Advanced → Account Public Key
# - nos2x: Right-click → Options → Copy Public Key

# Add it to .env:
ALLOWED_PUBKEYS=npub1yourpubkeyhere...
```

**Multiple users?** Separate with commas:
```bash
ALLOWED_PUBKEYS=npub1alice...,npub1bob...,npub1charlie...
```

**Have hex pubkey?** That works too:
```bash
ALLOWED_PUBKEYS=3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d
```

## Step 2: Run the Server

```bash
cargo run
```

You should see:
```
Server running on http://0.0.0.0:3000
```

## Step 3: Open Web Interface

Open your browser to: **http://localhost:3000**

## Step 4: Upload Your First File

1. Click **"Connect NIP-07 Extension"**
2. Approve the connection in your Nostr extension
3. Select a file
4. Click **"Upload File"**
5. Sign the authorization event when prompted
6. Done! 🎉

Your file is now stored and accessible at the URL shown.

## Step 5: Share Files

The upload returns a URL like:
```
http://localhost:3000/b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553.pdf
```

Anyone can access this URL to view/download your file!

## Common Tasks

### Upload via API

```bash
# Create auth event and upload
curl -X PUT http://localhost:3000/upload \
  -H "Authorization: Nostr <base64_event>" \
  -H "Content-Type: image/png" \
  --data-binary @photo.png
```

### View File Metadata

```bash
curl -I http://localhost:3000/<hash>
```

### Delete a File

Use the web interface or API:
```bash
curl -X DELETE http://localhost:3000/<hash> \
  -H "Authorization: Nostr <base64_delete_event>"
```

## Troubleshooting

### "ALLOWED_PUBKEYS not set"

Make sure you created `.env` file with your public key.

### "Pubkey not authorized"

The public key in your Nostr extension doesn't match `ALLOWED_PUBKEYS` in `.env`. Double-check they match.

### "Address already in use"

Another process is using port 3000. Either:
- Stop that process, or
- Change the port in `src/server.rs` (line with `"0.0.0.0:3000"`)

### Web interface not loading

Make sure the server is running (`cargo run`) and visit http://localhost:3000 (not https).

## Production Deployment

For production:

1. **Build optimized binary**:
   ```bash
   cargo build --release
   ./target/release/files
   ```

2. **Set public SERVER_URL** in `.env`:
   ```bash
   SERVER_URL=https://yourdomain.com
   ```

3. **Use reverse proxy** (nginx/caddy) for HTTPS

4. **Set up systemd service** (Linux):
   ```ini
   [Unit]
   Description=Blossom Server
   
   [Service]
   ExecStart=/path/to/files
   WorkingDirectory=/path/to/
   Restart=always
   
   [Install]
   WantedBy=multi-user.target
   ```

## Next Steps

- Read [README.md](README.md) for full documentation
- Check [IMPLEMENTATION_SUMMARY.md](IMPLEMENTATION_SUMMARY.md) for technical details
- Visit [Blossom Spec](https://github.com/hzrd149/blossom) for protocol details

## Need Help?

- Check server logs in terminal
- Verify `.env` configuration
- Test with smaller files first
- Make sure Nostr extension is installed and working

Enjoy your decentralized file storage! 🌸
