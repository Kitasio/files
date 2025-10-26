# Blossom Protocol Server

A Rust implementation of the [Blossom Protocol](https://github.com/hzrd149/blossom) - a decentralized blob storage server using Nostr for authentication.

## Features

✅ **BUD-01: Blob Retrieval**
- GET /:hash - Retrieve blobs by SHA256 hash
- HEAD /:hash - Get blob metadata
- File extension support (.pdf, .png, etc.)
- CORS headers on all responses
- Range request headers (Accept-Ranges)
- X-Reason headers on errors

✅ **BUD-02: Blob Management**
- PUT /upload - Upload blobs with Nostr authorization
- DELETE /:hash - Delete blobs with Nostr authorization
- Blob descriptors (JSON responses with URL, hash, size, type, uploaded)
- SHA256 content verification
- MIME type detection

✅ **Authorization System**
- Nostr event-based authentication (kind 24242)
- Public key whitelist from environment variables
- Support for npub and hex format public keys
- Event expiration validation
- Verb-specific permissions (upload, delete, get, list)

✅ **Web Interface**
- Modern HTML/JS interface for file management
- NIP-07 wallet integration (Alby, nos2x, Flamingo)
- Upload files with automatic hash calculation
- View and delete files
- Real-time status updates

## Quick Start

### 1. Install Dependencies

```bash
# Install Rust (if not already installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Clone and enter the repository
cd files
```

### 2. Configure Environment

Create a `.env` file based on `.env.example`:

```bash
cp .env.example .env
```

Edit `.env` and add your authorized Nostr public keys:

```env
# Storage path for blobs
BLOSSOM_STORAGE_PATH=./data/blobs

# Comma-separated list of allowed Nostr public keys (npub or hex format)
ALLOWED_PUBKEYS=npub1...,npub2...,3bf0c63...

# Server URL (used in blob descriptors)
SERVER_URL=http://localhost:3000

# Optional: Require authorization for GET requests (default: false)
REQUIRE_AUTH_FOR_GET=false

# Optional: Maximum upload size in bytes (default: 100MB)
MAX_UPLOAD_SIZE=104857600
```

**Getting your public key:**
- Using Alby extension: Go to Settings → Advanced → Account Public Key
- Using nos2x: Right-click extension → Options → Copy Public Key
- Convert npub to hex: Use https://nostrcheck.me/converter/

### 3. Run the Server

```bash
# Development mode
cargo run

# Production mode (optimized)
cargo build --release
./target/release/files
```

The server will start on `http://localhost:3000`

### 4. Access the Web Interface

Open your browser to `http://localhost:3000` and connect your Nostr wallet extension.

## API Usage

### Upload a File

```bash
# 1. Calculate file hash
HASH=$(sha256sum file.pdf | cut -d' ' -f1)

# 2. Create and sign Nostr event (kind 24242)
# Use a Nostr client library or extension to create:
{
  "kind": 24242,
  "created_at": <current_unix_timestamp>,
  "tags": [
    ["t", "upload"],
    ["x", "<file_sha256_hash>"],
    ["expiration", "<unix_timestamp_1_hour_from_now>"]
  ],
  "content": "Upload file.pdf"
}

# 3. Upload
curl -X PUT http://localhost:3000/upload \
  -H "Authorization: Nostr <base64_encoded_signed_event>" \
  -H "Content-Type: application/pdf" \
  --data-binary @file.pdf
```

Response:
```json
{
  "url": "http://localhost:3000/b1674191...f4f553.pdf",
  "sha256": "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553",
  "size": 184292,
  "type": "application/pdf",
  "uploaded": 1725105921
}
```

### Retrieve a File

```bash
# Get blob
curl http://localhost:3000/b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553

# Get blob with extension
curl http://localhost:3000/b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553.pdf

# Get metadata only (HEAD request)
curl -I http://localhost:3000/b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553
```

### Delete a File

```bash
# Create and sign delete event
{
  "kind": 24242,
  "created_at": <current_unix_timestamp>,
  "tags": [
    ["t", "delete"],
    ["x", "<file_sha256_hash>"],
    ["expiration", "<unix_timestamp_1_hour_from_now>"]
  ],
  "content": "Delete file"
}

# Delete
curl -X DELETE http://localhost:3000/b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553 \
  -H "Authorization: Nostr <base64_encoded_signed_event>"
```

## Architecture

```
src/
├── handlers/
│   ├── blob.rs         - Upload, download, delete handlers
│   └── home.rs         - Web interface handler
├── middleware/
│   ├── auth.rs         - Authorization extractor
│   ├── cors.rs         - CORS middleware
│   └── error.rs        - Error handling
├── models/
│   ├── auth.rs         - Authorization events
│   ├── blob.rs         - Blob hash, metadata, descriptors
│   ├── config.rs       - App configuration
│   └── nostr.rs        - Nostr event parsing
├── storage/
│   └── mod.rs          - Storage trait & file system impl
├── templates/
│   └── mod.rs          - HTML templates
├── server.rs           - Router setup
└── main.rs             - Entry point
```

### Storage Structure

Blobs are stored in a hierarchical directory structure:

```
data/blobs/
├── b1/
│   └── 67/
│       └── b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553
└── ae/
    └── f3/
        └── aef3c8b9...
```

This prevents having too many files in a single directory.

## Testing

```bash
# Run all tests
cargo test

# Run specific test suite
cargo test --lib                           # Unit tests (59 tests)
cargo test --test bud01_integration_test   # BUD-01 compliance (15 tests)
cargo test --test bud02_integration_test   # BUD-02 compliance (8 tests)
cargo test --test integration_test         # Integration tests (2 tests)

# Total: 84 tests
```

## Security

- **Whitelist-based access**: Only public keys in `ALLOWED_PUBKEYS` can upload/delete
- **Event expiration**: All auth events must have valid expiration tags
- **Hash verification**: SHA256 hash in x tag must match actual file hash
- **Signature verification**: Nostr event signatures are validated (via nostr crate)
- **Size limits**: Configurable maximum upload size
- **Path traversal protection**: SHA256 hash validation prevents directory traversal

## Configuration

All configuration is done via environment variables (`.env` file):

| Variable | Description | Default |
|----------|-------------|---------|
| `BLOSSOM_STORAGE_PATH` | Directory for blob storage | `./data/blobs` |
| `ALLOWED_PUBKEYS` | Comma-separated list of authorized pubkeys (npub or hex) | Required |
| `SERVER_URL` | Public URL of your server | `http://localhost:3000` |
| `REQUIRE_AUTH_FOR_GET` | Require authorization for GET requests | `false` |
| `MAX_UPLOAD_SIZE` | Maximum upload size in bytes | `104857600` (100MB) |

## Development

```bash
# Run with auto-reload
cargo watch -x run

# Format code
cargo fmt

# Lint
cargo clippy

# Build documentation
cargo doc --open
```

## BUD Compliance

### BUD-01: Server Requirements and Blob Retrieval ✅

- ✅ CORS headers on all responses
- ✅ X-Reason headers on errors (≥400)
- ✅ GET /:hash endpoint with file extension support
- ✅ HEAD /:hash endpoint (no body, same headers as GET)
- ✅ Accept-Ranges header for range request support
- ✅ Proper Content-Type and Content-Length headers
- ✅ Authorization event parsing (kind 24242)

### BUD-02: Blob Upload and Management ✅

- ✅ PUT /upload endpoint with authorization
- ✅ DELETE /:hash endpoint with authorization
- ✅ Blob descriptors (JSON response format)
- ✅ SHA256 verification (server never modifies blobs)
- ✅ MIME type detection
- ✅ Authorization validation (verb, expiration, x tags)

## License

MIT

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes with tests
4. Ensure all tests pass: `cargo test`
5. Submit a pull request

## Resources

- [Blossom Protocol Specification](https://github.com/hzrd149/blossom)
- [Nostr Protocol (NIPs)](https://github.com/nostr-protocol/nips)
- [NIP-07: Browser Extension](https://github.com/nostr-protocol/nips/blob/master/07.md)
- [NIP-40: Expiration Timestamp](https://github.com/nostr-protocol/nips/blob/master/40.md)
